//! Pure-Rust zero-dependency ZIP archive (STORE mode, CRC-32 IEEE) for
//! project backups (`.zip`) and portable `.scancad` project bundles.
//!
//! Uses only `std`; opens in Windows Explorer, Ubuntu Archive Manager, and Python `zipfile`.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;

use crate::schema::validate_relative_asset_path;

const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_ENTRY_BYTES: usize = 128 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 10_000;

/// Standard IEEE 802.3 CRC-32 checksum.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[derive(Debug, Clone)]
pub struct ArchiveEntry {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

/// Writes a valid ZIP (STORE method 0) archive with relative forward-slash paths.
pub fn write_zip_store(target: &Path, entries: &[ArchiveEntry]) -> io::Result<()> {
    let mut out = Vec::new();
    let mut central = Vec::new();

    for entry in entries {
        let normalized = entry.relative_path.replace('\\', "/");
        validate_relative_asset_path(&normalized)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let name_bytes = normalized.as_bytes();
        let data = &entry.bytes;
        let checksum = crc32(data);
        let len = u32::try_from(data.len()).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Entry exceeds 4 GiB ZIP32 limit",
            )
        })?;
        let name_len = u16::try_from(name_bytes.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Entry name too long"))?;
        let local_offset = u32::try_from(out.len()).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Archive exceeds 4 GiB ZIP32 limit",
            )
        })?;

        // Local file header
        out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method: STORE
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&checksum.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes()); // compressed size
        out.extend_from_slice(&len.to_le_bytes()); // uncompressed size
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory header
        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // method: STORE
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0u16.to_le_bytes()); // mod date
        central.extend_from_slice(&checksum.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central.extend_from_slice(&0u16.to_le_bytes()); // disk number
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = u32::try_from(out.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Archive exceeds 4 GiB"))?;
    let cd_size = u32::try_from(central.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Central dir exceeds 4 GiB"))?;
    let entry_count = u16::try_from(entries.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Too many archive entries"))?;

    out.extend_from_slice(&central);

    // End of central directory record
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // disk
    out.extend_from_slice(&0u16.to_le_bytes()); // cd disk
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len

    crate::atomic::write_atomic(target, &out)
}

/// Reads and CRC-verifies a STORE-mode ZIP/scancad archive.
/// Rejects path traversal, absolute paths, and unsupported compression methods explicitly.
pub fn read_zip_store(source: &Path) -> io::Result<Vec<ArchiveEntry>> {
    let meta = fs::metadata(source)?;
    if meta.len() > MAX_ARCHIVE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "ZIP archive exceeds maximum supported size ({} > {MAX_ARCHIVE_BYTES} bytes)",
                meta.len()
            ),
        ));
    }
    let bytes = fs::read(source)?;
    let mut cursor = 0usize;
    let mut entries = Vec::new();
    let mut local_meta: Vec<(String, u16, u32, u32, u32)> = Vec::new();
    let mut seen_names = HashSet::new();

    while cursor + 4 <= bytes.len() {
        let sig = u32::from_le_bytes([
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ]);
        if sig == 0x0201_4B50 || sig == 0x0605_4B50 {
            break;
        }
        if entries.len() >= MAX_ARCHIVE_ENTRIES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("ZIP archive exceeds maximum entry count ({MAX_ARCHIVE_ENTRIES})"),
            ));
        }
        if sig != 0x0403_4B50 || cursor + 30 > bytes.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Corrupt ZIP local header",
            ));
        }
        let flags = u16::from_le_bytes([bytes[cursor + 6], bytes[cursor + 7]]);
        if flags & 0x0009 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Encrypted or streaming data-descriptor ZIP entries are not supported",
            ));
        }
        let method = u16::from_le_bytes([bytes[cursor + 8], bytes[cursor + 9]]);
        if method != 0 {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!("Unsupported ZIP method {method}; pure-Rust reader supports STORE (0)."),
            ));
        }
        let expected_crc = u32::from_le_bytes([
            bytes[cursor + 14],
            bytes[cursor + 15],
            bytes[cursor + 16],
            bytes[cursor + 17],
        ]);
        let comp_size = u32::from_le_bytes([
            bytes[cursor + 18],
            bytes[cursor + 19],
            bytes[cursor + 20],
            bytes[cursor + 21],
        ]);
        let uncomp_size = u32::from_le_bytes([
            bytes[cursor + 22],
            bytes[cursor + 23],
            bytes[cursor + 24],
            bytes[cursor + 25],
        ]);
        if comp_size != uncomp_size {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "ZIP STORE entry compressed and uncompressed sizes do not match",
            ));
        }
        let size = comp_size as usize;
        if size > MAX_ENTRY_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "ZIP entry exceeds maximum supported size ({size} > {MAX_ENTRY_BYTES} bytes)"
                ),
            ));
        }
        let name_len = u16::from_le_bytes([bytes[cursor + 26], bytes[cursor + 27]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[cursor + 28], bytes[cursor + 29]]) as usize;
        let name_start = cursor + 30;
        let name_end = name_start
            .checked_add(name_len)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "ZIP name overflow"))?;
        let data_start = name_end
            .checked_add(extra_len)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "ZIP extra overflow"))?;
        let data_end = data_start
            .checked_add(size)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "ZIP entry overflow"))?;
        if data_end > bytes.len() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Truncated ZIP entry",
            ));
        }
        let name = std::str::from_utf8(&bytes[name_start..name_end])
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Invalid UTF-8 entry name"))?
            .to_string();
        validate_relative_asset_path(&name)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if !seen_names.insert(name.clone()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Duplicate ZIP entry name '{name}' rejected"),
            ));
        }
        let data = bytes[data_start..data_end].to_vec();
        let actual_crc = crc32(&data);
        if actual_crc != expected_crc {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("CRC-32 mismatch for '{name}' (expected {expected_crc:#x}, got {actual_crc:#x})"),
            ));
        }
        local_meta.push((name.clone(), method, expected_crc, comp_size, uncomp_size));
        entries.push(ArchiveEntry {
            relative_path: name,
            bytes: data,
        });
        cursor = data_end;
    }

    // Verify central directory entries & End-of-Central-Directory record when present.
    let mut cd_count = 0usize;
    while cursor + 4 <= bytes.len() {
        let sig = u32::from_le_bytes([
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ]);
        if sig == 0x0201_4B50 {
            if cursor + 46 > bytes.len() {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "Truncated ZIP central directory header",
                ));
            }
            let cd_method = u16::from_le_bytes([bytes[cursor + 10], bytes[cursor + 11]]);
            let cd_crc = u32::from_le_bytes([
                bytes[cursor + 16],
                bytes[cursor + 17],
                bytes[cursor + 18],
                bytes[cursor + 19],
            ]);
            let cd_comp = u32::from_le_bytes([
                bytes[cursor + 20],
                bytes[cursor + 21],
                bytes[cursor + 22],
                bytes[cursor + 23],
            ]);
            let cd_uncomp = u32::from_le_bytes([
                bytes[cursor + 24],
                bytes[cursor + 25],
                bytes[cursor + 26],
                bytes[cursor + 27],
            ]);
            let fn_len = u16::from_le_bytes([bytes[cursor + 28], bytes[cursor + 29]]) as usize;
            let ex_len = u16::from_le_bytes([bytes[cursor + 30], bytes[cursor + 31]]) as usize;
            let cm_len = u16::from_le_bytes([bytes[cursor + 32], bytes[cursor + 33]]) as usize;
            let name_end = cursor
                .checked_add(46)
                .and_then(|v| v.checked_add(fn_len))
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "ZIP CD name overflow"))?;
            let next = name_end
                .checked_add(ex_len)
                .and_then(|v| v.checked_add(cm_len))
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "ZIP central header overflow")
                })?;
            if next > bytes.len() {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "Truncated ZIP central directory entry",
                ));
            }
            let cd_name = std::str::from_utf8(&bytes[cursor + 46..name_end])
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Invalid UTF-8 CD entry name"))?;
            let Some((l_name, l_method, l_crc, l_comp, l_uncomp)) = local_meta.get(cd_count) else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "ZIP central directory has more entries than local headers",
                ));
            };
            if cd_name != l_name
                || cd_method != *l_method
                || cd_crc != *l_crc
                || cd_comp != *l_comp
                || cd_uncomp != *l_uncomp
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("ZIP central/local header mismatch for '{l_name}'"),
                ));
            }
            cd_count += 1;
            cursor = next;
        } else if sig == 0x0605_4B50 {
            if cursor + 22 > bytes.len() {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "Truncated ZIP EOCD record",
                ));
            }
            let total_entries =
                u16::from_le_bytes([bytes[cursor + 10], bytes[cursor + 11]]) as usize;
            let comment_len = u16::from_le_bytes([bytes[cursor + 20], bytes[cursor + 21]]) as usize;
            if total_entries != entries.len() || cd_count != entries.len() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "ZIP entry count mismatch (local={}, cd={cd_count}, eocd={total_entries})",
                        entries.len()
                    ),
                ));
            }
            let end = cursor
                .checked_add(22)
                .and_then(|v| v.checked_add(comment_len))
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "ZIP EOCD length overflow"))?;
            if end != bytes.len() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Unexpected trailing bytes after ZIP EOCD",
                ));
            }
            return Ok(entries);
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unexpected trailing bytes or corrupt ZIP central directory",
            ));
        }
    }

    if !entries.is_empty() || cd_count != 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Missing ZIP End-of-Central-Directory record",
        ));
    }

    Ok(entries)
}

/// Recursively collects files under a project folder and exports a backup `.zip` / `.scancad` archive.
pub fn export_folder_archive(project_root: &Path, archive_path: &Path) -> io::Result<usize> {
    let mut entries = Vec::new();
    collect_files(project_root, project_root, &mut entries)?;
    entries.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    write_zip_store(archive_path, &entries)?;
    Ok(entries.len())
}

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<ArchiveEntry>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(base, &path, out)?;
        } else if path.is_file() {
            let rel = path.strip_prefix(base).map_err(io::Error::other)?;
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if rel_str.ends_with(".scancad_tmp") {
                continue;
            }
            out.push(ArchiveEntry {
                relative_path: rel_str,
                bytes: fs::read(&path)?,
            });
        }
    }
    Ok(())
}

/// Extracts a `.zip` / `.scancad` archive safely into `destination_dir`.
pub fn import_folder_archive(archive_path: &Path, destination_dir: &Path) -> io::Result<usize> {
    let entries = read_zip_store(archive_path)?;
    fs::create_dir_all(destination_dir)?;
    for entry in &entries {
        let mut out_path = destination_dir.to_path_buf();
        for seg in entry.relative_path.replace('\\', "/").split('/') {
            if !seg.is_empty() && seg != "." {
                out_path.push(seg);
            }
        }
        crate::atomic::write_atomic(&out_path, &entry.bytes)?;
    }
    Ok(entries.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn zip_store_round_trip_and_crc_verification() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let archive = std::env::temp_dir().join(format!("scancad_zip_{nanos}.scancad"));
        let entries = vec![
            ArchiveEntry {
                relative_path: "project.json".into(),
                bytes: b"{\"title\":\"Test\"}".to_vec(),
            },
            ArchiveEntry {
                relative_path: "reports/qc.txt".into(),
                bytes: b"PASS".to_vec(),
            },
        ];
        write_zip_store(&archive, &entries).expect("write zip");
        let back = read_zip_store(&archive).expect("read zip");
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].relative_path, "project.json");
        assert_eq!(back[0].bytes, b"{\"title\":\"Test\"}");
        let _ = fs::remove_file(&archive);
    }

    #[test]
    fn rejects_duplicate_names_and_corrupt_eocd_or_trailing_bytes() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let dup_path = std::env::temp_dir().join(format!("scancad_zip_dup_{nanos}.scancad"));
        let dup_entries = vec![
            ArchiveEntry {
                relative_path: "project.json".into(),
                bytes: b"{}".to_vec(),
            },
            ArchiveEntry {
                relative_path: "project.json".into(),
                bytes: b"{}".to_vec(),
            },
        ];
        write_zip_store(&dup_path, &dup_entries).expect("write dup zip");
        let err = read_zip_store(&dup_path).expect_err("duplicate must fail");
        assert!(err.to_string().contains("Duplicate ZIP entry name"));
        let _ = fs::remove_file(&dup_path);

        let trail_path = std::env::temp_dir().join(format!("scancad_zip_trail_{nanos}.scancad"));
        write_zip_store(
            &trail_path,
            &[ArchiveEntry {
                relative_path: "project.json".into(),
                bytes: b"{}".to_vec(),
            }],
        )
        .expect("write ok zip");
        let mut raw = fs::read(&trail_path).expect("read raw");
        raw.extend_from_slice(b"GARBAGE");
        fs::write(&trail_path, &raw).expect("write trailing");
        let err2 = read_zip_store(&trail_path).expect_err("trailing garbage must fail");
        assert!(err2.to_string().contains("trailing bytes"));
        let _ = fs::remove_file(&trail_path);
    }

    #[test]
    fn crc32_matches_standard_vector() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
}
