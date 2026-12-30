#![forbid(unsafe_code)]
//! Shared offline project storage, capture metadata, retry/backoff transfer queue,
//! and JSON-returning bridge helpers consumed by the Android JNI adapter and Desktop tests.

pub mod bridge_api;
pub mod model;
pub mod queue;
pub mod store;

pub use bridge_api::{
    analyze_capture_frame_json, build_signed_upload_headers_json, export_project_package,
    generate_charuco_board_svg_doc, parse_pairing_uri_json,
};
pub use model::{
    CalibrationBadge, CaptureItem, CaptureProject, PatternPieceKind, TransferHistoryEntry,
    TransferJobState,
};
pub use queue::{TransferJob, TransferQueue, BACKOFF_SCHEDULE_MS};
pub use store::{
    downscale_grayscale_thumbnail, DuplicateGroup, OfflineCaptureStore, SortOrder, StoreError,
};
