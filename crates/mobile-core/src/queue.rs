//! Offline-resilient transfer queue with bounded exponential backoff, cancel, retry, and history.

use crate::model::{TransferHistoryEntry, TransferJobState};

/// Bounded retry backoff schedule in milliseconds (never tight-loops on flaky Wi-Fi).
pub const BACKOFF_SCHEDULE_MS: &[u64] = &[500, 1_500, 4_000, 10_000, 30_000];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferJob {
    pub job_id: String,
    pub project_id: String,
    pub capture_id: String,
    pub target_desktop: String,
    pub sha256: String,
    pub state: TransferJobState,
    pub attempts: u32,
    pub max_attempts: u32,
    pub next_retry_after_ms: u64,
    pub last_error: String,
}

#[derive(Debug, Default)]
pub struct TransferQueue {
    jobs: Vec<TransferJob>,
    history: Vec<TransferHistoryEntry>,
    next_id: u64,
}

impl TransferQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(
        &mut self,
        project_id: &str,
        capture_id: &str,
        target_desktop: &str,
        sha256: &str,
        max_attempts: u32,
    ) -> TransferJob {
        self.next_id += 1;
        let job = TransferJob {
            job_id: format!("job-{:05}", self.next_id),
            project_id: project_id.to_string(),
            capture_id: capture_id.to_string(),
            target_desktop: target_desktop.to_string(),
            sha256: sha256.to_string(),
            state: TransferJobState::Queued,
            attempts: 0,
            max_attempts: max_attempts.max(1),
            next_retry_after_ms: 0,
            last_error: String::new(),
        };
        self.jobs.push(job.clone());
        job
    }

    pub fn jobs(&self) -> &[TransferJob] {
        &self.jobs
    }

    pub fn history(&self) -> &[TransferHistoryEntry] {
        &self.history
    }

    pub fn next_ready_job_id(&self, now_ms: u64) -> Option<String> {
        self.jobs
            .iter()
            .find(|j| {
                matches!(j.state, TransferJobState::Queued | TransferJobState::Retrying)
                    && now_ms >= j.next_retry_after_ms
            })
            .map(|j| j.job_id.clone())
    }

    pub fn mark_in_progress(&mut self, job_id: &str) -> bool {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.job_id == job_id) {
            if matches!(job.state, TransferJobState::Queued | TransferJobState::Retrying) {
                job.state = TransferJobState::InProgress;
                job.attempts += 1;
                return true;
            }
        }
        false
    }

    pub fn mark_completed(&mut self, job_id: &str, timestamp_unix: u64, msg: &str) {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.job_id == job_id) {
            job.state = TransferJobState::Completed;
            job.last_error.clear();
            self.history.push(TransferHistoryEntry {
                job_id: job.job_id.clone(),
                project_id: job.project_id.clone(),
                capture_id: job.capture_id.clone(),
                target_desktop: job.target_desktop.clone(),
                state: TransferJobState::Completed,
                attempts: job.attempts,
                sha256: job.sha256.clone(),
                message: msg.to_string(),
                timestamp_unix,
            });
        }
    }

    pub fn mark_failed_attempt(
        &mut self,
        job_id: &str,
        now_ms: u64,
        timestamp_unix: u64,
        err: &str,
    ) -> Option<TransferJobState> {
        let job = self.jobs.iter_mut().find(|j| j.job_id == job_id)?;
        job.last_error = err.to_string();
        if job.attempts < job.max_attempts {
            let idx = (job.attempts as usize).saturating_sub(1).min(BACKOFF_SCHEDULE_MS.len() - 1);
            job.next_retry_after_ms = now_ms.saturating_add(BACKOFF_SCHEDULE_MS[idx]);
            job.state = TransferJobState::Retrying;
            Some(TransferJobState::Retrying)
        } else {
            job.state = TransferJobState::Failed;
            self.history.push(TransferHistoryEntry {
                job_id: job.job_id.clone(),
                project_id: job.project_id.clone(),
                capture_id: job.capture_id.clone(),
                target_desktop: job.target_desktop.clone(),
                state: TransferJobState::Failed,
                attempts: job.attempts,
                sha256: job.sha256.clone(),
                message: err.to_string(),
                timestamp_unix,
            });
            Some(TransferJobState::Failed)
        }
    }

    pub fn retry_now(&mut self, job_id: &str, now_ms: u64) -> bool {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.job_id == job_id) {
            if matches!(job.state, TransferJobState::Failed | TransferJobState::Cancelled) {
                job.attempts = 0;
            }
            job.state = TransferJobState::Queued;
            job.next_retry_after_ms = now_ms;
            return true;
        }
        false
    }

    pub fn cancel(&mut self, job_id: &str, timestamp_unix: u64) -> bool {
        if let Some(job) = self.jobs.iter_mut().find(|j| j.job_id == job_id) {
            if !matches!(job.state, TransferJobState::Completed | TransferJobState::Cancelled) {
                job.state = TransferJobState::Cancelled;
                self.history.push(TransferHistoryEntry {
                    job_id: job.job_id.clone(),
                    project_id: job.project_id.clone(),
                    capture_id: job.capture_id.clone(),
                    target_desktop: job.target_desktop.clone(),
                    state: TransferJobState::Cancelled,
                    attempts: job.attempts,
                    sha256: job.sha256.clone(),
                    message: "Cancelled by user".to_string(),
                    timestamp_unix,
                });
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_applies_bounded_backoff_and_supports_cancel_and_retry() {
        let mut q = TransferQueue::new();
        let j = q.enqueue("p1", "c1", "192.168.1.5:47812", &"a".repeat(64), 3);
        assert!(q.mark_in_progress(&j.job_id));
        assert_eq!(
            q.mark_failed_attempt(&j.job_id, 1_000, 1_700_000_000, "timeout"),
            Some(TransferJobState::Retrying)
        );
        // Not ready before 1500ms.
        assert!(q.next_ready_job_id(1_200).is_none());
        assert_eq!(q.next_ready_job_id(1_500).as_deref(), Some(j.job_id.as_str()));

        assert!(q.mark_in_progress(&j.job_id));
        assert_eq!(
            q.mark_failed_attempt(&j.job_id, 1_500, 1_700_000_001, "wifi dropped"),
            Some(TransferJobState::Retrying)
        );
        assert!(q.mark_in_progress(&j.job_id));
        assert_eq!(
            q.mark_failed_attempt(&j.job_id, 5_500, 1_700_000_005, "still offline"),
            Some(TransferJobState::Failed)
        );
        assert_eq!(q.history().len(), 1);

        assert!(q.retry_now(&j.job_id, 6_000));
        assert!(q.mark_in_progress(&j.job_id));
        q.mark_completed(&j.job_id, 1_700_000_006, "uploaded");
        assert_eq!(q.history().len(), 2);
        assert_eq!(q.history()[1].state, TransferJobState::Completed);
    }
}
