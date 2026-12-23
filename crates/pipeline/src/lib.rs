#![forbid(unsafe_code)]
//! Pipeline orchestration shared identically between `apps/desktop` and `apps/cli`.

pub mod jobs;
pub mod report;
pub mod workflow;

pub use jobs::CancelToken;
pub use workflow::build_synthetic_demo_project;
