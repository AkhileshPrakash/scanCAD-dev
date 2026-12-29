//! Approved folder-based project layout (`project.json`, `images/`, `calibration/`,
//! `patterns/`, `exports/`, `reports/`, `backups/`) with relative paths only.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use scancad_pattern_core::{Project, WorkflowState};

use crate::atomic::write_atomic;
use crate::schema::validate_relative_asset_path;

pub const PROJECT_JSON_NAME: &str = "project.json";
pub const PROJECT_ARCHIVE_EXTENSION: &str = "scancad";
/// Maximum immutable photograph size accepted during import to stay within low-RAM budgets.
pub const MAX_IMPORT_IMAGE_BYTES: u64 = 256 * 1024 * 1024;

pub const SUBDIRS: [&str; 6] = [
    "images",
    "calibration",
    "patterns",
    "exports",
    "reports",
    "backups",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectDirs {
    pub root: PathBuf,
    pub project_json: PathBuf,
    pub images: PathBuf,
    pub calibration: PathBuf,
    pub patterns: PathBuf,
    pub exports: PathBuf,
    pub reports: PathBuf,
    pub backups: PathBuf,
}

impl ProjectDirs {
    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            project_json: root.join(PROJECT_JSON_NAME),
            images: root.join("images"),
            calibration: root.join("calibration"),
            patterns: root.join("patterns"),
            exports: root.join("exports"),
            reports: root.join("reports"),
            backups: root.join("backups"),
            root,
        }
    }

    /// Creates the full folder structure on internal/external SSD, HDD, or USB storage.
    pub fn ensure_layout(&self) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        for sub in SUBDIRS {
            fs::create_dir_all(self.root.join(sub))?;
        }
        Ok(())
    }

    /// Safely resolves a stored relative asset path, rejecting traversal or absolute paths.
    pub fn resolve_relative(&self, relative: &str) -> Result<PathBuf, String> {
        validate_relative_asset_path(relative)?;
        Ok(self.root.join(relative))
    }

    /// Copies an original photograph into `images/` without modifying the source file.
    /// Refuses to overwrite an existing file with different content to protect immutability,
    /// rejects symlinks, and enforces `MAX_IMPORT_IMAGE_BYTES`.
    pub fn import_immutable_image(&self, src_path: &Path, target_name: &str) -> io::Result<String> {
        let rel = format!("images/{target_name}");
        validate_relative_asset_path(&rel)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let src_meta = fs::metadata(src_path)?;
        if src_meta.len() > MAX_IMPORT_IMAGE_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Source image '{}' is {} bytes, exceeding MAX_IMPORT_IMAGE_BYTES ({MAX_IMPORT_IMAGE_BYTES}).",
                    src_path.display(),
                    src_meta.len()
                ),
            ));
        }
        self.ensure_layout()?;
        let dst = self.root.join(&rel);
        if let Ok(dst_meta) = fs::symlink_metadata(&dst) {
            if dst_meta.file_type().is_symlink() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "Destination '{}' is a symlink; refusing import.",
                        dst.display()
                    ),
                ));
            }
            if dst_meta.len() != src_meta.len() {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!(
                        "Original image '{}' already exists with different size; refusing overwrite.",
                        dst.display()
                    ),
                ));
            }
            let src_bytes = fs::read(src_path)?;
            let existing = fs::read(&dst)?;
            if existing != src_bytes {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!(
                        "Original image '{}' already exists with different bytes; refusing overwrite.",
                        dst.display()
                    ),
                ));
            }
            return Ok(rel);
        }
        let src_bytes = fs::read(src_path)?;
        write_atomic(&dst, &src_bytes)?;
        Ok(rel)
    }

    /// Writes `project.json` atomically using lossless pure-Rust JSON serialization.
    pub fn save_project_json(&self, project: &Project) -> io::Result<()> {
        self.ensure_layout()?;
        let json = crate::json_codec::serialize_project_full(project);
        write_atomic(&self.project_json, json.as_bytes())
    }

    /// Reads and restores `project.json` losslessly without external serde crates.
    /// Never creates a missing directory or blank replacement file (safe on drive disconnect).
    pub fn load_project_json(&self) -> io::Result<Project> {
        if !self.root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!(
                    "Project directory '{}' is unavailable (moved or disconnected); no replacement created.",
                    self.root.display()
                ),
            ));
        }
        let text = fs::read_to_string(&self.project_json)?;
        crate::json_codec::deserialize_project_full(&text)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn workflow_str(state: WorkflowState) -> &'static str {
    match state {
        WorkflowState::Empty => "EMPTY",
        WorkflowState::SourceSelected => "SOURCE_SELECTED",
        WorkflowState::CalibrationUnverified => "CALIBRATION_UNVERIFIED",
        WorkflowState::Calibrated => "CALIBRATED",
        WorkflowState::Rejected => "REJECTED",
        WorkflowState::Segmented => "SEGMENTED",
        WorkflowState::Editing => "EDITING",
        WorkflowState::Reviewed => "REVIEWED",
        WorkflowState::ExportValidated => "EXPORT_VALIDATED",
        WorkflowState::Exported => "EXPORTED",
    }
}

/// Deterministic zero-dependency summary JSON serializer for `project.json`.
/// For full lossless round-trip persistence, use `json_codec::serialize_project_full` /
/// `ProjectDirs::save_project_json`.
pub fn serialize_project_json(project: &Project) -> String {
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str(&format!(
        "  \"schema_version\": {},\n",
        project.schema_version
    ));
    s.push_str(&format!(
        "  \"project_id\": \"{}\",\n",
        json_escape(&project.project_id)
    ));
    s.push_str(&format!(
        "  \"title\": \"{}\",\n",
        json_escape(&project.title)
    ));
    s.push_str(&format!(
        "  \"style_code\": \"{}\",\n",
        json_escape(&project.style_code)
    ));
    s.push_str("  \"tags\": [");
    for (i, t) in project.tags.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        s.push_str(&format!("\"{}\"", json_escape(t)));
    }
    s.push_str("],\n");
    s.push_str(&format!("  \"revision\": {},\n", project.revision));
    s.push_str(&format!(
        "  \"workflow_state\": \"{}\",\n",
        workflow_str(project.workflow_state)
    ));
    s.push_str(&format!("  \"source_count\": {},\n", project.sources.len()));
    s.push_str(&format!(
        "  \"profile_count\": {},\n",
        project.profiles.len()
    ));
    s.push_str(&format!(
        "  \"transform_count\": {},\n",
        project.transforms.len()
    ));
    s.push_str("  \"sources\": [\n");
    for (i, src) in project.sources.iter().enumerate() {
        let comma = if i + 1 < project.sources.len() {
            ","
        } else {
            ""
        };
        s.push_str(&format!(
            "    {{\"id\": \"{}\", \"relative_path\": \"{}\", \"sha256_hex\": \"{}\", \"width_px\": {}, \"height_px\": {}, \"exif_orientation\": {}}}{comma}\n",
            json_escape(&src.id),
            json_escape(&src.relative_path),
            json_escape(&src.sha256_hex),
            src.original_width_px,
            src.original_height_px,
            src.exif_orientation
        ));
    }
    s.push_str("  ],\n");
    s.push_str("  \"pieces\": [\n");
    for (i, p) in project.pieces.iter().enumerate() {
        let comma = if i + 1 < project.pieces.len() {
            ","
        } else {
            ""
        };
        s.push_str(&format!(
            "    {{\"id\": \"{}\", \"name\": \"{}\", \"style_code\": \"{}\", \"size\": \"{}\", \"quantity\": {}, \"material\": \"{}\", \"on_fold\": {}, \"segments\": {}, \"notches\": {}, \"drills\": {}, \"internal_lines\": {}, \"sa_edges\": {}, \"has_grain\": {}, \"review_state\": \"{:?}\"}}{comma}\n",
            json_escape(&p.id),
            json_escape(&p.name),
            json_escape(&p.style_code),
            json_escape(&p.size),
            p.quantity,
            json_escape(&p.material),
            p.on_fold,
            p.cut_boundary.segments.len(),
            p.notches.len(),
            p.drill_points.len(),
            p.internal_lines.len(),
            p.edge_seam_allowances.len(),
            p.grain_line.is_some(),
            p.review_state
        ));
    }
    s.push_str("  ],\n");
    s.push_str("  \"warnings\": [");
    for (i, w) in project.warnings.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        s.push_str(&format!("\"{}\"", json_escape(w)));
    }
    s.push_str("]\n}\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        std::env::temp_dir().join(format!("scancad_folder_{tag}_{nanos}"))
    }

    #[test]
    fn creates_full_project_layout_and_saves_atomic_json() {
        let root = temp_dir("layout");
        let dirs = ProjectDirs::from_root(&root);
        let proj = Project::new("proj_1", "Polo Shirt");
        dirs.save_project_json(&proj).expect("save");
        for sub in SUBDIRS {
            assert!(root.join(sub).is_dir(), "missing subdir {sub}");
        }
        let body = fs::read_to_string(&dirs.project_json).expect("read");
        assert!(body.contains("\"title\": \"Polo Shirt\""));
        assert!(dirs.resolve_relative("../escape").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn immutable_image_import_refuses_different_overwrite() {
        let root = temp_dir("immut");
        let src_a = temp_dir("src_a.bin");
        let src_b = temp_dir("src_b.bin");
        fs::write(&src_a, b"ORIGINAL_BYTES_A").expect("write a");
        fs::write(&src_b, b"MODIFIED_BYTES_B").expect("write b");

        let dirs = ProjectDirs::from_root(&root);
        let rel = dirs
            .import_immutable_image(&src_a, "capture1.jpg")
            .expect("import a");
        assert_eq!(rel, "images/capture1.jpg");
        assert!(dirs.import_immutable_image(&src_a, "capture1.jpg").is_ok());
        assert!(dirs.import_immutable_image(&src_b, "capture1.jpg").is_err());

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_file(&src_a);
        let _ = fs::remove_file(&src_b);
    }

    #[test]
    fn load_missing_root_fails_without_creating_directory() {
        let root = temp_dir("disconnected");
        let dirs = ProjectDirs::from_root(&root);
        let err = dirs
            .load_project_json()
            .expect_err("must fail on missing root");
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        assert!(err.to_string().contains("no replacement created"));
        assert!(!root.exists());
    }
}
