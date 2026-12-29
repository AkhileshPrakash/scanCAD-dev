//! Capture session orchestration: adjustable preview resolutions (480p/720p/1080p),
//! low-resource preview mode, native max-resolution still capture selection,
//! auto-reconnect, countdown timer, stability-gated auto-capture, and batch queue.

use crate::device::CameraMode;

/// Adjustable live preview tier (never used for final digitization!).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewResolution {
    P480,
    P720,
    P1080,
}

impl PreviewResolution {
    pub fn max_dimensions(self) -> (u32, u32) {
        match self {
            PreviewResolution::P480 => (640, 480),
            PreviewResolution::P720 => (1280, 720),
            PreviewResolution::P1080 => (1920, 1080),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PreviewResolution::P480 => "480p",
            PreviewResolution::P720 => "720p",
            PreviewResolution::P1080 => "1080p",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureTriggerMode {
    Manual,
    Timer { seconds: u8 },
    StabilityAuto { required_stable_frames: u8 },
    Batch { target_count: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting { attempt: u32, max_attempts: u32 },
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureSessionConfig {
    pub preview_resolution: PreviewResolution,
    pub low_resource_mode: bool,
    pub live_marker_overlay: bool,
    pub live_boundary_guide: bool,
    pub trigger_mode: CaptureTriggerMode,
    pub max_reconnect_attempts: u32,
}

impl Default for CaptureSessionConfig {
    fn default() -> Self {
        Self {
            preview_resolution: PreviewResolution::P720,
            low_resource_mode: true,
            live_marker_overlay: true,
            live_boundary_guide: true,
            trigger_mode: CaptureTriggerMode::Manual,
            max_reconnect_attempts: 5,
        }
    }
}

/// Selects the highest native resolution mode reported by the camera for final still capture.
/// Never invents a mode that the device did not advertise.
pub fn select_native_still_mode(modes: &[CameraMode]) -> Option<&CameraMode> {
    modes
        .iter()
        .max_by_key(|m| (u64::from(m.width) * u64::from(m.height), m.fps_num))
}

/// Selects a lightweight preview mode matching the requested tier (or closest lower mode).
pub fn select_preview_mode(
    modes: &[CameraMode],
    tier: PreviewResolution,
    low_resource: bool,
) -> Option<&CameraMode> {
    let effective = if low_resource && tier == PreviewResolution::P1080 {
        PreviewResolution::P720
    } else {
        tier
    };
    let (max_w, max_h) = effective.max_dimensions();
    let max_pixels = u64::from(max_w) * u64::from(max_h);

    modes
        .iter()
        .filter(|m| u64::from(m.width) * u64::from(m.height) <= max_pixels)
        .max_by_key(|m| u64::from(m.width) * u64::from(m.height))
        .or_else(|| {
            modes
                .iter()
                .min_by_key(|m| u64::from(m.width) * u64::from(m.height))
        })
}

/// Tracks stability-gated auto-capture readiness.
/// Fires ONLY after `required_stable_frames` consecutive frames pass both stability AND quality checks.
#[derive(Debug, Clone)]
pub struct StabilityGate {
    required_frames: u8,
    consecutive_good_frames: u8,
}

impl StabilityGate {
    pub fn new(required_frames: u8) -> Self {
        Self {
            required_frames: required_frames.max(1),
            consecutive_good_frames: 0,
        }
    }

    /// Updates state with the latest frame's stability & quality verdict.
    /// Returns `true` when automatic capture is allowed to trigger.
    pub fn observe(&mut self, is_stable: bool, quality_passed: bool) -> bool {
        if is_stable && quality_passed {
            self.consecutive_good_frames = self.consecutive_good_frames.saturating_add(1);
            if self.consecutive_good_frames >= self.required_frames {
                self.consecutive_good_frames = 0;
                return true;
            }
        } else {
            self.consecutive_good_frames = 0;
        }
        false
    }

    pub fn progress(&self) -> (u8, u8) {
        (self.consecutive_good_frames, self.required_frames)
    }
}

/// Honest Android/DSLR file-import guidance (does NOT assume phone supports USB webcam mode).
pub fn android_mtp_import_steps() -> &'static [&'static str] {
    &[
        "1. Open the phone's main rear camera (disable ultrawide, beauty filters, and digital zoom).",
        "2. Place the flat pattern inside the measured calibration border with even lighting and zero glare.",
        "3. Capture at full native photo resolution keeping all 4 corner markers visible.",
        "4. Connect the phone via USB and choose 'File transfer / MTP' (no USB debugging or root needed).",
        "5. Import the original JPEG/PNG file directly into scanCAD — originals are never modified.",
    ]
}

/// Reconnect state helper returning next backoff delay in milliseconds.
pub fn next_reconnect_state(current: ConnectionState, max_attempts: u32) -> (ConnectionState, u64) {
    match current {
        ConnectionState::Connected
        | ConnectionState::Connecting
        | ConnectionState::Disconnected => {
            if max_attempts == 0 {
                (ConnectionState::Failed, 0)
            } else {
                (
                    ConnectionState::Reconnecting {
                        attempt: 1,
                        max_attempts,
                    },
                    500,
                )
            }
        }
        ConnectionState::Reconnecting { attempt, .. } if attempt < max_attempts => {
            let next = attempt + 1;
            let delay_ms = (500u64 << (attempt.min(4))).min(8000);
            (
                ConnectionState::Reconnecting {
                    attempt: next,
                    max_attempts,
                },
                delay_ms,
            )
        }
        _ => (ConnectionState::Failed, 0),
    }
}

#[derive(Debug, Clone, Default)]
pub struct BatchCaptureQueue {
    items: Vec<String>,
    completed: usize,
}

impl BatchCaptureQueue {
    pub fn enqueue(&mut self, path_or_label: impl Into<String>) {
        self.items.push(path_or_label.into());
    }

    pub fn next_item(&mut self) -> Option<String> {
        if self.items.is_empty() {
            None
        } else {
            self.completed += 1;
            Some(self.items.remove(0))
        }
    }

    pub fn pending(&self) -> usize {
        self.items.len()
    }

    pub fn completed(&self) -> usize {
        self.completed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modes() -> Vec<CameraMode> {
        vec![
            CameraMode {
                width: 640,
                height: 480,
                pixel_format: "YUYV".into(),
                fps_num: 30,
                fps_den: 1,
            },
            CameraMode {
                width: 1280,
                height: 720,
                pixel_format: "MJPG".into(),
                fps_num: 30,
                fps_den: 1,
            },
            CameraMode {
                width: 1920,
                height: 1080,
                pixel_format: "MJPG".into(),
                fps_num: 30,
                fps_den: 1,
            },
            CameraMode {
                width: 4000,
                height: 3000,
                pixel_format: "MJPG".into(),
                fps_num: 10,
                fps_den: 1,
            },
        ]
    }

    #[test]
    fn picks_native_still_and_capped_low_resource_preview() {
        let m = modes();
        assert_eq!(select_native_still_mode(&m).expect("still").width, 4000);
        assert_eq!(
            select_preview_mode(&m, PreviewResolution::P1080, true)
                .expect("prev")
                .width,
            1280
        );
        assert_eq!(
            select_preview_mode(&m, PreviewResolution::P1080, false)
                .expect("prev")
                .width,
            1920
        );
        assert_eq!(
            select_preview_mode(&m, PreviewResolution::P480, false)
                .expect("prev")
                .width,
            640
        );
    }

    #[test]
    fn stability_gate_requires_consecutive_good_frames() {
        let mut gate = StabilityGate::new(3);
        assert!(!gate.observe(true, true));
        assert!(!gate.observe(true, true));
        assert!(!gate.observe(false, true)); // movement resets counter
        assert_eq!(gate.progress(), (0, 3));
        assert!(!gate.observe(true, true));
        assert!(!gate.observe(true, true));
        assert!(gate.observe(true, true)); // fires on 3rd consecutive pass
    }

    #[test]
    fn reconnect_backoff_bounds_and_batch_queue_order() {
        let (s1, d1) = next_reconnect_state(ConnectionState::Connected, 2);
        assert_eq!(d1, 500);
        let (s2, d2) = next_reconnect_state(s1, 2);
        assert_eq!(d2, 1000);
        let (s3, _) = next_reconnect_state(s2, 2);
        assert_eq!(s3, ConnectionState::Failed);

        let mut q = BatchCaptureQueue::default();
        q.enqueue("a.jpg");
        q.enqueue("b.jpg");
        assert_eq!(q.next_item().as_deref(), Some("a.jpg"));
        assert_eq!(q.pending(), 1);
        assert_eq!(q.completed(), 1);
    }
}
