//! Lightweight local project library scanner & search index.
//! Reads only `project.json` metadata — never decodes 12 MP images into RAM while browsing.

use std::fs;
use std::path::{Path, PathBuf};

use crate::folder::PROJECT_JSON_NAME;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryEntry {
    pub folder: PathBuf,
    pub title: String,
    pub style_code: String,
    pub workflow_state: String,
    pub piece_count: usize,
    pub has_recovery_marker: bool,
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\": \"");
    let start = json.find(&needle)? + needle.len();
    let rest = &json[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn extract_json_usize(json: &str, key: &str) -> Option<usize> {
    let needle = format!("\"{key}\": ");
    let start = json.find(&needle)? + needle.len();
    let digits: String = json[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

/// Scans direct child project folders inside `storage_root` for `project.json`.
pub fn scan_library(storage_root: &Path) -> Vec<LibraryEntry> {
    let mut entries = Vec::new();
    let Ok(dir) = fs::read_dir(storage_root) else {
        return entries;
    };
    for item in dir.flatten() {
        let folder = item.path();
        if !folder.is_dir() {
            continue;
        }
        let manifest = folder.join(PROJECT_JSON_NAME);
        if !manifest.is_file() {
            continue;
        }
        let Ok(text) = fs::read_to_string(&manifest) else {
            continue;
        };
        let title = extract_json_string(&text, "title").unwrap_or_else(|| {
            folder
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        });
        let style_code = extract_json_string(&text, "style_code").unwrap_or_default();
        let workflow_state =
            extract_json_string(&text, "workflow_state").unwrap_or_else(|| "UNKNOWN".to_string());
        let piece_count = text
            .matches("\"boundary_role\"")
            .count()
            .max(extract_json_usize(&text, "piece_count").unwrap_or(0))
            .max(text.matches("\"sa_edges\"").count());
        let has_recovery_marker = folder
            .join(format!(".{PROJECT_JSON_NAME}.scancad_tmp"))
            .exists();
        entries.push(LibraryEntry {
            folder,
            title,
            style_code,
            workflow_state,
            piece_count,
            has_recovery_marker,
        });
    }
    entries.sort_by_key(|a| a.title.to_lowercase());
    entries
}

/// Filters library entries case-insensitively across title, style code, and workflow state.
pub fn filter_library<'a>(entries: &'a [LibraryEntry], query: &str) -> Vec<&'a LibraryEntry> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return entries.iter().collect();
    }
    entries
        .iter()
        .filter(|e| {
            e.title.to_lowercase().contains(&q)
                || e.style_code.to_lowercase().contains(&q)
                || e.workflow_state.to_lowercase().contains(&q)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::ProjectDirs;
    use scancad_pattern_core::Project;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn scans_and_filters_library_without_loading_images() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("scancad_lib_{nanos}"));
        let mut p1 = Project::new("1", "Polo Shirt Front");
        p1.style_code = "POLO-2026".into();
        let p2 = Project::new("2", "Trouser Waistband");
        ProjectDirs::from_root(root.join("polo"))
            .save_project_json(&p1)
            .expect("s1");
        ProjectDirs::from_root(root.join("trouser"))
            .save_project_json(&p2)
            .expect("s2");

        let all = scan_library(&root);
        assert_eq!(all.len(), 2);
        let hits = filter_library(&all, "polo-2026");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Polo Shirt Front");
        let _ = fs::remove_dir_all(&root);
    }
}
