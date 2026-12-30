//! Atomic offline project store, search/sort, duplicate SHA-256 detection,
//! confirm-gated deletion, and non-destructive thumbnail downscaling.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use scancad_capture::sha256_hex;
use scancad_project_store::{parse_json, validate_relative_asset_path, write_atomic, JsonVal};
use scancad_transfer_protocol::{sanitize_filename, unix_timestamp_secs};

use crate::model::{
    CalibrationBadge, CaptureItem, CaptureProject, PatternPieceKind,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    NewestFirst,
    OldestFirst,
    NameAsc,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateGroup {
    pub sha256: String,
    pub capture_ids: Vec<(String, String)>, // (project_id, capture_id)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError(pub String);

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StoreError {}

fn json_esc(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    for ch in input.chars() {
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

fn s_get(map: &BTreeMap<String, JsonVal>, key: &str) -> Option<String> {
    match map.get(key) {
        Some(JsonVal::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

fn u_get(map: &BTreeMap<String, JsonVal>, key: &str) -> Option<u64> {
    match map.get(key) {
        Some(JsonVal::Number(n)) if n.is_finite() && *n >= 0.0 => Some(n.round() as u64),
        _ => None,
    }
}

fn f_get(map: &BTreeMap<String, JsonVal>, key: &str) -> Option<f64> {
    match map.get(key) {
        Some(JsonVal::Number(n)) if n.is_finite() => Some(*n),
        _ => None,
    }
}

fn b_get(map: &BTreeMap<String, JsonVal>, key: &str) -> Option<bool> {
    match map.get(key) {
        Some(JsonVal::Bool(b)) => Some(*b),
        _ => None,
    }
}

/// Offline-first store backed by `store_index.json` written atomically with backup recovery.
#[derive(Debug)]
pub struct OfflineCaptureStore {
    root_dir: PathBuf,
    projects: BTreeMap<String, CaptureProject>,
    next_seq: u64,
}

impl OfflineCaptureStore {
    pub fn open(root_dir: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let root_dir = root_dir.into();
        fs::create_dir_all(&root_dir)
            .map_err(|e| StoreError(format!("Cannot create store dir: {e}")))?;
        let mut store = Self {
            root_dir,
            projects: BTreeMap::new(),
            next_seq: 1,
        };
        let index_path = store.index_path();
        let backup_path = store.backup_path();
        if index_path.exists() {
            match store.load_from(&index_path) {
                Ok(()) => return Ok(store),
                Err(_) if backup_path.exists() => {
                    store.load_from(&backup_path)?;
                    return Ok(store);
                }
                Err(e) => return Err(e),
            }
        } else if backup_path.exists() {
            store.load_from(&backup_path)?;
        }
        Ok(store)
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    fn index_path(&self) -> PathBuf {
        self.root_dir.join("store_index.json")
    }

    fn backup_path(&self) -> PathBuf {
        self.root_dir.join("store_index.backup.json")
    }

    pub fn save(&self) -> Result<(), StoreError> {
        let json = self.to_json();
        let idx = self.index_path();
        if idx.exists() {
            if let Ok(prev) = fs::read(&idx) {
                let _ = write_atomic(&self.backup_path(), &prev);
            }
        }
        write_atomic(&idx, json.as_bytes())
            .map_err(|e| StoreError(format!("Atomic store save failed: {e}")))
    }

    pub fn create_project(
        &mut self,
        name: &str,
        garment_style: &str,
        notes: &str,
    ) -> Result<CaptureProject, StoreError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(StoreError("Project name must not be empty".to_string()));
        }
        let now = unix_timestamp_secs();
        let id = format!("proj-{:04}", self.next_seq);
        self.next_seq += 1;
        let proj = CaptureProject {
            project_id: id.clone(),
            name: trimmed.to_string(),
            garment_style: garment_style.trim().to_string(),
            notes: notes.trim().to_string(),
            created_at_unix: now,
            updated_at_unix: now,
            captures: Vec::new(),
        };
        let proj_dir = self.root_dir.join(&id);
        fs::create_dir_all(&proj_dir)
            .map_err(|e| StoreError(format!("Cannot create project folder: {e}")))?;
        self.projects.insert(id, proj.clone());
        self.save()?;
        Ok(proj)
    }

    pub fn get_project(&self, project_id: &str) -> Option<&CaptureProject> {
        self.projects.get(project_id)
    }

    pub fn rename_project(&mut self, project_id: &str, new_name: &str) -> Result<(), StoreError> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err(StoreError("Project name must not be empty".to_string()));
        }
        let proj = self
            .projects
            .get_mut(project_id)
            .ok_or_else(|| StoreError(format!("Unknown project '{project_id}'")))?;
        proj.name = trimmed.to_string();
        proj.updated_at_unix = unix_timestamp_secs();
        self.save()
    }

    /// Lists projects filtered by substring query and sorted deterministically.
    pub fn list_projects(&self, query: &str, sort: SortOrder) -> Vec<&CaptureProject> {
        let q = query.trim().to_ascii_lowercase();
        let mut items: Vec<&CaptureProject> = self
            .projects
            .values()
            .filter(|p| {
                q.is_empty()
                    || p.name.to_ascii_lowercase().contains(&q)
                    || p.garment_style.to_ascii_lowercase().contains(&q)
                    || p.notes.to_ascii_lowercase().contains(&q)
            })
            .collect();
        match sort {
            SortOrder::NewestFirst => {
                items.sort_by(|a, b| b.updated_at_unix.cmp(&a.updated_at_unix).then(a.project_id.cmp(&b.project_id)));
            }
            SortOrder::OldestFirst => {
                items.sort_by(|a, b| a.created_at_unix.cmp(&b.created_at_unix).then(a.project_id.cmp(&b.project_id)));
            }
            SortOrder::NameAsc => {
                items.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
            }
        }
        items
    }

    /// Stores an immutable copy of original capture bytes inside the project folder.
    /// Originals are NEVER downscaled or overwritten.
    #[allow(clippy::too_many_arguments)]
    pub fn add_capture_bytes(
        &mut self,
        project_id: &str,
        piece_name: &str,
        piece_kind: PatternPieceKind,
        filename: &str,
        image_bytes: &[u8],
        width: u32,
        height: u32,
        exif_orientation: u8,
        sharpness_laplacian: f64,
        quality_ready: bool,
        calibration_badge: CalibrationBadge,
        notes: &str,
    ) -> Result<CaptureItem, StoreError> {
        let safe_name = sanitize_filename(filename).map_err(StoreError)?;
        if !self.projects.contains_key(project_id) {
            return Err(StoreError(format!("Unknown project '{project_id}'")));
        }
        let cid = format!("cap-{:05}", self.next_seq);
        self.next_seq += 1;
        let rel = format!("{project_id}/{cid}_{safe_name}");
        validate_relative_asset_path(&rel).map_err(StoreError)?;
        let abs = self.root_dir.join(&rel);
        if let Some(parent) = abs.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| StoreError(format!("Cannot create capture directory: {e}")))?;
        }
        write_atomic(&abs, image_bytes)
            .map_err(|e| StoreError(format!("Failed writing original capture: {e}")))?;
        let now = unix_timestamp_secs();
        let item = CaptureItem {
            capture_id: cid,
            piece_name: piece_name.trim().to_string(),
            piece_kind,
            relative_image_path: rel,
            sha256: sha256_hex(image_bytes),
            byte_len: image_bytes.len() as u64,
            width,
            height,
            exif_orientation: exif_orientation.clamp(1, 8),
            sharpness_laplacian,
            quality_ready,
            calibration_badge,
            captured_at_unix: now,
            notes: notes.trim().to_string(),
            transferred_at_unix: None,
        };
        let proj = self.projects.get_mut(project_id).expect("checked");
        proj.captures.push(item.clone());
        proj.updated_at_unix = now;
        self.save()?;
        Ok(item)
    }

    pub fn rename_capture(
        &mut self,
        project_id: &str,
        capture_id: &str,
        new_piece_name: &str,
        new_kind: PatternPieceKind,
    ) -> Result<(), StoreError> {
        let proj = self
            .projects
            .get_mut(project_id)
            .ok_or_else(|| StoreError(format!("Unknown project '{project_id}'")))?;
        let item = proj
            .captures
            .iter_mut()
            .find(|c| c.capture_id == capture_id)
            .ok_or_else(|| StoreError(format!("Unknown capture '{capture_id}'")))?;
        item.piece_name = new_piece_name.trim().to_string();
        item.piece_kind = new_kind;
        proj.updated_at_unix = unix_timestamp_secs();
        self.save()
    }

    /// Requires explicit `confirmed == true` so captures are never deleted accidentally.
    pub fn delete_capture(
        &mut self,
        project_id: &str,
        capture_id: &str,
        confirmed: bool,
    ) -> Result<(), StoreError> {
        if !confirmed {
            return Err(StoreError(
                "Capture deletion requires explicit user confirmation".to_string(),
            ));
        }
        let proj = self
            .projects
            .get_mut(project_id)
            .ok_or_else(|| StoreError(format!("Unknown project '{project_id}'")))?;
        let pos = proj
            .captures
            .iter()
            .position(|c| c.capture_id == capture_id)
            .ok_or_else(|| StoreError(format!("Unknown capture '{capture_id}'")))?;
        let removed = proj.captures.remove(pos);
        proj.updated_at_unix = unix_timestamp_secs();
        let abs = self.root_dir.join(&removed.relative_image_path);
        let _ = fs::remove_file(abs);
        self.save()
    }

    pub fn read_capture_bytes(&self, item: &CaptureItem) -> Result<Vec<u8>, StoreError> {
        validate_relative_asset_path(&item.relative_image_path).map_err(StoreError)?;
        fs::read(self.root_dir.join(&item.relative_image_path))
            .map_err(|e| StoreError(format!("Cannot read capture bytes: {e}")))
    }

    /// Finds exact duplicate images across all projects via SHA-256 (never auto-deletes).
    pub fn find_duplicates(&self) -> Vec<DuplicateGroup> {
        let mut by_hash: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for proj in self.projects.values() {
            for cap in &proj.captures {
                by_hash
                    .entry(cap.sha256.clone())
                    .or_default()
                    .push((proj.project_id.clone(), cap.capture_id.clone()));
            }
        }
        by_hash
            .into_iter()
            .filter(|(_, list)| list.len() > 1)
            .map(|(sha256, capture_ids)| DuplicateGroup { sha256, capture_ids })
            .collect()
    }

    pub fn to_json(&self) -> String {
        let mut projects_json = String::new();
        for (pi, proj) in self.projects.values().enumerate() {
            if pi > 0 {
                projects_json.push(',');
            }
            let mut caps_json = String::new();
            for (ci, c) in proj.captures.iter().enumerate() {
                if ci > 0 {
                    caps_json.push(',');
                }
                let tx_json = match c.transferred_at_unix {
                    Some(ts) => ts.to_string(),
                    None => "null".to_string(),
                };
                caps_json.push_str(&format!(
                    "{{\"capture_id\":\"{}\",\"piece_name\":\"{}\",\"piece_kind\":\"{}\",\"relative_image_path\":\"{}\",\"sha256\":\"{}\",\"byte_len\":{},\"width\":{},\"height\":{},\"exif_orientation\":{},\"sharpness_laplacian\":{:.4},\"quality_ready\":{},\"calibration_badge\":\"{}\",\"captured_at_unix\":{},\"notes\":\"{}\",\"transferred_at_unix\":{tx_json}}}",
                    json_esc(&c.capture_id),
                    json_esc(&c.piece_name),
                    json_esc(c.piece_kind.as_str()),
                    json_esc(&c.relative_image_path),
                    json_esc(&c.sha256),
                    c.byte_len,
                    c.width,
                    c.height,
                    c.exif_orientation,
                    c.sharpness_laplacian,
                    c.quality_ready,
                    json_esc(c.calibration_badge.as_str()),
                    c.captured_at_unix,
                    json_esc(&c.notes),
                ));
            }
            projects_json.push_str(&format!(
                "{{\"project_id\":\"{}\",\"name\":\"{}\",\"garment_style\":\"{}\",\"notes\":\"{}\",\"created_at_unix\":{},\"updated_at_unix\":{},\"captures\":[{caps_json}]}}",
                json_esc(&proj.project_id),
                json_esc(&proj.name),
                json_esc(&proj.garment_style),
                json_esc(&proj.notes),
                proj.created_at_unix,
                proj.updated_at_unix,
            ));
        }
        format!(
            "{{\"schema_version\":1,\"next_seq\":{},\"projects\":[{projects_json}]}}",
            self.next_seq
        )
    }

    fn load_from(&mut self, path: &Path) -> Result<(), StoreError> {
        let raw = fs::read_to_string(path)
            .map_err(|e| StoreError(format!("Cannot read store '{}': {e}", path.display())))?;
        let val = parse_json(&raw).map_err(|e| StoreError(format!("Corrupt store JSON: {e}")))?;
        let JsonVal::Object(root) = val else {
            return Err(StoreError("Store root must be a JSON object".to_string()));
        };
        self.next_seq = u_get(&root, "next_seq").unwrap_or(1).max(1);
        self.projects.clear();
        if let Some(JsonVal::Array(arr)) = root.get("projects") {
            for pv in arr {
                let JsonVal::Object(pm) = pv else {
                    continue;
                };
                let Some(project_id) = s_get(pm, "project_id") else {
                    continue;
                };
                let mut captures = Vec::new();
                if let Some(JsonVal::Array(carr)) = pm.get("captures") {
                    for cv in carr {
                        let JsonVal::Object(cm) = cv else {
                            continue;
                        };
                        let Some(capture_id) = s_get(cm, "capture_id") else {
                            continue;
                        };
                        let Some(rel) = s_get(cm, "relative_image_path") else {
                            continue;
                        };
                        if validate_relative_asset_path(&rel).is_err() {
                            continue;
                        }
                        captures.push(CaptureItem {
                            capture_id,
                            piece_name: s_get(cm, "piece_name").unwrap_or_default(),
                            piece_kind: PatternPieceKind::parse(
                                &s_get(cm, "piece_kind").unwrap_or_default(),
                            ),
                            relative_image_path: rel,
                            sha256: s_get(cm, "sha256").unwrap_or_default(),
                            byte_len: u_get(cm, "byte_len").unwrap_or(0),
                            width: u_get(cm, "width").unwrap_or(0) as u32,
                            height: u_get(cm, "height").unwrap_or(0) as u32,
                            exif_orientation: u_get(cm, "exif_orientation").unwrap_or(1).clamp(1, 8)
                                as u8,
                            sharpness_laplacian: f_get(cm, "sharpness_laplacian").unwrap_or(0.0),
                            quality_ready: b_get(cm, "quality_ready").unwrap_or(false),
                            calibration_badge: CalibrationBadge::parse(
                                &s_get(cm, "calibration_badge").unwrap_or_default(),
                            ),
                            captured_at_unix: u_get(cm, "captured_at_unix").unwrap_or(0),
                            notes: s_get(cm, "notes").unwrap_or_default(),
                            transferred_at_unix: u_get(cm, "transferred_at_unix"),
                        });
                    }
                }
                let proj = CaptureProject {
                    project_id: project_id.clone(),
                    name: s_get(pm, "name").unwrap_or_else(|| project_id.clone()),
                    garment_style: s_get(pm, "garment_style").unwrap_or_default(),
                    notes: s_get(pm, "notes").unwrap_or_default(),
                    created_at_unix: u_get(pm, "created_at_unix").unwrap_or(0),
                    updated_at_unix: u_get(pm, "updated_at_unix").unwrap_or(0),
                    captures,
                };
                self.projects.insert(project_id, proj);
            }
        }
        Ok(())
    }
}

/// Non-destructive grayscale thumbnail generator (nearest-neighbor box-sampled, leaves original untouched).
pub fn downscale_grayscale_thumbnail(
    gray: &[u8],
    width: usize,
    height: usize,
    max_edge: usize,
) -> (Vec<u8>, usize, usize) {
    if width == 0 || height == 0 || max_edge == 0 || gray.len() < width * height {
        return (Vec::new(), 0, 0);
    }
    let longest = width.max(height);
    if longest <= max_edge {
        return (gray[..width * height].to_vec(), width, height);
    }
    let scale = max_edge as f64 / longest as f64;
    let tw = ((width as f64 * scale).round() as usize).max(1);
    let th = ((height as f64 * scale).round() as usize).max(1);
    let mut out = Vec::with_capacity(tw * th);
    for ty in 0..th {
        let sy = (ty * height) / th;
        let row = sy * width;
        for tx in 0..tw {
            let sx = (tx * width) / tw;
            out.push(gray[row + sx]);
        }
    }
    (out, tw, th)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_store(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("scancad_mstore_{tag}_{nanos}_{}", std::process::id()))
    }

    #[test]
    fn store_persists_detects_duplicates_recovers_backup_and_gates_delete() {
        let root = tmp_store("crud");
        let mut store = OfflineCaptureStore::open(&root).expect("open");
        let proj = store.create_project("Summer Shirt", "Classic Tee", "Cotton").unwrap();
        let bytes = b"P5\n2 2\n255\n\x10\x20\x30\x40";
        let c1 = store
            .add_capture_bytes(
                &proj.project_id,
                "Front",
                PatternPieceKind::FrontBodice,
                "front.pgm",
                bytes,
                2,
                2,
                1,
                180.0,
                true,
                CalibrationBadge::Uncalibrated,
                "",
            )
            .unwrap();
        let _c2 = store
            .add_capture_bytes(
                &proj.project_id,
                "Front Copy",
                PatternPieceKind::FrontBodice,
                "front_copy.pgm",
                bytes,
                2,
                2,
                1,
                180.0,
                true,
                CalibrationBadge::Uncalibrated,
                "",
            )
            .unwrap();

        let dups = store.find_duplicates();
        assert_eq!(dups.len(), 1);
        assert_eq!(dups[0].capture_ids.len(), 2);

        // Unconfirmed delete MUST fail.
        assert!(store.delete_capture(&proj.project_id, &c1.capture_id, false).is_err());

        // Simulate corrupted index; store must recover from backup.
        fs::write(root.join("store_index.json"), b"{corrupt").unwrap();
        let recovered = OfflineCaptureStore::open(&root).expect("recover from backup");
        assert_eq!(recovered.list_projects("shirt", SortOrder::NewestFirst).len(), 1);

        // Thumbnail downscaling preserves caller buffer unchanged.
        let src = vec![128u8; 400 * 200];
        let (thumb, tw, th) = downscale_grayscale_thumbnail(&src, 400, 200, 100);
        assert_eq!((tw, th), (100, 50));
        assert_eq!(thumb.len(), 5_000);
        assert_eq!(src.len(), 80_000);

        let _ = fs::remove_dir_all(&root);
    }
}
