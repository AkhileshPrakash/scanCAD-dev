//! Bounded sequential batch job orchestrator (1 heavy job at a time to protect 8–10 GB RAM laptops).

use std::path::PathBuf;

use crate::jobs::CancelToken;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchJobStatus {
    Pending,
    Completed,
    Cancelled,
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct BatchJobItem {
    pub id: String,
    pub label: String,
    pub source_path: PathBuf,
    pub status: BatchJobStatus,
}

#[derive(Debug, Clone, Default)]
pub struct BatchJobPlan {
    pub items: Vec<BatchJobItem>,
}

impl BatchJobPlan {
    pub fn push(&mut self, id: impl Into<String>, label: impl Into<String>, path: PathBuf) {
        self.items.push(BatchJobItem {
            id: id.into(),
            label: label.into(),
            source_path: path,
            status: BatchJobStatus::Pending,
        });
    }

    pub fn completed_count(&self) -> usize {
        self.items
            .iter()
            .filter(|i| matches!(i.status, BatchJobStatus::Completed))
            .count()
    }

    pub fn failed_count(&self) -> usize {
        self.items
            .iter()
            .filter(|i| matches!(i.status, BatchJobStatus::Failed(_)))
            .count()
    }
}

/// Runs jobs strictly sequentially, honoring `CancelToken` before each item.
pub fn run_batch_sequential<F>(
    plan: &mut BatchJobPlan,
    cancel: &CancelToken,
    mut worker: F,
) -> usize
where
    F: FnMut(&BatchJobItem) -> Result<(), String>,
{
    let mut processed = 0usize;
    for item in plan.items.iter_mut() {
        if cancel.is_cancelled() {
            item.status = BatchJobStatus::Cancelled;
            continue;
        }
        match worker(item) {
            Ok(()) => {
                item.status = BatchJobStatus::Completed;
                processed += 1;
            }
            Err(e) => {
                item.status = BatchJobStatus::Failed(e);
            }
        }
    }
    processed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequential_batch_respects_cancel_token() {
        let mut plan = BatchJobPlan::default();
        plan.push("1", "First", PathBuf::from("a.jpg"));
        plan.push("2", "Second", PathBuf::from("b.jpg"));
        let cancel = CancelToken::new();
        let done = run_batch_sequential(&mut plan, &cancel, |item| {
            if item.id == "1" {
                cancel.cancel();
            }
            Ok(())
        });
        assert_eq!(done, 1);
        assert_eq!(plan.items[0].status, BatchJobStatus::Completed);
        assert_eq!(plan.items[1].status, BatchJobStatus::Cancelled);
    }
}
