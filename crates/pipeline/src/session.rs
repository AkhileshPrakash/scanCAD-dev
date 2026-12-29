//! Session autosave, backup rotation, and preferences persistence coordinator.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use scancad_pattern_core::{Project, SessionPreferences};
use scancad_project_store::{
    create_revision_backup, deserialize_preferences, detect_crash_temp_files,
    serialize_preferences, write_atomic, ProjectDirs,
};

pub const PREFERENCES_FILENAME: &str = "preferences.json";

/// Atomically saves a project folder and rotates revision backups to `retention_count`.
pub fn autosave_project_with_backup(
    root: &Path,
    project: &Project,
    retention_count: usize,
) -> io::Result<PathBuf> {
    let dirs = ProjectDirs::from_root(root);
    dirs.save_project_json(project)?;
    let backup = create_revision_backup(
        &dirs.project_json,
        &dirs.backups,
        project.revision,
        retention_count,
    )?;
    Ok(backup)
}

/// Checks whether a project folder contains leftover temporary crash files.
pub fn check_project_crash_markers(root: &Path) -> io::Result<Vec<PathBuf>> {
    let dirs = ProjectDirs::from_root(root);
    Ok(detect_crash_temp_files(&dirs.root))
}

/// Saves `SessionPreferences` atomically to `<config_dir>/preferences.json`.
pub fn save_preferences_file(config_dir: &Path, prefs: &SessionPreferences) -> io::Result<PathBuf> {
    fs::create_dir_all(config_dir)?;
    let path = config_dir.join(PREFERENCES_FILENAME);
    let json = serialize_preferences(prefs);
    write_atomic(&path, json.as_bytes())?;
    Ok(path)
}

/// Loads `SessionPreferences`, gracefully falling back to defaults if file is missing.
pub fn load_preferences_file(config_dir: &Path) -> Result<SessionPreferences, String> {
    let path = config_dir.join(PREFERENCES_FILENAME);
    if !path.exists() {
        return Ok(SessionPreferences::default());
    }
    let body = fs::read_to_string(&path)
        .map_err(|e| format!("Failed reading preferences '{}': {e}", path.display()))?;
    deserialize_preferences(&body)
}
