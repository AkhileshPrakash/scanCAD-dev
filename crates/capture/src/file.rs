//! Pure-Rust image magic-byte & dimension header inspection (no external crate required).
//! Full EXIF 1-8 decoding and SHA-256 verification integrate during P1-T02 once deps are pinned.

pub const MAX_IMAGE_PIXELS: u64 = 40_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageHeader {
    pub format: ImageFormat,
    pub width_px: u32,
    pub height_px: u32,
}

pub fn inspect_image_header(bytes: &[u8]) -> Result<ImageHeader, String> {
    if bytes.len() >= 24 && bytes[0..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        validate_dims(w, h)?;
        return Ok(ImageHeader {
            format: ImageFormat::Png,
            width_px: w,
            height_px: h,
        });
    }

    if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        // Scan JPEG SOF0/SOF2 markers for dimensions without allocating full pixel buffer
        let mut i = 2usize;
        while i + 9 < bytes.len() {
            if bytes[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = bytes[i + 1];
            i += 2;
            if marker == 0xD9 || marker == 0xDA {
                break;
            }
            if i + 2 > bytes.len() {
                break;
            }
            let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
            if seg_len < 2 || i + seg_len > bytes.len() {
                return Err("Truncated or malformed JPEG segment.".to_string());
            }
            if matches!(marker, 0xC0 | 0xC1 | 0xC2) && i + 7 <= bytes.len() {
                let h = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
                let w = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
                validate_dims(w, h)?;
                return Ok(ImageHeader {
                    format: ImageFormat::Jpeg,
                    width_px: w,
                    height_px: h,
                });
            }
            i += seg_len;
        }
        return Err("JPEG SOF dimension header not found.".to_string());
    }

    Err("Unsupported or corrupted image file (expected JPEG or PNG).".to_string())
}

fn validate_dims(w: u32, h: u32) -> Result<(), String> {
    if w == 0 || h == 0 {
        return Err("Image dimensions must be non-zero.".to_string());
    }
    let pixels = u64::from(w) * u64::from(h);
    if pixels > MAX_IMAGE_PIXELS {
        return Err(format!(
            "Image resolution {w}x{h} ({pixels} px) exceeds safety limit {MAX_IMAGE_PIXELS} px."
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_png_header_dimensions() {
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        png.extend_from_slice(&[0, 0, 0, 13, b'I', b'H', b'D', b'R']);
        png.extend_from_slice(&1200u32.to_be_bytes());
        png.extend_from_slice(&800u32.to_be_bytes());
        let hdr = inspect_image_header(&png).expect("valid png header");
        assert_eq!(hdr.format, ImageFormat::Png);
        assert_eq!(hdr.width_px, 1200);
        assert_eq!(hdr.height_px, 800);
    }

    #[test]
    fn rejects_invalid_magic() {
        assert!(inspect_image_header(b"not an image").is_err());
    }
}
