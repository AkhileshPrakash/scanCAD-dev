//! Pure-Rust Android USB MTP & user-selected folder photo acquisition.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::decode::MAX_DECODE_MEMORY_BYTES;
use crate::exif::{parse_jpeg_exif_orientation, scan_image_import_folder};
use crate::file::{inspect_image_header, ImageFormat};
use crate::sha256::sha256_hex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MtpDeviceInfo {
    pub id: String,
    pub friendly_name: String,
    pub manufacturer: String,
    pub description: String,
    pub is_samsung_galaxy: bool,
    pub backend: String,
}

#[derive(Debug, Clone)]
pub struct MtpImportOptions {
    pub max_file_bytes: u64,
    pub skip_sha256_duplicates: bool,
    pub allow_name_suffix_on_collision: bool,
}

impl Default for MtpImportOptions {
    fn default() -> Self {
        Self {
            max_file_bytes: (MAX_DECODE_MEMORY_BYTES as u64).min(64 * 1024 * 1024),
            skip_sha256_duplicates: true,
            allow_name_suffix_on_collision: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedMediaRecord {
    pub source_path: PathBuf,
    pub dest_path: PathBuf,
    pub sha256_hex: String,
    pub byte_count: u64,
    pub width_px: u32,
    pub height_px: u32,
    pub exif_orientation: u8,
    pub mime_type: String,
}

#[derive(Debug, Clone, Default)]
pub struct MtpImportReport {
    pub imported: Vec<ImportedMediaRecord>,
    pub skipped_duplicates: Vec<PathBuf>,
    pub rejected: Vec<(PathBuf, String)>,
    pub cancelled: bool,
}

pub fn samsung_m20_mtp_guide() -> &'static [&'static str] {
    &[
        "1. On Samsung Galaxy M20, open the standard Camera app (use 13 MP rear main lens, 1x zoom — do NOT use 5 MP ultrawide).",
        "2. Disable Beauty/Scene Optimizer filters, grid-align parallel to the pattern table, and shoot at full 4:3 resolution (4128x3096).",
        "3. Connect the M20 to Windows 10/11 via a USB data cable (charge-only cables will not expose MTP).",
        "4. Unlock the phone screen, tap the USB notification, and select 'Transferring files / Android Auto' (MTP). No ADB or developer mode needed.",
        "5. In scanCAD, run device detection or pick 'This PC\\Galaxy M20\\Phone\\DCIM\\Camera' (or copy to a local folder first for fastest repeated access).",
        "6. scanCAD copies originals immutably with SHA-256 verification and never deletes or edits photos on your phone.",
    ]
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_control()
                || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.');
    if trimmed.is_empty() {
        "imported_photo.jpg".to_string()
    } else {
        trimmed.to_string()
    }
}

fn unique_dest_path(
    dest_dir: &Path,
    filename: &str,
    allow_suffix: bool,
) -> Result<PathBuf, String> {
    let candidate = dest_dir.join(filename);
    if !candidate.exists() {
        return Ok(candidate);
    }
    if !allow_suffix {
        return Err(format!(
            "Destination file '{}' already exists.",
            candidate.display()
        ));
    }
    let p = Path::new(filename);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("photo");
    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("jpg");
    for idx in 2..=9999u32 {
        let alt = dest_dir.join(format!("{stem}_{idx}.{ext}"));
        if !alt.exists() {
            return Ok(alt);
        }
    }
    Err("Too many filename collisions in destination directory.".to_string())
}

fn existing_sha256_set(dest_dir: &Path) -> HashSet<String> {
    let mut set = HashSet::new();
    let Ok(rd) = fs::read_dir(dest_dir) else {
        return set;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        if let Ok(bytes) = fs::read(&p) {
            set.insert(sha256_hex(&bytes));
        }
    }
    set
}

fn read_bounded_bytes(path: &Path, max_bytes: u64, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    let meta = fs::metadata(path).map_err(|e| format!("stat failed: {e}"))?;
    if !meta.is_file() {
        return Err("not a regular file".to_string());
    }
    if meta.len() == 0 {
        return Err("empty file (0 bytes)".to_string());
    }
    if meta.len() > max_bytes {
        return Err(format!(
            "file size {} bytes exceeds limit {} bytes",
            meta.len(),
            max_bytes
        ));
    }
    let mut f = File::open(path).map_err(|e| format!("open failed: {e}"))?;
    let mut buf = Vec::with_capacity(meta.len() as usize);
    let mut chunk = [0u8; 64 * 1024];
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled".to_string());
        }
        let n = f
            .read(&mut chunk)
            .map_err(|e| format!("read failed: {e}"))?;
        if n == 0 {
            break;
        }
        if (buf.len() as u64) + (n as u64) > max_bytes {
            return Err(format!("stream exceeded max_file_bytes ({max_bytes})"));
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    Ok(buf)
}

fn write_atomic_checked(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = dest.parent().ok_or("destination has no parent directory")?;
    fs::create_dir_all(parent).map_err(|e| format!("create_dir_all failed: {e}"))?;
    let tmp_name = format!(
        ".{}.part",
        dest.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("import")
    );
    let tmp_path = parent.join(tmp_name);
    {
        let mut f = File::create(&tmp_path).map_err(|e| format!("temp create failed: {e}"))?;
        if let Err(e) = f.write_all(bytes).and_then(|()| f.sync_all()) {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("temp write failed: {e}"));
        }
    }
    if let Err(e) = fs::rename(&tmp_path, dest) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("atomic rename failed: {e}"));
    }
    Ok(())
}

pub fn import_folder_immutably(
    src_dir: &Path,
    dest_dir: &Path,
    opts: &MtpImportOptions,
    cancel: &AtomicBool,
) -> Result<MtpImportReport, String> {
    if !src_dir.is_dir() {
        return Err(format!(
            "Source import folder '{}' is unavailable or not a directory.",
            src_dir.display()
        ));
    }
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("Failed to prepare '{}': {e}", dest_dir.display()))?;

    let mut seen_hashes = if opts.skip_sha256_duplicates {
        existing_sha256_set(dest_dir)
    } else {
        HashSet::new()
    };

    let mut report = MtpImportReport::default();
    let files = scan_image_import_folder(src_dir);
    for src_path in files {
        if cancel.load(Ordering::SeqCst) {
            report.cancelled = true;
            break;
        }
        let bytes = match read_bounded_bytes(&src_path, opts.max_file_bytes, cancel) {
            Ok(b) => b,
            Err(e) if e == "cancelled" => {
                report.cancelled = true;
                break;
            }
            Err(e) => {
                report.rejected.push((src_path, e));
                continue;
            }
        };
        let hdr = match inspect_image_header(&bytes) {
            Ok(h) => h,
            Err(e) => {
                report.rejected.push((src_path, e));
                continue;
            }
        };
        let digest = sha256_hex(&bytes);
        if opts.skip_sha256_duplicates && !seen_hashes.insert(digest.clone()) {
            report.skipped_duplicates.push(src_path);
            continue;
        }
        let raw_name = src_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("photo.jpg");
        let safe_name = sanitize_filename(raw_name);
        let dest_path =
            match unique_dest_path(dest_dir, &safe_name, opts.allow_name_suffix_on_collision) {
                Ok(p) => p,
                Err(e) => {
                    report.rejected.push((src_path, e));
                    continue;
                }
            };
        if let Err(e) = write_atomic_checked(&dest_path, &bytes) {
            report.rejected.push((src_path, e));
            continue;
        }
        let exif_orientation = match hdr.format {
            ImageFormat::Jpeg => parse_jpeg_exif_orientation(&bytes),
            ImageFormat::Png => crate::decode::parse_png_exif_orientation(&bytes),
        };
        let mime_type = match hdr.format {
            ImageFormat::Jpeg => "image/jpeg",
            ImageFormat::Png => "image/png",
        }
        .to_string();
        report.imported.push(ImportedMediaRecord {
            source_path: src_path,
            dest_path,
            sha256_hex: digest,
            byte_count: bytes.len() as u64,
            width_px: hdr.width_px,
            height_px: hdr.height_px,
            exif_orientation,
            mime_type,
        });
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::tests::encode_rgb_png;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let d = std::env::temp_dir().join(format!("scancad_mtp_{tag}_{nanos}"));
        fs::create_dir_all(&d).expect("mkdir");
        d
    }

    #[test]
    fn imports_immutably_deduplicates_rejects_corrupt_and_handles_collisions() {
        let src = tmp_dir("src");
        let dst = tmp_dir("dst");
        let png_a = encode_rgb_png(8, 8, &[200u8; 8 * 8 * 3]);
        let png_b = encode_rgb_png(10, 6, &[120u8; 10 * 6 * 3]);
        fs::write(src.join("M20_001.png"), &png_a).unwrap();
        fs::write(src.join("M20_001_copy.png"), &png_a).unwrap();
        fs::write(src.join("bad_corrupt.png"), b"not a valid png").unwrap();
        fs::write(src.join("M20_002.png"), &png_b).unwrap();

        let cancel = AtomicBool::new(false);
        let rep = import_folder_immutably(&src, &dst, &MtpImportOptions::default(), &cancel)
            .expect("import ok");
        assert_eq!(rep.imported.len(), 2);
        assert_eq!(rep.skipped_duplicates.len(), 1);
        assert_eq!(rep.rejected.len(), 1);
        assert!(!rep.cancelled);
        assert!(src.join("M20_001.png").exists());

        let opts_noskip = MtpImportOptions {
            skip_sha256_duplicates: false,
            allow_name_suffix_on_collision: true,
            ..MtpImportOptions::default()
        };
        let rep2 = import_folder_immutably(&src, &dst, &opts_noskip, &cancel).expect("import 2");
        assert_eq!(rep2.imported.len(), 3);
        assert!(dst.join("M20_001_2.png").exists());

        let cancel_on = AtomicBool::new(true);
        let rep3 = import_folder_immutably(&src, &dst, &opts_noskip, &cancel_on).expect("cancel");
        assert!(rep3.cancelled);
        assert!(rep3.imported.is_empty());

        let missing = src.join("unplugged_mtp");
        assert!(
            import_folder_immutably(&missing, &dst, &MtpImportOptions::default(), &cancel).is_err()
        );

        let _ = fs::remove_dir_all(&src);
        let _ = fs::remove_dir_all(&dst);
    }

    #[test]
    fn enforces_max_file_bytes_and_exposes_samsung_m20_guide() {
        let src = tmp_dir("big_src");
        let dst = tmp_dir("big_dst");
        let png = encode_rgb_png(16, 16, &[90u8; 16 * 16 * 3]);
        fs::write(src.join("large.png"), &png).unwrap();
        let opts = MtpImportOptions {
            max_file_bytes: 32,
            ..MtpImportOptions::default()
        };
        let cancel = AtomicBool::new(false);
        let rep = import_folder_immutably(&src, &dst, &opts, &cancel).expect("import ok");
        assert!(rep.imported.is_empty());
        assert_eq!(rep.rejected.len(), 1);
        assert!(samsung_m20_mtp_guide()
            .iter()
            .any(|l| l.contains("Samsung Galaxy M20")));
        let _ = fs::remove_dir_all(&src);
        let _ = fs::remove_dir_all(&dst);
    }
}
