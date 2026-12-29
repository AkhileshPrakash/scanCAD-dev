#![forbid(unsafe_code)]
//! Versioned project persistence, lossless JSON codec, safe relative paths, and atomic replacement.

pub mod archive;
pub mod atomic;
pub mod folder;
pub mod json_codec;
pub mod library;
pub mod recovery;
pub mod schema;

pub use archive::{
    crc32, export_folder_archive, import_folder_archive, read_zip_store, write_zip_store,
    ArchiveEntry,
};
pub use atomic::write_atomic;
pub use folder::{
    serialize_project_json, ProjectDirs, PROJECT_ARCHIVE_EXTENSION, PROJECT_JSON_NAME, SUBDIRS,
};
pub use json_codec::{
    deserialize_preferences, deserialize_project_full, parse_json, serialize_preferences,
    serialize_project_full, JsonVal,
};
pub use library::{filter_library, scan_library, LibraryEntry};
pub use recovery::{
    create_revision_backup, detect_crash_temp_files, latest_backup_path, list_backups,
    prune_old_backups, restore_backup,
};
pub use schema::{validate_relative_asset_path, PROJECT_FILE_EXTENSION};
