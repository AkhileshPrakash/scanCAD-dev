//! Offline `.scancadcap.zip` package creation, manifest verification, and atomic extraction.
//!
//! Uses `scancad_project_store::{write_zip_store, read_zip_store}` (CRC-32, traversal & duplicate
//! rejection, size limits) and verifies SHA-256 of EVERY listed file before writing anything to disk.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use scancad_capture::sha256_hex;
use scancad_project_store::{
    parse_json, read_zip_store, validate_relative_asset_path, write_atomic, write_zip_store,
    ArchiveEntry, JsonVal,
};

use crate::protocol::{
    json_esc, obj_str, obj_u64, unique_non_colliding_path, MAX_PACKAGE_TRANSFER_BYTES,
    PROTOCOL_VERSION,
};

pub const PACKAGE_EXTENSION: &str = "scancadcap.zip";
pub const PACKAGE_MANIFEST_NAME: &str = "manifest.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturePackageFile {
    pub relative_path: String,
    pub piece_name: String,
    pub piece_kind: String,
    pub calibration_status: String,
    pub sha256: String,
    pub byte_len: u64,
    pub exif_orientation: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturePackageManifest {
    pub protocol_version: String,
    pub project_id: String,
    pub project_name: String,
    pub source_device: String,
    pub created_at_unix: u64,
    pub notes: String,
    pub files: Vec<CapturePackageFile>,
}

impl CapturePackageManifest {
    pub fn to_json(&self) -> String {
        let mut files_json = String::new();
        for (i, f) in self.files.iter().enumerate() {
            if i > 0 {
                files_json.push(',');
            }
            files_json.push_str(&format!(
                "{{\"relative_path\":\"{}\",\"piece_name\":\"{}\",\"piece_kind\":\"{}\",\"calibration_status\":\"{}\",\"sha256\":\"{}\",\"byte_len\":{},\"exif_orientation\":{}}}",
                json_esc(&f.relative_path),
                json_esc(&f.piece_name),
                json_esc(&f.piece_kind),
                json_esc(&f.calibration_status),
                json_esc(&f.sha256),
                f.byte_len,
                f.exif_orientation,
            ));
        }
        format!(
            "{{\"protocol_version\":\"{}\",\"project_id\":\"{}\",\"project_name\":\"{}\",\"source_device\":\"{}\",\"created_at_unix\":{},\"notes\":\"{}\",\"files\":[{files_json}]}}",
            json_esc(&self.protocol_version),
            json_esc(&self.project_id),
            json_esc(&self.project_name),
            json_esc(&self.source_device),
            self.created_at_unix,
            json_esc(&self.notes),
        )
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let val = parse_json(raw)?;
        let JsonVal::Object(map) = val else {
            return Err("Package manifest must be a JSON object".to_string());
        };
        let protocol_version = obj_str(&map, "protocol_version")
            .unwrap_or_else(|| PROTOCOL_VERSION.to_string());
        if protocol_version != PROTOCOL_VERSION {
            return Err(format!("Unsupported package protocol version '{protocol_version}'"));
        }
        let Some(JsonVal::Array(arr)) = map.get("files") else {
            return Err("Package manifest missing 'files' array".to_string());
        };
        let mut files = Vec::with_capacity(arr.len());
        let mut seen_paths = std::collections::BTreeSet::new();
        for item in arr {
            let JsonVal::Object(fm) = item else {
                return Err("Manifest file entry must be a JSON object".to_string());
            };
            let rel = obj_str(fm, "relative_path")
                .ok_or_else(|| "Manifest file entry missing relative_path".to_string())?;
            validate_relative_asset_path(&rel)?;
            if rel == PACKAGE_MANIFEST_NAME {
                return Err("Manifest 'files' must not list manifest.json".to_string());
            }
            if !seen_paths.insert(rel.clone()) {
                return Err(format!("Manifest lists duplicate relative_path '{rel}'"));
            }
            let sha = obj_str(fm, "sha256")
                .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
                .ok_or_else(|| format!("Invalid sha256 in manifest for '{rel}'"))?
                .to_lowercase();
            files.push(CapturePackageFile {
                relative_path: rel,
                piece_name: obj_str(fm, "piece_name").unwrap_or_else(|| "Untitled".to_string()),
                piece_kind: obj_str(fm, "piece_kind").unwrap_or_else(|| "Other".to_string()),
                calibration_status: obj_str(fm, "calibration_status")
                    .unwrap_or_else(|| "UNCALIBRATED".to_string()),
                sha256: sha,
                byte_len: obj_u64(fm, "byte_len").unwrap_or(0),
                exif_orientation: obj_u64(fm, "exif_orientation").unwrap_or(1).clamp(1, 8) as u8,
            });
        }
        Ok(Self {
            protocol_version,
            project_id: obj_str(&map, "project_id").unwrap_or_else(|| "project".to_string()),
            project_name: obj_str(&map, "project_name").unwrap_or_else(|| "Untitled Capture".to_string()),
            source_device: obj_str(&map, "source_device").unwrap_or_default(),
            created_at_unix: obj_u64(&map, "created_at_unix").unwrap_or(0),
            notes: obj_str(&map, "notes").unwrap_or_default(),
            files,
        })
    }
}

#[derive(Debug, Clone)]
pub struct PackageValidationReport {
    pub manifest: CapturePackageManifest,
    pub verified_files: usize,
    pub total_bytes: u64,
}

/// Builds a verified `.scancadcap.zip` package containing `manifest.json` and all asset entries.
pub fn build_capture_package(
    output_path: &Path,
    project_id: &str,
    project_name: &str,
    source_device: &str,
    created_at_unix: u64,
    notes: &str,
    assets: &[(CapturePackageFile, Vec<u8>)],
) -> Result<CapturePackageManifest, String> {
    let mut manifest_files = Vec::with_capacity(assets.len());
    let mut archive_entries = Vec::with_capacity(assets.len() + 1);
    let mut seen_paths = std::collections::BTreeSet::new();
    let mut total_bytes: usize = 0;

    for (meta, bytes) in assets {
        validate_relative_asset_path(&meta.relative_path)?;
        if meta.relative_path == PACKAGE_MANIFEST_NAME {
            return Err("Asset path cannot collide with manifest.json".to_string());
        }
        if !seen_paths.insert(meta.relative_path.as_str()) {
            return Err(format!("Duplicate asset path '{}' in capture package", meta.relative_path));
        }
        total_bytes = total_bytes
            .checked_add(bytes.len())
            .ok_or_else(|| "Package size overflow".to_string())?;
        if total_bytes > MAX_PACKAGE_TRANSFER_BYTES {
            return Err("Package exceeds maximum allowed transfer size (256 MiB)".to_string());
        }
        let sha = sha256_hex(bytes);
        manifest_files.push(CapturePackageFile {
            relative_path: meta.relative_path.clone(),
            piece_name: meta.piece_name.clone(),
            piece_kind: meta.piece_kind.clone(),
            calibration_status: meta.calibration_status.clone(),
            sha256: sha,
            byte_len: bytes.len() as u64,
            exif_orientation: meta.exif_orientation,
        });
        archive_entries.push(ArchiveEntry {
            relative_path: meta.relative_path.clone(),
            bytes: bytes.clone(),
        });
    }

    let manifest = CapturePackageManifest {
        protocol_version: PROTOCOL_VERSION.to_string(),
        project_id: project_id.to_string(),
        project_name: project_name.to_string(),
        source_device: source_device.to_string(),
        created_at_unix,
        notes: notes.to_string(),
        files: manifest_files,
    };

    let mut all_entries = Vec::with_capacity(archive_entries.len() + 1);
    all_entries.push(ArchiveEntry {
        relative_path: PACKAGE_MANIFEST_NAME.to_string(),
        bytes: manifest.to_json().into_bytes(),
    });
    all_entries.extend(archive_entries);

    write_zip_store(output_path, &all_entries)
        .map_err(|e| format!("Failed writing package '{}': {e}", output_path.display()))?;
    Ok(manifest)
}

type VerifiedPackage = (CapturePackageManifest, BTreeMap<String, Vec<u8>>, u64);

fn load_and_verify_entries(package_path: &Path) -> Result<VerifiedPackage, String> {
    let entries = read_zip_store(package_path)
        .map_err(|e| format!("Invalid capture package '{}': {e}", package_path.display()))?;
    let mut map: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut total_bytes: u64 = 0;
    for entry in entries {
        validate_relative_asset_path(&entry.relative_path)?;
        total_bytes = total_bytes
            .checked_add(entry.bytes.len() as u64)
            .ok_or_else(|| "Package byte count overflow".to_string())?;
        if total_bytes > MAX_PACKAGE_TRANSFER_BYTES as u64 {
            return Err("Package exceeds maximum allowed size (256 MiB)".to_string());
        }
        map.insert(entry.relative_path, entry.bytes);
    }

    let manifest_bytes = map
        .get(PACKAGE_MANIFEST_NAME)
        .ok_or_else(|| "Capture package missing manifest.json".to_string())?;
    let manifest_str = std::str::from_utf8(manifest_bytes)
        .map_err(|_| "Package manifest.json is not valid UTF-8".to_string())?;
    let manifest = CapturePackageManifest::from_json(manifest_str)?;

    let expected_count = manifest.files.len() + 1;
    if map.len() != expected_count {
        return Err(format!(
            "Archive contains unexpected unlisted entries (archive={}, manifest+1={expected_count})",
            map.len()
        ));
    }

    for f in &manifest.files {
        let data = map
            .get(&f.relative_path)
            .ok_or_else(|| format!("Manifest lists missing file '{}'", f.relative_path))?;
        if data.len() as u64 != f.byte_len {
            return Err(format!(
                "Size mismatch for '{}': manifest says {} B, archive has {} B",
                f.relative_path,
                f.byte_len,
                data.len()
            ));
        }
        let actual_sha = sha256_hex(data);
        if !crate::crypto::constant_time_eq(actual_sha.as_bytes(), f.sha256.as_bytes()) {
            return Err(format!(
                "SHA-256 integrity mismatch for '{}': expected {}, got {actual_sha}",
                f.relative_path, f.sha256
            ));
        }
    }

    Ok((manifest, map, total_bytes))
}

/// Validates a `.scancadcap.zip` package completely without extracting anything to disk.
pub fn validate_capture_package(package_path: &Path) -> Result<PackageValidationReport, String> {
    let (manifest, _map, total_bytes) = load_and_verify_entries(package_path)?;
    Ok(PackageValidationReport {
        verified_files: manifest.files.len(),
        manifest,
        total_bytes,
    })
}

/// Verifies every entry in a `.scancadcap.zip` package before atomically extracting them
/// into `destination_dir` (never overwriting existing files silently).
pub fn extract_capture_package_verified(
    package_path: &Path,
    destination_dir: &Path,
) -> Result<(CapturePackageManifest, Vec<PathBuf>), String> {
    let (manifest, map, _total_bytes) = load_and_verify_entries(package_path)?;
    fs::create_dir_all(destination_dir)
        .map_err(|e| format!("Cannot create destination '{}': {e}", destination_dir.display()))?;

    let mut extracted = Vec::with_capacity(manifest.files.len());
    for f in &manifest.files {
        let data = &map[&f.relative_path];
        let mut target = destination_dir.to_path_buf();
        let segments: Vec<&str> = f.relative_path.split('/').filter(|s| !s.is_empty() && *s != ".").collect();
        let Some((last, parents)) = segments.split_last() else {
            return Err(format!("Empty path in manifest: '{}'", f.relative_path));
        };
        for seg in parents {
            target.push(seg);
        }
        fs::create_dir_all(&target)
            .map_err(|e| format!("Cannot create subdirectory '{}': {e}", target.display()))?;
        let final_path = unique_non_colliding_path(&target, last);
        write_atomic(&final_path, data)
            .map_err(|e| format!("Atomic extract failed for '{}': {e}", final_path.display()))?;
        extracted.push(final_path);
    }

    let manifest_out = unique_non_colliding_path(destination_dir, PACKAGE_MANIFEST_NAME);
    write_atomic(&manifest_out, manifest.to_json().as_bytes())
        .map_err(|e| format!("Failed writing extracted manifest: {e}"))?;

    Ok((manifest, extracted))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let d = std::env::temp_dir().join(format!("scancad_pkg_{tag}_{nanos}_{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn package_round_trip_verifies_sha256_and_avoids_overwrites() {
        let dir = tmp_dir("ok");
        let pkg = dir.join("sample.scancadcap.zip");
        let meta = CapturePackageFile {
            relative_path: "images/front.pgm".to_string(),
            piece_name: "T-Shirt Front".to_string(),
            piece_kind: "FrontBodice".to_string(),
            calibration_status: "UNCALIBRATED".to_string(),
            sha256: String::new(),
            byte_len: 0,
            exif_orientation: 1,
        };
        let payload = b"P5\n2 2\n255\n\x10\x20\x30\x40".to_vec();
        let built = build_capture_package(
            &pkg,
            "proj-1",
            "Test Garment",
            "Galaxy M20",
            1_700_000_000,
            "offline usb export",
            &[(meta, payload.clone())],
        )
        .expect("build pkg");
        assert_eq!(built.files.len(), 1);

        let report = validate_capture_package(&pkg).expect("validate pkg");
        assert_eq!(report.verified_files, 1);

        let out_dir = dir.join("out");
        let (_m1, p1) = extract_capture_package_verified(&pkg, &out_dir).expect("extract 1");
        assert_eq!(fs::read(&p1[0]).unwrap(), payload);

        // Second extraction keeps the first intact by suffixing _2.
        let (_m2, p2) = extract_capture_package_verified(&pkg, &out_dir).expect("extract 2");
        assert_ne!(p1[0], p2[0]);
        assert!(p2[0].to_string_lossy().contains("front_2.pgm"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn package_rejects_tampered_payload_and_traversal() {
        let dir = tmp_dir("bad");
        let pkg = dir.join("tampered.scancadcap.zip");
        let bad_manifest = CapturePackageManifest {
            protocol_version: PROTOCOL_VERSION.to_string(),
            project_id: "p".to_string(),
            project_name: "Tampered".to_string(),
            source_device: "phone".to_string(),
            created_at_unix: 1,
            notes: String::new(),
            files: vec![CapturePackageFile {
                relative_path: "images/front.pgm".to_string(),
                piece_name: "Front".to_string(),
                piece_kind: "FrontBodice".to_string(),
                calibration_status: "UNCALIBRATED".to_string(),
                sha256: "0".repeat(64),
                byte_len: 4,
                exif_orientation: 1,
            }],
        };
        write_zip_store(
            &pkg,
            &[
                ArchiveEntry {
                    relative_path: PACKAGE_MANIFEST_NAME.to_string(),
                    bytes: bad_manifest.to_json().into_bytes(),
                },
                ArchiveEntry {
                    relative_path: "images/front.pgm".to_string(),
                    bytes: b"ABCD".to_vec(),
                },
            ],
        )
        .unwrap();
        let err = validate_capture_package(&pkg).expect_err("tampered sha must fail");
        assert!(err.contains("SHA-256"));

        let trav = dir.join("trav.scancadcap.zip");
        let res = build_capture_package(
            &trav,
            "p",
            "Trav",
            "phone",
            1,
            "",
            &[(
                CapturePackageFile {
                    relative_path: "../escape.jpg".to_string(),
                    piece_name: "X".to_string(),
                    piece_kind: "Other".to_string(),
                    calibration_status: "UNCALIBRATED".to_string(),
                    sha256: String::new(),
                    byte_len: 0,
                    exif_orientation: 1,
                },
                b"x".to_vec(),
            )],
        );
        assert!(res.is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
