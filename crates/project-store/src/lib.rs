#![forbid(unsafe_code)]
//! Versioned project persistence, safe relative paths, and atomic replacement.

pub mod atomic;
pub mod recovery;
pub mod schema;

pub use atomic::write_atomic;
pub use recovery::latest_backup_path;
pub use schema::{PROJECT_FILE_EXTENSION, validate_relative_asset_path};
