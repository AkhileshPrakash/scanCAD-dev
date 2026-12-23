use std::path::{Path, PathBuf};

/// Returns the sibling `.bak` recovery path if it exists on disk.
pub fn latest_backup_path(target: &Path) -> Option<PathBuf> {
    let file_name = target.file_name()?.to_str()?;
    let bak = target
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!("{file_name}.bak"));
    if bak.exists() { Some(bak) } else { None }
}
