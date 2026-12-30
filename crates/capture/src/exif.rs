//! EXIF Orientation (tag 0x0112, values 1–8) parser for JPEG APP1 headers,
//! pixel-buffer orientation normalizer, and deterministic folder batch image scanner.

use std::fs;
use std::path::{Path, PathBuf};

/// Extracts EXIF orientation (1–8) from raw JPEG bytes. Defaults to `1` if absent.
pub fn parse_jpeg_exif_orientation(bytes: &[u8]) -> u8 {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return 1;
    }
    let mut i = 2usize;
    while i + 1 < bytes.len() {
        while i < bytes.len() && bytes[i] == 0xFF {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let marker = bytes[i];
        i += 1;
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        if marker == 0x00 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if i + 2 > bytes.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
        if seg_len < 2 || i + seg_len > bytes.len() {
            break;
        }
        if marker == 0xE1 && seg_len >= 16 && &bytes[i + 2..i + 8] == b"Exif\0\0" {
            let tiff = &bytes[i + 8..i + seg_len];
            if let Some(orient) = parse_tiff_orientation(tiff) {
                return orient;
            }
        }
        i += seg_len;
    }
    1
}

pub(crate) fn parse_tiff_orientation(tiff: &[u8]) -> Option<u8> {
    if tiff.len() < 8 {
        return None;
    }
    let little = match &tiff[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let read_u16 = |off: usize| -> Option<u16> {
        let s = tiff.get(off..off + 2)?;
        Some(if little {
            u16::from_le_bytes([s[0], s[1]])
        } else {
            u16::from_be_bytes([s[0], s[1]])
        })
    };
    let read_u32 = |off: usize| -> Option<u32> {
        let s = tiff.get(off..off + 4)?;
        Some(if little {
            u32::from_le_bytes([s[0], s[1], s[2], s[3]])
        } else {
            u32::from_be_bytes([s[0], s[1], s[2], s[3]])
        })
    };
    if read_u16(2)? != 42 {
        return None;
    }
    let ifd0 = read_u32(4)? as usize;
    let count = read_u16(ifd0)? as usize;
    for idx in 0..count {
        let entry = ifd0 + 2 + idx * 12;
        if entry + 12 > tiff.len() {
            break;
        }
        let tag = read_u16(entry)?;
        if tag == 0x0112 {
            let val = read_u16(entry + 8)?;
            if (1..=8).contains(&val) {
                return Some(val as u8);
            }
        }
    }
    None
}

/// Returns oriented `(width, height)` after applying EXIF orientation (1–8).
pub fn oriented_dimensions(width: u32, height: u32, orientation: u8) -> (u32, u32) {
    match orientation {
        5..=8 => (height, width),
        _ => (width, height),
    }
}

/// Transforms an arbitrary `bpp`-bytes-per-pixel image according to EXIF orientation (1–8).
pub fn normalize_exif_buffer(
    src: &[u8],
    width: usize,
    height: usize,
    bpp: usize,
    orientation: u8,
) -> (Vec<u8>, usize, usize) {
    let expected = width
        .checked_mul(height)
        .and_then(|n| n.checked_mul(bpp))
        .unwrap_or(usize::MAX);
    if orientation <= 1 || orientation > 8 || bpp == 0 || src.len() < expected {
        return (src.to_vec(), width, height);
    }
    let (out_w, out_h) = if matches!(orientation, 5..=8) {
        (height, width)
    } else {
        (width, height)
    };
    let mut dst = vec![0u8; expected];
    for y in 0..height {
        for x in 0..width {
            let (nx, ny) = match orientation {
                2 => (width - 1 - x, y),
                3 => (width - 1 - x, height - 1 - y),
                4 => (x, height - 1 - y),
                5 => (y, x),
                6 => (height - 1 - y, x),
                7 => (height - 1 - y, width - 1 - x),
                8 => (y, width - 1 - x),
                _ => (x, y),
            };
            let s = (y * width + x) * bpp;
            let d = (ny * out_w + nx) * bpp;
            dst[d..d + bpp].copy_from_slice(&src[s..s + bpp]);
        }
    }
    (dst, out_w, out_h)
}

/// Scans a local/Android MTP/DSLR folder for supported `.jpg`, `.jpeg`, `.png` files sorted deterministically.
pub fn scan_image_import_folder(folder: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(folder) else {
        return out;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let is_img = p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png"));
        if is_img {
            out.push(p);
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_exif_90_cw_orientation_6() {
        // 2x3 image (width=2, height=3), single channel
        let src = vec![1, 2, 3, 4, 5, 6];
        let (dst, ow, oh) = normalize_exif_buffer(&src, 2, 3, 1, 6);
        assert_eq!((ow, oh), (3, 2));
        // Old (0,0)=1 -> (2,0); old (1,0)=2 -> (2,1); old (0,2)=5 -> (0,0)
        assert_eq!(dst, vec![5, 3, 1, 6, 4, 2]);
        assert_eq!(oriented_dimensions(4000, 3000, 6), (3000, 4000));
    }

    #[test]
    fn parses_exif_orientation_tag_from_jpeg_app1() {
        // Minimal JPEG SOI + APP1 Exif header (little-endian TIFF, tag 0x0112 = 6)
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE1];
        let mut payload = Vec::new();
        payload.extend_from_slice(b"Exif\0\0");
        payload.extend_from_slice(b"II");
        payload.extend_from_slice(&42u16.to_le_bytes());
        payload.extend_from_slice(&8u32.to_le_bytes());
        payload.extend_from_slice(&1u16.to_le_bytes()); // 1 IFD entry
        payload.extend_from_slice(&0x0112u16.to_le_bytes()); // Orientation
        payload.extend_from_slice(&3u16.to_le_bytes()); // SHORT
        payload.extend_from_slice(&1u32.to_le_bytes()); // count
        payload.extend_from_slice(&6u16.to_le_bytes()); // value = 6
        payload.extend_from_slice(&0u16.to_le_bytes()); // padding
        payload.extend_from_slice(&0u32.to_le_bytes()); // next IFD
        let seg_len = (payload.len() + 2) as u16;
        jpg.extend_from_slice(&seg_len.to_be_bytes());
        jpg.extend_from_slice(&payload);
        assert_eq!(parse_jpeg_exif_orientation(&jpg), 6);
    }

    #[test]
    fn normalizes_all_exif_orientations_and_big_endian_tiff() {
        // 2x3 image: [[1,2],[3,4],[5,6]]
        let src = vec![1, 2, 3, 4, 5, 6];
        let (d2, w2, h2) = normalize_exif_buffer(&src, 2, 3, 1, 2);
        assert_eq!((w2, h2, d2), (2, 3, vec![2, 1, 4, 3, 6, 5]));
        let (d3, w3, h3) = normalize_exif_buffer(&src, 2, 3, 1, 3);
        assert_eq!((w3, h3, d3), (2, 3, vec![6, 5, 4, 3, 2, 1]));
        let (d4, w4, h4) = normalize_exif_buffer(&src, 2, 3, 1, 4);
        assert_eq!((w4, h4, d4), (2, 3, vec![5, 6, 3, 4, 1, 2]));
        let (d5, w5, h5) = normalize_exif_buffer(&src, 2, 3, 1, 5);
        assert_eq!((w5, h5, d5), (3, 2, vec![1, 3, 5, 2, 4, 6]));
        let (d7, w7, h7) = normalize_exif_buffer(&src, 2, 3, 1, 7);
        assert_eq!((w7, h7, d7), (3, 2, vec![6, 4, 2, 5, 3, 1]));
        let (d8, w8, h8) = normalize_exif_buffer(&src, 2, 3, 1, 8);
        assert_eq!((w8, h8, d8), (3, 2, vec![2, 4, 6, 1, 3, 5]));

        // Big-endian MM TIFF header, orientation 8
        let mut tiff = Vec::new();
        tiff.extend_from_slice(b"MM");
        tiff.extend_from_slice(&42u16.to_be_bytes());
        tiff.extend_from_slice(&8u32.to_be_bytes());
        tiff.extend_from_slice(&1u16.to_be_bytes());
        tiff.extend_from_slice(&0x0112u16.to_be_bytes());
        tiff.extend_from_slice(&3u16.to_be_bytes());
        tiff.extend_from_slice(&1u32.to_be_bytes());
        tiff.extend_from_slice(&8u16.to_be_bytes());
        tiff.extend_from_slice(&0u16.to_be_bytes());
        assert_eq!(parse_tiff_orientation(&tiff), Some(8));
    }
}
