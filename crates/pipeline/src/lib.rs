#![forbid(unsafe_code)]
//! Pipeline orchestration shared identically between `apps/desktop` and `apps/cli`.

pub mod batch;
pub mod digitize;
pub mod jobs;
pub mod report;
pub mod session;
pub mod workflow;

pub use batch::{run_batch_sequential, BatchJobItem, BatchJobPlan, BatchJobStatus};
pub use digitize::{
    digitize_grayscale_buffer, digitize_image_bytes, digitize_image_file, DigitizeOptions,
    DigitizeResult, RoiRectPx,
};
pub use jobs::CancelToken;
pub use scancad_vision::Polarity;
pub use session::{
    autosave_project_with_backup, check_project_crash_markers, load_preferences_file,
    save_preferences_file, PREFERENCES_FILENAME,
};
pub use workflow::build_synthetic_demo_project;
