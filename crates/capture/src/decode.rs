//! Bounded-memory offline image decoding (JPEG, PNG, PGM) to EXIF-normalized
//! 8-bit grayscale buffers for the `scanCAD by Nexvora` digitization pipeline.
//!
//! Uses only already-locked pure-Rust crates (`png 0.18.1`, `zune-jpeg 0.5.19`,
//! `zune-core 0.5.6`) — zero OpenCV, zero network, zero `unsafe` code in this crate.

use std::fs;
use std::io::Cursor;
use std::path::Path;

use png::{ColorType, Decoder as PngDecoder, Limits as PngLimits, Transformations};
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use crate::exif::{normalize_exif_buffer, parse_jpeg_exif_orientation, parse_tiff_orientation};
use crate::file::{inspect_image_header, ImageFormat, MAX_IMAGE_PIXELS};
use crate::sha256::sha256_hex;

/// Maximum decoded width or height accepted (prevents pathological strip images).
pub const MAX_DECODE_DIMENSION_PX: u32 = 16_000;

/// Maximum encoded file size and PNG decoder scratch budget (256 MiB).
pub const MAX_DECODE_MEMORY_BYTES: usize = 256 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodedImageFormat {
    Png,
    Jpeg,
    Pgm,
}

impl DecodedImageFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            DecodedImageFormat::Png => "PNG",
            DecodedImageFormat::Jpeg => "JPEG",
            DecodedImageFormat::Pgm => "PGM",
        }
    }

    pub fn mime_type(self) -> &'static str {
        match self {
            DecodedImageFormat::Png => "image/png",
            DecodedImageFormat::Jpeg => "image/jpeg",
            DecodedImageFormat::Pgm => "image/x-portable-graymap",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedGrayscale {
    pub format: DecodedImageFormat,
    pub raw_width: u32,
    pub raw_height: u32,
    pub width: u32,
    pub height: u32,
    pub exif_orientation: u8,
    pub sha256_hex: String,
    pub byte_count: u64,
    pub gray: Vec<u8>,
}

fn validate_decode_dims(w: u32, h: u32) -> Result<usize, String> {
    if w == 0 || h == 0 {
        return Err("Image dimensions must be non-zero.".to_string());
    }
    if w > MAX_DECODE_DIMENSION_PX || h > MAX_DECODE_DIMENSION_PX {
        return Err(format!(
            "Image dimension {w}x{h} exceeds safety limit {MAX_DECODE_DIMENSION_PX} px."
        ));
    }
    let pixels = u64::from(w)
        .checked_mul(u64::from(h))
        .ok_or_else(|| "Image dimensions overflow.".to_string())?;
    if pixels > MAX_IMAGE_PIXELS {
        return Err(format!(
            "Image resolution {w}x{h} ({pixels} px) exceeds safety limit {MAX_IMAGE_PIXELS} px."
        ));
    }
    usize::try_from(pixels).map_err(|_| "Image pixel count does not fit in memory.".to_string())
}

/// Converts ITU-R BT.601 RGB to 8-bit luma with integer rounding.
#[inline]
fn rgb_to_luma(r: u8, g: u8, b: u8) -> u8 {
    ((299u32 * u32::from(r) + 587u32 * u32::from(g) + 114u32 * u32::from(b) + 500u32) / 1000u32)
        as u8
}

/// Alpha-composites a channel onto a white paper/table background (255).
#[inline]
fn composite_on_white(val: u8, alpha: u8) -> u8 {
    let a = u32::from(alpha);
    ((u32::from(val) * a + 255u32 * (255u32 - a) + 127u32) / 255u32) as u8
}

/// Extracts EXIF orientation (1–8) from a PNG `eXIf` chunk if present. Defaults to `1`.
pub fn parse_png_exif_orientation(bytes: &[u8]) -> u8 {
    const SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.len() < 12 || bytes[0..8] != SIG {
        return 1;
    }
    let mut pos = 8usize;
    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
            as usize;
        let ctype = &bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let Some(data_end) = data_start.checked_add(len) else {
            break;
        };
        let Some(next_pos) = data_end.checked_add(4) else {
            break;
        };
        if next_pos > bytes.len() {
            break;
        }
        if ctype == b"eXIf" {
            let payload = &bytes[data_start..data_end];
            if let Some(orient) = parse_tiff_orientation(payload) {
                return orient;
            }
        }
        if ctype == b"IEND" {
            break;
        }
        pos = next_pos;
    }
    1
}

/// Minimal pure-Rust Netpbm PGM (`P5` binary / `P2` ASCII) grayscale parser.
/// Rejects non-PGM headers, `maxval` outside `1..=255`, and images exceeding `MAX_IMAGE_PIXELS`.
pub fn parse_pgm_grayscale(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut pos = 0usize;
    let next_token = |data: &[u8], i: &mut usize| -> Option<String> {
        loop {
            while *i < data.len() && data[*i].is_ascii_whitespace() {
                *i += 1;
            }
            if *i < data.len() && data[*i] == b'#' {
                while *i < data.len() && data[*i] != b'\n' {
                    *i += 1;
                }
                continue;
            }
            break;
        }
        let start = *i;
        while *i < data.len() && !data[*i].is_ascii_whitespace() && data[*i] != b'#' {
            *i += 1;
        }
        if *i == start {
            None
        } else {
            Some(String::from_utf8_lossy(&data[start..*i]).to_string())
        }
    };

    let magic = next_token(bytes, &mut pos).ok_or("Empty PGM file.")?;
    if magic != "P5" && magic != "P2" {
        return Err(format!(
            "Unsupported PGM magic '{magic}' (expected P5 or P2)."
        ));
    }
    let width: u32 = next_token(bytes, &mut pos)
        .ok_or("Missing PGM width.")?
        .parse()
        .map_err(|_| "Invalid PGM width.".to_string())?;
    let height: u32 = next_token(bytes, &mut pos)
        .ok_or("Missing PGM height.")?
        .parse()
        .map_err(|_| "Invalid PGM height.".to_string())?;
    let maxval: u32 = next_token(bytes, &mut pos)
        .ok_or("Missing PGM maxval.")?
        .parse()
        .map_err(|_| "Invalid PGM maxval.".to_string())?;
    let count = validate_decode_dims(width, height)?;
    if maxval == 0 || maxval > 255 {
        return Err(format!(
            "Unsupported PGM maxval {maxval} (must be 1..=255)."
        ));
    }

    let pixels = if magic == "P5" {
        if pos >= bytes.len() || !bytes[pos].is_ascii_whitespace() {
            return Err("Missing whitespace byte after PGM P5 header.".to_string());
        }
        pos += 1;
        if bytes.len() - pos < count {
            return Err(format!(
                "Truncated PGM P5 data: need {count} bytes, got {}.",
                bytes.len() - pos
            ));
        }
        bytes[pos..pos + count]
            .iter()
            .map(|&v| {
                if maxval == 255 {
                    v
                } else {
                    ((u32::from(v) * 255) / maxval) as u8
                }
            })
            .collect()
    } else {
        if bytes.len().saturating_sub(pos) < count {
            return Err(format!(
                "Truncated PGM P2 data: need at least {count} bytes for {count} samples, got {}.",
                bytes.len().saturating_sub(pos)
            ));
        }
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            let tok = next_token(bytes, &mut pos).ok_or("Truncated PGM P2 pixel data.")?;
            let val: u32 = tok
                .parse()
                .map_err(|_| format!("Invalid P2 sample '{tok}'."))?;
            if val > maxval {
                return Err(format!("P2 sample {val} exceeds maxval {maxval}."));
            }
            out.push(if maxval == 255 {
                val as u8
            } else {
                ((val * 255) / maxval) as u8
            });
        }
        out
    };
    Ok((width, height, pixels))
}

fn decode_png_to_gray(bytes: &[u8]) -> Result<(u32, u32, u8, Vec<u8>), String> {
    let hdr = inspect_image_header(bytes)?;
    let pixel_count = validate_decode_dims(hdr.width_px, hdr.height_px)?;
    let orient = parse_png_exif_orientation(bytes);

    let limits = PngLimits {
        bytes: MAX_DECODE_MEMORY_BYTES,
    };
    let mut decoder = PngDecoder::new_with_limits(Cursor::new(bytes), limits);
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("PNG header decode failed: {e}"))?;
    let info = reader.info();
    let _ = validate_decode_dims(info.width, info.height)?;

    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| "PNG output buffer size exceeds platform bounds.".to_string())?;
    if buf_size > MAX_DECODE_MEMORY_BYTES {
        return Err(format!(
            "Decoded PNG buffer ({buf_size} bytes) exceeds limit ({MAX_DECODE_MEMORY_BYTES} bytes)."
        ));
    }

    let mut raw = vec![0u8; buf_size];
    let frame = reader
        .next_frame(&mut raw)
        .map_err(|e| format!("PNG pixel decode failed: {e}"))?;
    let data = &raw[..frame.buffer_size()];
    let w = frame.width;
    let h = frame.height;
    let gray = match frame.color_type {
        ColorType::Grayscale => {
            if data.len() < pixel_count {
                return Err("Truncated PNG grayscale data.".to_string());
            }
            raw.truncate(pixel_count);
            raw
        }
        ColorType::GrayscaleAlpha => {
            if data.len() < pixel_count * 2 {
                return Err("Truncated PNG grayscale+alpha data.".to_string());
            }
            let mut g = Vec::with_capacity(pixel_count);
            for px in data[..pixel_count * 2].as_chunks::<2>().0 {
                g.push(composite_on_white(px[0], px[1]));
            }
            g
        }
        ColorType::Rgb => {
            if data.len() < pixel_count * 3 {
                return Err("Truncated PNG RGB data.".to_string());
            }
            let mut g = Vec::with_capacity(pixel_count);
            for px in data[..pixel_count * 3].as_chunks::<3>().0 {
                g.push(rgb_to_luma(px[0], px[1], px[2]));
            }
            g
        }
        ColorType::Rgba => {
            if data.len() < pixel_count * 4 {
                return Err("Truncated PNG RGBA data.".to_string());
            }
            let mut g = Vec::with_capacity(pixel_count);
            for px in data[..pixel_count * 4].as_chunks::<4>().0 {
                let l = rgb_to_luma(px[0], px[1], px[2]);
                g.push(composite_on_white(l, px[3]));
            }
            g
        }
        ColorType::Indexed => {
            return Err("Unexpected unexpanded indexed PNG after EXPAND transform.".to_string());
        }
    };

    Ok((w, h, orient, gray))
}

fn decode_jpeg_to_gray(bytes: &[u8]) -> Result<(u32, u32, u8, Vec<u8>), String> {
    let hdr = inspect_image_header(bytes)?;
    let pixel_count = validate_decode_dims(hdr.width_px, hdr.height_px)?;
    let orient = parse_jpeg_exif_orientation(bytes);

    let opts = DecoderOptions::default()
        .set_max_width(MAX_DECODE_DIMENSION_PX as usize)
        .set_max_height(MAX_DECODE_DIMENSION_PX as usize)
        .jpeg_set_out_colorspace(ColorSpace::Luma);
    let mut decoder = JpegDecoder::new_with_options(Cursor::new(bytes), opts);
    decoder
        .decode_headers()
        .map_err(|e| format!("JPEG header decode failed: {e}"))?;
    let info = decoder
        .info()
        .ok_or_else(|| "JPEG decoder missing image info after header read.".to_string())?;
    let w = u32::from(info.width);
    let h = u32::from(info.height);
    let _ = validate_decode_dims(w, h)?;

    // For CMYK/YCCK/RGB input where direct Luma may fail, decode RGB and convert safely.
    let input_cs = decoder.input_colorspace();
    let gray = if matches!(input_cs, Some(ColorSpace::CMYK | ColorSpace::YCCK)) {
        let rgb_opts = DecoderOptions::default()
            .set_max_width(MAX_DECODE_DIMENSION_PX as usize)
            .set_max_height(MAX_DECODE_DIMENSION_PX as usize)
            .jpeg_set_out_colorspace(ColorSpace::RGB);
        let mut rgb_dec = JpegDecoder::new_with_options(Cursor::new(bytes), rgb_opts);
        let rgb = rgb_dec
            .decode()
            .map_err(|e| format!("JPEG pixel decode failed: {e}"))?;
        if rgb.len() < pixel_count * 3 {
            return Err("Truncated JPEG decoded RGB buffer.".to_string());
        }
        rgb[..pixel_count * 3]
            .as_chunks::<3>()
            .0
            .iter()
            .map(|px| rgb_to_luma(px[0], px[1], px[2]))
            .collect()
    } else {
        let mut buf = decoder
            .decode()
            .map_err(|e| format!("JPEG pixel decode failed: {e}"))?;
        if buf.len() < pixel_count {
            return Err("Truncated JPEG decoded luma buffer.".to_string());
        }
        buf.truncate(pixel_count);
        buf
    };

    Ok((w, h, orient, gray))
}

/// Decodes raw immutable JPEG, PNG, or PGM bytes into an EXIF-normalized
/// 8-bit grayscale buffer with strict pixel/dimension/memory bounds.
pub fn decode_image_to_grayscale(bytes: &[u8]) -> Result<DecodedGrayscale, String> {
    if bytes.len() > MAX_DECODE_MEMORY_BYTES {
        return Err(format!(
            "Encoded image size ({} bytes) exceeds safety limit ({MAX_DECODE_MEMORY_BYTES} bytes).",
            bytes.len()
        ));
    }
    let sha = sha256_hex(bytes);
    let byte_count = bytes.len() as u64;

    let (format, raw_w, raw_h, orient, raw_gray) =
        if bytes.len() >= 8 && bytes[0..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
            let (w, h, o, g) = decode_png_to_gray(bytes)?;
            (DecodedImageFormat::Png, w, h, o, g)
        } else if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
            let (w, h, o, g) = decode_jpeg_to_gray(bytes)?;
            (DecodedImageFormat::Jpeg, w, h, o, g)
        } else if bytes.len() >= 2 && (bytes.starts_with(b"P5") || bytes.starts_with(b"P2")) {
            let (w, h, g) = parse_pgm_grayscale(bytes)?;
            (DecodedImageFormat::Pgm, w, h, 1, g)
        } else {
            // Defer to inspect_image_header for consistent error text on unknown formats
            let _ = inspect_image_header(bytes)?;
            return Err("Unsupported image format (expected JPEG, PNG, or PGM).".to_string());
        };

    let (norm_gray, norm_w, norm_h) = if orient <= 1 || orient > 8 {
        (raw_gray, raw_w as usize, raw_h as usize)
    } else {
        normalize_exif_buffer(&raw_gray, raw_w as usize, raw_h as usize, 1, orient)
    };

    Ok(DecodedGrayscale {
        format,
        raw_width: raw_w,
        raw_height: raw_h,
        width: norm_w as u32,
        height: norm_h as u32,
        exif_orientation: orient,
        sha256_hex: sha,
        byte_count,
        gray: norm_gray,
    })
}

/// Reads an image file immutably (size-bounded) and decodes to EXIF-normalized grayscale.
pub fn decode_image_file_to_grayscale(path: &Path) -> Result<DecodedGrayscale, String> {
    let meta =
        fs::metadata(path).map_err(|e| format!("Failed to stat '{}': {e}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("'{}' is not a regular file.", path.display()));
    }
    if meta.len() > MAX_DECODE_MEMORY_BYTES as u64 {
        return Err(format!(
            "Image file '{}' ({} bytes) exceeds safety limit ({MAX_DECODE_MEMORY_BYTES} bytes).",
            path.display(),
            meta.len()
        ));
    }
    let bytes = fs::read(path).map_err(|e| format!("Failed to read '{}': {e}", path.display()))?;
    let mut decoded = decode_image_to_grayscale(&bytes)?;
    // Validate format consistency if header check passed (already enforced by magic bytes)
    let _ = ImageFormat::Png;
    if decoded.gray.len() != (decoded.width as usize) * (decoded.height as usize) {
        return Err("Internal decoded buffer dimension mismatch.".to_string());
    }
    decoded.byte_count = meta.len();
    Ok(decoded)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use png::{BitDepth, Encoder as PngEncoder};

    pub(crate) fn encode_rgb_png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = PngEncoder::new(&mut out, width, height);
            enc.set_color(ColorType::Rgb);
            enc.set_depth(BitDepth::Eight);
            let mut writer = enc.write_header().expect("png header");
            writer.write_image_data(rgb).expect("png data");
        }
        out
    }

    pub(crate) fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = PngEncoder::new(&mut out, width, height);
            enc.set_color(ColorType::Rgba);
            enc.set_depth(BitDepth::Eight);
            let mut writer = enc.write_header().expect("png header");
            writer.write_image_data(rgba).expect("png data");
        }
        out
    }

    /// Minimal deterministic baseline grayscale JFIF+EXIF JPEG encoder (test fixture helper).
    /// Encodes `width x height` (multiples of 8) using flat 8x8 DC blocks quantized with Q=1,
    /// standard Annex K DC luminance Huffman table, and optional APP1 EXIF Orientation (1–8).
    pub(crate) fn encode_baseline_gray_jpeg(
        width: u16,
        height: u16,
        gray: &[u8],
        exif_orientation: Option<u8>,
    ) -> Vec<u8> {
        assert_eq!(width % 8, 0);
        assert_eq!(height % 8, 0);
        let mut out = Vec::new();
        // SOI
        out.extend_from_slice(&[0xFF, 0xD8]);
        // Optional APP1 EXIF Orientation (little-endian TIFF)
        if let Some(orient) = exif_orientation {
            out.extend_from_slice(&[0xFF, 0xE1]);
            let mut payload = Vec::new();
            payload.extend_from_slice(b"Exif\0\0");
            payload.extend_from_slice(b"II");
            payload.extend_from_slice(&42u16.to_le_bytes());
            payload.extend_from_slice(&8u32.to_le_bytes());
            payload.extend_from_slice(&1u16.to_le_bytes());
            payload.extend_from_slice(&0x0112u16.to_le_bytes());
            payload.extend_from_slice(&3u16.to_le_bytes());
            payload.extend_from_slice(&1u32.to_le_bytes());
            payload.extend_from_slice(&u16::from(orient).to_le_bytes());
            payload.extend_from_slice(&0u16.to_le_bytes());
            payload.extend_from_slice(&0u32.to_le_bytes());
            let len = (payload.len() + 2) as u16;
            out.extend_from_slice(&len.to_be_bytes());
            out.extend_from_slice(&payload);
        }
        // DQT (table 0, all 1s for crisp lossless DC block averages)
        out.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x43, 0x00]);
        out.extend_from_slice(&[1u8; 64]);
        // SOF0 (baseline DCT, 8-bit, 1 component grayscale)
        out.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x0B, 0x08]);
        out.extend_from_slice(&height.to_be_bytes());
        out.extend_from_slice(&width.to_be_bytes());
        out.extend_from_slice(&[0x01, 0x01, 0x11, 0x00]);
        // DHT DC luminance table 0 (JPEG Annex K.3.1)
        let dc_counts: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
        let dc_vals: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        let dc_codes: [(u16, u8); 12] = [
            (0b00, 2),
            (0b010, 3),
            (0b011, 3),
            (0b100, 3),
            (0b101, 3),
            (0b110, 3),
            (0b1110, 4),
            (0b11110, 5),
            (0b111110, 6),
            (0b1111110, 7),
            (0b11111110, 8),
            (0b111111110, 9),
        ];
        out.extend_from_slice(&[0xFF, 0xC4, 0x00, (2 + 1 + 16 + dc_vals.len()) as u8, 0x00]);
        out.extend_from_slice(&dc_counts);
        out.extend_from_slice(&dc_vals);
        // DHT AC luminance table 0 (only EOB symbol 0x00, 1-bit code `0`)
        let mut ac_counts = [0u8; 16];
        ac_counts[0] = 1;
        out.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x14, 0x10]);
        out.extend_from_slice(&ac_counts);
        out.push(0x00);
        // SOS
        out.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]);

        struct BitWriter {
            buf: Vec<u8>,
            acc: u32,
            nbits: u8,
        }
        impl BitWriter {
            fn write(&mut self, bits: u16, len: u8) {
                self.acc = (self.acc << len) | u32::from(bits);
                self.nbits += len;
                while self.nbits >= 8 {
                    self.nbits -= 8;
                    let b = ((self.acc >> self.nbits) & 0xFF) as u8;
                    self.buf.push(b);
                    if b == 0xFF {
                        self.buf.push(0x00);
                    }
                }
            }
            fn flush(&mut self) {
                if self.nbits > 0 {
                    let pad = 8 - self.nbits;
                    self.write((1u16 << pad) - 1, pad);
                }
            }
        }

        let mut bw = BitWriter {
            buf: Vec::new(),
            acc: 0,
            nbits: 0,
        };
        let mut prev_dc = 0i32;
        let w = width as usize;
        let bx_count = (width / 8) as usize;
        let by_count = (height / 8) as usize;
        for by in 0..by_count {
            for bx in 0..bx_count {
                let mut sum = 0i32;
                for dy in 0..8 {
                    for dx in 0..8 {
                        sum += i32::from(gray[(by * 8 + dy) * w + (bx * 8 + dx)]);
                    }
                }
                let avg = (sum + 32) / 64;
                // JPEG DC coefficient is 8 * (pixel_avg - 128)
                let dc = (avg - 128) * 8;
                let diff = dc - prev_dc;
                prev_dc = dc;
                let abs_d = diff.unsigned_abs();
                let ssss = if abs_d == 0 {
                    0u8
                } else {
                    (32 - abs_d.leading_zeros()) as u8
                };
                let (code, clen) = dc_codes[ssss as usize];
                bw.write(code, clen);
                if ssss > 0 {
                    let amp = if diff >= 0 {
                        diff as u16
                    } else {
                        ((1i32 << ssss) - 1 + diff) as u16
                    };
                    bw.write(amp, ssss);
                }
                // AC EOB (code `0`, 1 bit)
                bw.write(0, 1);
            }
        }
        bw.flush();
        out.extend_from_slice(&bw.buf);
        // EOI
        out.extend_from_slice(&[0xFF, 0xD9]);
        out
    }

    #[test]
    fn decodes_rgb_and_rgba_png_to_bt601_luma() {
        // 2x1 RGB: pure red (255,0,0 -> 76), pure green (0,255,0 -> 150)
        let png_rgb = encode_rgb_png(2, 1, &[255, 0, 0, 0, 255, 0]);
        let d = decode_image_to_grayscale(&png_rgb).expect("decode rgb png");
        assert_eq!(d.format, DecodedImageFormat::Png);
        assert_eq!((d.width, d.height, d.exif_orientation), (2, 1, 1));
        assert_eq!(d.gray, vec![76, 150]);
        assert_eq!(d.sha256_hex.len(), 64);

        // 2x1 RGBA: black transparent -> white (255), black opaque -> black (0)
        let png_rgba = encode_rgba_png(2, 1, &[0, 0, 0, 0, 0, 0, 0, 255]);
        let da = decode_image_to_grayscale(&png_rgba).expect("decode rgba png");
        assert_eq!(da.gray, vec![255, 0]);
    }

    #[test]
    fn decodes_baseline_jpeg_and_applies_exif_orientation_6() {
        let w = 16u16;
        let h = 24u16;
        let mut src = vec![240u8; (w as usize) * (h as usize)];
        // Dark 8x8 block in top-left (0..8, 0..8)
        for y in 0..8 {
            for x in 0..8 {
                src[y * (w as usize) + x] = 20;
            }
        }
        let jpg = encode_baseline_gray_jpeg(w, h, &src, Some(6));
        let d = decode_image_to_grayscale(&jpg).expect("decode exif jpeg");
        assert_eq!(d.format, DecodedImageFormat::Jpeg);
        assert_eq!((d.raw_width, d.raw_height), (16, 24));
        assert_eq!((d.width, d.height), (24, 16));
        assert_eq!(d.exif_orientation, 6);
        // Orientation 6 (90° CW): old top-left (0,0) moves to top-right (23, 0)
        assert!(
            d.gray[23] < 40,
            "expected rotated dark pixel at top-right, got {}",
            d.gray[23]
        );
        assert!(
            d.gray[0] > 210,
            "expected bright pixel at top-left, got {}",
            d.gray[0]
        );
    }

    #[test]
    fn rejects_corrupt_truncated_and_oversized_headers_before_decode() {
        assert!(decode_image_to_grayscale(b"not an image").is_err());
        let png = encode_rgb_png(8, 8, &[128u8; 8 * 8 * 3]);
        assert!(decode_image_to_grayscale(&png[..png.len() / 2]).is_err());
        let jpg = encode_baseline_gray_jpeg(8, 8, &[128u8; 64], None);
        assert!(decode_image_to_grayscale(&jpg[..jpg.len() / 2]).is_err());

        // Forged 10000x10000 PNG IHDR (100 MP > 40 MP limit) rejected immediately
        let mut fake = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        fake.extend_from_slice(&[0, 0, 0, 13, b'I', b'H', b'D', b'R']);
        fake.extend_from_slice(&10_000u32.to_be_bytes());
        fake.extend_from_slice(&10_000u32.to_be_bytes());
        fake.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
        let err = decode_image_to_grayscale(&fake).expect_err("must reject >40MP");
        assert!(err.contains("exceeds safety limit"));
    }

    #[test]
    fn parses_pgm_p5_and_p2() {
        let p5 = b"P5\n# synthetic\n2 2\n255\n\x00\x40\x80\xff";
        assert_eq!(
            parse_pgm_grayscale(p5).unwrap(),
            (2, 2, vec![0, 64, 128, 255])
        );
        let p2 = b"P2\n# ascii\n2 2\n10\n0 5 10 2\n";
        assert_eq!(
            parse_pgm_grayscale(p2).unwrap(),
            (2, 2, vec![0, 127, 255, 51])
        );
    }
}
