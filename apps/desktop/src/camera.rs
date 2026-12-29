//! Camera & phone-import screen state covering live preview profiles (`480p`/`720p`/`1080p`),
//! low-resource mode, countdown timer, stability-gated auto-capture, manual override flag,
//! live quality checks, batch queue, Windows Media Foundation / WPD probing, and Samsung Galaxy
//! M20 USB MTP import guidance (no ADB or separate APK required).

use scancad_capture::{
    samsung_m20_mtp_guide, BatchCaptureQueue, CaptureTriggerMode, PreviewResolution, StabilityGate,
};
use scancad_vision::ImageQualityReport;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureSourceChoice {
    FileImport,
    MtpFolderImport,
    UvcCamera,
}

#[derive(Debug, Clone)]
pub struct CameraPanelState {
    pub source_choice: CaptureSourceChoice,
    pub preview_preset: PreviewResolution,
    pub low_resource_mode: bool,
    pub trigger_mode: CaptureTriggerMode,
    pub timer_seconds: u32,
    pub manual_override_unverified: bool,
    pub show_marker_overlay: bool,
    pub show_guide_grid: bool,
    pub show_boundary_overlay: bool,
    pub import_folder_path: String,
    pub mtp_dest_dir: String,
    pub detected_uvc_devices: Vec<String>,
    pub detected_mtp_devices: Vec<String>,
    pub stability_gate: StabilityGate,
    pub batch_queue: BatchCaptureQueue,
    pub last_quality_report: Option<ImageQualityReport>,
    pub mtp_checklist: &'static [&'static str],
    pub status_message: String,
}

impl Default for CameraPanelState {
    fn default() -> Self {
        Self {
            source_choice: CaptureSourceChoice::FileImport,
            preview_preset: PreviewResolution::P720,
            low_resource_mode: true,
            trigger_mode: CaptureTriggerMode::Manual,
            timer_seconds: 3,
            manual_override_unverified: false,
            show_marker_overlay: true,
            show_guide_grid: true,
            show_boundary_overlay: true,
            import_folder_path: String::new(),
            mtp_dest_dir: "scancad_project/originals".to_string(),
            detected_uvc_devices: Vec::new(),
            detected_mtp_devices: Vec::new(),
            stability_gate: StabilityGate::new(3),
            batch_queue: BatchCaptureQueue::default(),
            last_quality_report: None,
            mtp_checklist: samsung_m20_mtp_guide(),
            status_message: "Use full-resolution JPEG/PNG import, Samsung Galaxy M20 USB MTP folder copy (no ADB required), or probe Windows UVC / WPD devices.".to_string(),
        }
    }
}
