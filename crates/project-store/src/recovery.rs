use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::atomic::write_atomic;

/// Returns the sibling `.bak` recovery path if it exists on disk.
pub fn latest_backup_path(target: &Path) -> Option<PathBuf> {
    let file_name = target.file_name()?.to_str()?;
    let bak = target
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!("{file_name}.bak"));
    if bak.exists() {
        Some(bak)
    } else {
        None
    }
}

/// Detects leftover atomic temporary files indicating an interrupted save / crash.
pub fn detect_crash_temp_files(project_root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(rd) = fs::read_dir(project_root) else {
        return found;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.ends_with(".scancad_tmp"))
        {
            found.push(p);
        }
    }
    found
}

/// Saves a numbered revision backup inside `backups/` and applies retention pruning.
pub fn create_revision_backup(
    project_json: &Path,
    backups_dir: &Path,
    revision: u64,
    retention_count: usize,
) -> io::Result<PathBuf> {
    fs::create_dir_all(backups_dir)?;
    let bytes = fs::read(project_json)?;
    let dest = backups_dir.join(format!("project_rev_{revision:06}.json"));
    write_atomic(&dest, &bytes)?;
    prune_old_backups(backups_dir, retention_count.max(1))?;
    Ok(dest)
}

/// Lists revision backup files sorted newest-first by filename.
pub fn list_backups(backups_dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(backups_dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("project_rev_") && n.ends_with(".json"))
        })
        .collect();
    files.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    files
}

/// Keeps only the newest `retention_count` revision backups.
pub fn prune_old_backups(backups_dir: &Path, retention_count: usize) -> io::Result<usize> {
    let files = list_backups(backups_dir);
    let mut removed = 0;
    for old in files.into_iter().skip(retention_count.max(1)) {
        fs::remove_file(old)?;
        removed += 1;
    }
    Ok(removed)
}

/// Restores a selected backup atomically over `project_json`, preserving a `.bak` of the replaced state.
pub fn restore_backup(backup_file: &Path, project_json: &Path) -> io::Result<()> {
    let bytes = fs::read(backup_file)?;
    write_atomic(project_json, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn creates_prunes_and_restores_revision_backups() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("scancad_rec_{nanos}"));
        let backups = root.join("backups");
        let pjson = root.join("project.json");
        fs::create_dir_all(&root).expect("mkdir");

        for rev in 1..=5u64 {
            write_atomic(&pjson, format!("{{\"revision\": {rev}}}").as_bytes()).expect("write");
            create_revision_backup(&pjson, &backups, rev, 3).expect("backup");
        }
        let kept = list_backups(&backups);
        assert_eq!(kept.len(), 3);
        assert!(kept[0].to_string_lossy().contains("000005"));

        // Corrupt live file and restore rev 4.
        write_atomic(&pjson, b"CORRUPTED").expect("corrupt");
        let rev4 = backups.join("project_rev_000004.json");
        restore_backup(&rev4, &pjson).expect("restore");
        let restored = fs::read_to_string(&pjson).expect("read");
        assert!(restored.contains("\"revision\": 4"));
        let _ = fs::remove_dir_all(&root);
    }
}
