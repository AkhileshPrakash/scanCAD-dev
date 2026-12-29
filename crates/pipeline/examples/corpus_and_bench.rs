//! Deterministic Realistic Sample Garment Pattern Corpus + Performance/Memory Benchmark.
//!
//! Generates 7 original synthetic garment patterns (`bodice_front`, `bodice_back`, `sleeve`,
//! `collar`, `pocket`, `shorts_front`, `asymmetric_cutout`) plus 7 capture-condition tests
//! (dark mat + `auto_polarity`, uneven lighting ramp, 3x3 defocus blur, textured surface noise,
//! perspective keystone + homography recovery, EXIF orientation 6 JPEG, radial barrel distortion).
//!
//! Modes:
//!   corpus_and_bench --corpus <out_dir>
//!   corpus_and_bench --bench-res <2mp|8mp|12mp|batch>

use std::env;
use std::fs;
use std::path::Path;
use std::time::Instant;

use scancad_apparel_dxf::{audit_dxf_ascii, export_draft_dxf, DxfDialect};
use scancad_calibration::{apply_homography, solve_homography_least_squares};
use scancad_capture::decode_image_to_grayscale;
use scancad_pattern_core::{EvidenceSource, FeatureStatus, PixelPoint, WorldPointMm};
use scancad_pipeline::{digitize_grayscale_buffer, digitize_image_bytes, DigitizeOptions};
use scancad_project_store::{serialize_project_full, ProjectDirs};

#[derive(Clone, Copy)]
struct Pt {
    x: f64,
    y: f64,
}

struct GarmentTruth {
    name: &'static str,
    outer_mm: Vec<Pt>,
    holes_mm: Vec<(Pt, f64)>, // center, radius_mm
    min_holes_expected: usize,
    scale_mm_per_px: f64,
    dark_piece_on_light: bool,
    desc: &'static str,
}

fn cubic(p0: Pt, p1: Pt, p2: Pt, p3: Pt, steps: usize) -> Vec<Pt> {
    let mut out = Vec::with_capacity(steps);
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let mt = 1.0 - t;
        out.push(Pt {
            x: mt * mt * mt * p0.x
                + 3.0 * mt * mt * t * p1.x
                + 3.0 * mt * t * t * p2.x
                + t * t * t * p3.x,
            y: mt * mt * mt * p0.y
                + 3.0 * mt * mt * t * p1.y
                + 3.0 * mt * t * t * p2.y
                + t * t * t * p3.y,
        });
    }
    out
}

fn poly_bounds(pts: &[Pt]) -> (f64, f64, f64, f64) {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for p in pts {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    (min_x, min_y, max_x, max_y)
}

fn point_in_poly(p: Pt, poly: &[Pt]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let pi = poly[i];
        let pj = poly[j];
        let intersect = ((pi.y > p.y) != (pj.y > p.y))
            && (p.x < (pj.x - pi.x) * (p.y - pi.y) / (pj.y - pi.y + 1e-12) + pi.x);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn build_garment_corpus() -> Vec<GarmentTruth> {
    // 1. Bodice front: curved neckline, shoulder slope, armhole curve, V side notch, waist dart drill hole.
    let mut bf = vec![
        Pt { x: 0.0, y: 0.0 },
        Pt { x: 180.0, y: 0.0 },
        // Side seam with V-notch around y=120
        Pt { x: 180.0, y: 112.0 },
        Pt { x: 168.0, y: 120.0 },
        Pt { x: 180.0, y: 128.0 },
        Pt { x: 180.0, y: 200.0 },
    ];
    bf.extend(cubic(
        Pt { x: 180.0, y: 200.0 },
        Pt { x: 132.0, y: 215.0 },
        Pt { x: 126.0, y: 278.0 },
        Pt { x: 135.0, y: 315.0 },
        18,
    ));
    bf.push(Pt { x: 65.0, y: 340.0 });
    bf.extend(cubic(
        Pt { x: 65.0, y: 340.0 },
        Pt { x: 52.0, y: 290.0 },
        Pt { x: 25.0, y: 272.0 },
        Pt { x: 0.0, y: 268.0 },
        14,
    ));

    // 2. Bodice back: higher neckline, curved armhole, center-back seam.
    let mut bb = vec![
        Pt { x: 0.0, y: 0.0 },
        Pt { x: 175.0, y: 0.0 },
        Pt { x: 175.0, y: 205.0 },
    ];
    bb.extend(cubic(
        Pt { x: 175.0, y: 205.0 },
        Pt { x: 135.0, y: 222.0 },
        Pt { x: 130.0, y: 280.0 },
        Pt { x: 138.0, y: 318.0 },
        18,
    ));
    bb.push(Pt { x: 65.0, y: 340.0 });
    bb.extend(cubic(
        Pt { x: 65.0, y: 340.0 },
        Pt { x: 48.0, y: 318.0 },
        Pt { x: 24.0, y: 314.0 },
        Pt { x: 0.0, y: 312.0 },
        12,
    ));

    // 3. Sleeve: symmetrical bell sleeve cap with cuff notch.
    let mut sl = vec![
        Pt { x: 40.0, y: 0.0 },
        Pt { x: 120.0, y: 0.0 },
        Pt { x: 128.0, y: 12.0 },
        Pt { x: 136.0, y: 0.0 },
        Pt { x: 210.0, y: 0.0 },
        Pt { x: 250.0, y: 240.0 },
    ];
    sl.extend(cubic(
        Pt { x: 250.0, y: 240.0 },
        Pt { x: 205.0, y: 270.0 },
        Pt { x: 175.0, y: 365.0 },
        Pt { x: 125.0, y: 365.0 },
        16,
    ));
    sl.extend(cubic(
        Pt { x: 125.0, y: 365.0 },
        Pt { x: 75.0, y: 365.0 },
        Pt { x: 45.0, y: 270.0 },
        Pt { x: 0.0, y: 240.0 },
        16,
    ));

    // 4. Shirt collar: gently curved crescent band.
    let mut col = vec![Pt { x: 0.0, y: 0.0 }];
    col.extend(cubic(
        Pt { x: 0.0, y: 0.0 },
        Pt { x: 90.0, y: 28.0 },
        Pt { x: 210.0, y: 28.0 },
        Pt { x: 300.0, y: 0.0 },
        18,
    ));
    col.push(Pt { x: 312.0, y: 58.0 });
    col.extend(cubic(
        Pt { x: 312.0, y: 58.0 },
        Pt { x: 215.0, y: 84.0 },
        Pt { x: 85.0, y: 84.0 },
        Pt { x: -12.0, y: 58.0 },
        18,
    ));

    // 5. Patch pocket: chamfered lower corners + reinforcement buttonhole cutout.
    let pk = vec![
        Pt { x: 0.0, y: 120.0 },
        Pt { x: 110.0, y: 120.0 },
        Pt { x: 110.0, y: 28.0 },
        Pt { x: 82.0, y: 0.0 },
        Pt { x: 28.0, y: 0.0 },
        Pt { x: 0.0, y: 28.0 },
    ];

    // 6. Shorts front: curved crotch J-curve, hem notch, slanted pocket line.
    let mut sh = vec![
        Pt { x: 0.0, y: 0.0 },
        Pt { x: 105.0, y: 0.0 },
        Pt { x: 112.0, y: 10.0 },
        Pt { x: 119.0, y: 0.0 },
        Pt { x: 225.0, y: 0.0 },
        Pt { x: 235.0, y: 255.0 },
        Pt { x: 40.0, y: 265.0 },
        Pt { x: 38.0, y: 135.0 },
    ];
    sh.extend(cubic(
        Pt { x: 38.0, y: 135.0 },
        Pt { x: 36.0, y: 95.0 },
        Pt { x: 18.0, y: 78.0 },
        Pt { x: 0.0, y: 75.0 },
        14,
    ));

    // 7. Asymmetric cutout panel: large internal window + concave scallop.
    let mut asym = vec![
        Pt { x: 0.0, y: 0.0 },
        Pt { x: 210.0, y: 12.0 },
        Pt { x: 245.0, y: 110.0 },
    ];
    asym.extend(cubic(
        Pt { x: 245.0, y: 110.0 },
        Pt { x: 195.0, y: 130.0 },
        Pt { x: 195.0, y: 175.0 },
        Pt { x: 230.0, y: 210.0 },
        14,
    ));
    asym.push(Pt { x: 40.0, y: 240.0 });
    asym.push(Pt { x: -12.0, y: 120.0 });

    vec![
        GarmentTruth {
            name: "bodice_front",
            outer_mm: bf,
            holes_mm: vec![(Pt { x: 96.0, y: 145.0 }, 9.0)],
            min_holes_expected: 1,
            scale_mm_per_px: 1.0,
            dark_piece_on_light: true,
            desc: "Curved neckline/armhole, V side notch, internal dart drill hole",
        },
        GarmentTruth {
            name: "bodice_back",
            outer_mm: bb,
            holes_mm: vec![(Pt { x: 88.0, y: 155.0 }, 8.0)],
            min_holes_expected: 1,
            scale_mm_per_px: 1.0,
            dark_piece_on_light: true,
            desc: "High neckline, curved armhole, center-back seam, internal hole",
        },
        GarmentTruth {
            name: "sleeve",
            outer_mm: sl,
            holes_mm: vec![],
            min_holes_expected: 0,
            scale_mm_per_px: 1.0,
            dark_piece_on_light: true,
            desc: "Bell sleeve cap with hem V-notch",
        },
        GarmentTruth {
            name: "collar",
            outer_mm: col,
            holes_mm: vec![],
            min_holes_expected: 0,
            scale_mm_per_px: 1.0,
            dark_piece_on_light: true,
            desc: "Curved crescent shirt collar band",
        },
        GarmentTruth {
            name: "pocket",
            outer_mm: pk,
            holes_mm: vec![(Pt { x: 55.0, y: 92.0 }, 7.0)],
            min_holes_expected: 1,
            scale_mm_per_px: 0.75,
            dark_piece_on_light: true,
            desc: "Chamfered patch pocket with buttonhole cutout",
        },
        GarmentTruth {
            name: "shorts_front",
            outer_mm: sh,
            holes_mm: vec![(Pt { x: 148.0, y: 195.0 }, 8.5)],
            min_holes_expected: 1,
            scale_mm_per_px: 1.0,
            dark_piece_on_light: true,
            desc: "Curved crotch J-curve, hem notch, pocket drill mark",
        },
        GarmentTruth {
            name: "asymmetric_cutout",
            outer_mm: asym,
            holes_mm: vec![(Pt { x: 105.0, y: 120.0 }, 24.0)],
            min_holes_expected: 1,
            scale_mm_per_px: 1.0,
            dark_piece_on_light: true,
            desc: "Asymmetric scalloped panel with large internal cutout",
        },
    ]
}

fn render_garment_gray(g: &GarmentTruth, pad_px: usize) -> (Vec<u8>, usize, usize, f64, f64) {
    let (mnx, mny, mxx, mxy) = poly_bounds(&g.outer_mm);
    let s = g.scale_mm_per_px;
    let w = ((mxx - mnx) / s).ceil() as usize + pad_px * 2;
    let h = ((mxy - mny) / s).ceil() as usize + pad_px * 2;
    let (bg, fg) = if g.dark_piece_on_light {
        (232u8, 32u8)
    } else {
        (28u8, 228u8)
    };
    let mut gray = vec![bg; w * h];
    for y in 0..h {
        let wy = mxy - (y as f64 - pad_px as f64) * s;
        for x in 0..w {
            let wx = mnx + (x as f64 - pad_px as f64) * s;
            let p = Pt { x: wx, y: wy };
            if point_in_poly(p, &g.outer_mm) {
                let mut in_hole = false;
                for (hc, r) in &g.holes_mm {
                    if (wx - hc.x).hypot(wy - hc.y) <= *r {
                        in_hole = true;
                        break;
                    }
                }
                if !in_hole {
                    gray[y * w + x] = fg;
                }
            }
        }
    }
    (gray, w, h, mnx, mxy)
}

fn encode_pgm_p5(gray: &[u8], w: usize, h: usize) -> Vec<u8> {
    let hdr = format!("P5\n{w} {h}\n255\n");
    let mut out = Vec::with_capacity(hdr.len() + gray.len());
    out.extend_from_slice(hdr.as_bytes());
    out.extend_from_slice(gray);
    out
}

/// Tiny deterministic baseline JPEG writer (grayscale SOF0, optional EXIF Orientation APP1).
#[allow(clippy::needless_range_loop)]
fn encode_minimal_jpeg_gray(gray: &[u8], w: usize, h: usize, exif_orientation: u16) -> Vec<u8> {
    const ZIGZAG: [usize; 64] = [
        0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27,
        20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51,
        58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
    ];
    // Simple high-quality flat quantization table (values >= 4 prevent ringing).
    let qtab: [u8; 64] = [
        4, 4, 4, 4, 4, 6, 8, 10, 4, 4, 4, 4, 6, 8, 10, 12, 4, 4, 4, 6, 8, 10, 12, 14, 4, 4, 6, 8,
        10, 12, 14, 16, 4, 6, 8, 10, 12, 14, 16, 18, 6, 8, 10, 12, 14, 16, 18, 20, 8, 10, 12, 14,
        16, 18, 20, 22, 10, 12, 14, 16, 18, 20, 22, 24,
    ];
    // Standard Annex K luminance DC & AC Huffman tables
    let dc_bits: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
    let dc_vals: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
    let ac_bits: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 125];
    let ac_vals: [u8; 162] = [
        0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61,
        0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52,
        0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25,
        0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45,
        0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64,
        0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83,
        0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99,
        0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6,
        0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3,
        0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8,
        0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ];

    fn build_codes(bits: &[u8; 16], vals: &[u8]) -> [(u16, u8); 256] {
        let mut table = [(0u16, 0u8); 256];
        let mut code = 0u16;
        let mut idx = 0usize;
        for (len_m1, &cnt) in bits.iter().enumerate() {
            let blen = (len_m1 + 1) as u8;
            for _ in 0..cnt {
                table[vals[idx] as usize] = (code, blen);
                code += 1;
                idx += 1;
            }
            code <<= 1;
        }
        table
    }

    let dc_lut = build_codes(&dc_bits, &dc_vals);
    let ac_lut = build_codes(&ac_bits, &ac_vals);

    let mut out = Vec::with_capacity(w * h / 2 + 1024);
    out.extend_from_slice(&[0xFF, 0xD8]); // SOI

    if exif_orientation > 1 {
        // Minimal little-endian TIFF EXIF APP1 block with Orientation tag (0x0112)
        let mut app1 = Vec::new();
        app1.extend_from_slice(b"Exif\0\0");
        app1.extend_from_slice(b"II");
        app1.extend_from_slice(&42u16.to_le_bytes());
        app1.extend_from_slice(&8u32.to_le_bytes());
        app1.extend_from_slice(&1u16.to_le_bytes()); // 1 IFD entry
        app1.extend_from_slice(&0x0112u16.to_le_bytes()); // Orientation
        app1.extend_from_slice(&3u16.to_le_bytes()); // SHORT
        app1.extend_from_slice(&1u32.to_le_bytes()); // count=1
        app1.extend_from_slice(&exif_orientation.to_le_bytes());
        app1.extend_from_slice(&0u16.to_le_bytes()); // pad
        app1.extend_from_slice(&0u32.to_le_bytes()); // next IFD = 0
        let seg_len = (app1.len() + 2) as u16;
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&seg_len.to_be_bytes());
        out.extend_from_slice(&app1);
    }

    // DQT
    out.extend_from_slice(&[0xFF, 0xDB, 0x00, 67, 0x00]);
    out.extend_from_slice(&qtab);

    // SOF0 (8-bit grayscale, 1 component)
    out.extend_from_slice(&[0xFF, 0xC0, 0x00, 11, 8]);
    out.extend_from_slice(&(h as u16).to_be_bytes());
    out.extend_from_slice(&(w as u16).to_be_bytes());
    out.extend_from_slice(&[1, 1, 0x11, 0]);

    // DHT DC
    out.extend_from_slice(&[0xFF, 0xC4, 0x00, (19 + dc_vals.len()) as u8, 0x00]);
    out.extend_from_slice(&dc_bits);
    out.extend_from_slice(&dc_vals);

    // DHT AC
    let ac_len = (19 + ac_vals.len()) as u16;
    out.extend_from_slice(&[0xFF, 0xC4]);
    out.extend_from_slice(&ac_len.to_be_bytes());
    out.push(0x10);
    out.extend_from_slice(&ac_bits);
    out.extend_from_slice(&ac_vals);

    // SOS
    out.extend_from_slice(&[0xFF, 0xDA, 0x00, 8, 1, 1, 0x00, 0, 63, 0]);

    struct Bw {
        acc: u32,
        nbits: u8,
    }
    impl Bw {
        fn put(&mut self, out: &mut Vec<u8>, bits: u16, count: u8) {
            self.acc = (self.acc << count) | (bits as u32 & ((1u32 << count) - 1));
            self.nbits += count;
            while self.nbits >= 8 {
                self.nbits -= 8;
                let byte = ((self.acc >> self.nbits) & 0xFF) as u8;
                out.push(byte);
                if byte == 0xFF {
                    out.push(0x00);
                }
            }
        }
        fn flush(&mut self, out: &mut Vec<u8>) {
            if self.nbits > 0 {
                let pad = 8 - self.nbits;
                self.put(out, (1u16 << pad) - 1, pad);
            }
        }
    }

    let mut bw = Bw { acc: 0, nbits: 0 };

    let encode_amp = |v: i32| -> (u8, u16) {
        if v == 0 {
            return (0, 0);
        }
        let abs = v.unsigned_abs();
        let cat = 32 - abs.leading_zeros() as u8;
        let bits = if v > 0 {
            v as u16
        } else {
            ((1u32 << cat) - 1 - abs) as u16
        };
        (cat, bits)
    };

    // Precompute cosine table for 8x8 DCT
    let mut cos_t = [[0.0f64; 8]; 8];
    for k in 0..8 {
        for n in 0..8 {
            cos_t[k][n] = ((2 * n + 1) as f64 * k as f64 * std::f64::consts::PI / 16.0).cos();
        }
    }

    let bw_blocks = w.div_ceil(8);
    let bh_blocks = h.div_ceil(8);
    let mut prev_dc = 0i32;

    for by in 0..bh_blocks {
        for bx in 0..bw_blocks {
            let mut block = [0.0f64; 64];
            for y in 0..8 {
                let sy = (by * 8 + y).min(h - 1);
                for x in 0..8 {
                    let sx = (bx * 8 + x).min(w - 1);
                    block[y * 8 + x] = gray[sy * w + sx] as f64 - 128.0;
                }
            }
            // Separable 2D DCT
            let mut tmp = [0.0f64; 64];
            for y in 0..8 {
                for u in 0..8 {
                    let cu = if u == 0 {
                        std::f64::consts::FRAC_1_SQRT_2
                    } else {
                        1.0
                    };
                    let mut sum = 0.0;
                    for x in 0..8 {
                        sum += block[y * 8 + x] * cos_t[u][x];
                    }
                    tmp[y * 8 + u] = 0.5 * cu * sum;
                }
            }
            let mut qcoeff = [0i32; 64];
            for v in 0..8 {
                let cv = if v == 0 {
                    std::f64::consts::FRAC_1_SQRT_2
                } else {
                    1.0
                };
                for u in 0..8 {
                    let mut sum = 0.0;
                    for y in 0..8 {
                        sum += tmp[y * 8 + u] * cos_t[v][y];
                    }
                    let coeff = 0.5 * cv * sum;
                    let zz_idx = v * 8 + u;
                    let zi = ZIGZAG.iter().position(|&z| z == zz_idx).unwrap();
                    qcoeff[zi] = (coeff / qtab[zi] as f64).round() as i32;
                }
            }

            let dc_diff = qcoeff[0] - prev_dc;
            prev_dc = qcoeff[0];
            let (cat, bits) = encode_amp(dc_diff);
            let (hc, hl) = dc_lut[cat as usize];
            bw.put(&mut out, hc, hl);
            if cat > 0 {
                bw.put(&mut out, bits, cat);
            }

            let mut zero_run = 0u8;
            for &ac in &qcoeff[1..] {
                if ac == 0 {
                    zero_run += 1;
                } else {
                    while zero_run >= 16 {
                        let (zc, zl) = ac_lut[0xF0];
                        bw.put(&mut out, zc, zl);
                        zero_run -= 16;
                    }
                    let (acat, abits) = encode_amp(ac);
                    let sym = ((zero_run << 4) | acat) as usize;
                    let (hc, hl) = ac_lut[sym];
                    bw.put(&mut out, hc, hl);
                    bw.put(&mut out, abits, acat);
                    zero_run = 0;
                }
            }
            if zero_run > 0 {
                let (eobc, eobl) = ac_lut[0x00];
                bw.put(&mut out, eobc, eobl);
            }
        }
    }
    bw.flush(&mut out);
    out.extend_from_slice(&[0xFF, 0xD9]); // EOI
    out
}

fn box_blur_3x3(gray: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = gray.to_vec();
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let mut sum = 0u32;
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    sum += gray[(y as isize + dy) as usize * w + (x as isize + dx) as usize] as u32;
                }
            }
            out[y * w + x] = (sum / 9) as u8;
        }
    }
    out
}

fn add_surface_noise(gray: &[u8], w: usize, h: usize, amp: i32) -> Vec<u8> {
    let mut seed = 0x51A7_C0DEu64;
    let mut out = vec![0u8; w * h];
    for i in 0..w * h {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let r = ((seed >> 33) as i32 % (2 * amp + 1)) - amp;
        out[i] = (gray[i] as i32 + r).clamp(0, 255) as u8;
    }
    out
}

fn warp_inverse(
    gray: &[u8],
    w: usize,
    h: usize,
    map_dst_to_src: impl Fn(f64, f64) -> (f64, f64),
    bg: u8,
) -> Vec<u8> {
    let mut out = vec![bg; w * h];
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = map_dst_to_src(x as f64 + 0.5, y as f64 + 0.5);
            let ix = sx.floor() as isize;
            let iy = sy.floor() as isize;
            if ix >= 0 && iy >= 0 && (ix as usize) < w && (iy as usize) < h {
                out[y * w + x] = gray[iy as usize * w + ix as usize];
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn run_single_check(
    out_dir: &Path,
    case_name: &str,
    desc: &str,
    bytes: &[u8],
    file_ext: &str,
    expect_w_mm: f64,
    expect_h_mm: f64,
    min_holes: usize,
    tol_mm: f64,
    transform: Option<scancad_pattern_core::CaptureTransform>,
    opts: &DigitizeOptions,
) -> bool {
    let img_path = out_dir.join(format!("{case_name}.{file_ext}"));
    let _ = fs::write(&img_path, bytes);

    let res = match digitize_image_bytes(
        format!("corpus_{case_name}"),
        case_name,
        bytes,
        &format!("{case_name}.{file_ext}"),
        transform,
        opts,
    ) {
        Ok(r) => r,
        Err(e) => {
            println!("FAIL | {case_name:<24} | digitize error: {e}");
            return false;
        }
    };

    let mut project = res.project;
    // Save/reopen round-trip verification
    let proj_dir = out_dir.join(format!("{case_name}_proj"));
    let dirs = ProjectDirs::from_root(&proj_dir);
    let save_ok = dirs.save_project_json(&project).is_ok();
    let reloaded = dirs.load_project_json().ok();
    let roundtrip_ok = save_ok
        && reloaded
            .as_ref()
            .is_some_and(|p| p.pieces.len() == project.pieces.len());

    // Simulate operator edit & confirmation before DXF audit
    if let Some(p0) = project.pieces.first_mut() {
        p0.review_state = FeatureStatus::Confirmed;
        p0.evidence = EvidenceSource::Manual;
    }
    let _ = serialize_project_full(&project);

    let aama = export_draft_dxf(&project, DxfDialect::Aama).expect("AAMA export");
    let astm = export_draft_dxf(&project, DxfDialect::Astm).expect("ASTM export");
    let _ = fs::write(
        out_dir.join(format!("{case_name}_aama.dxf")),
        &aama.dxf_ascii,
    );
    let _ = fs::write(
        out_dir.join(format!("{case_name}_astm.dxf")),
        &astm.dxf_ascii,
    );

    let aama_audit = audit_dxf_ascii(&aama.dxf_ascii, Some(DxfDialect::Aama));
    let astm_audit = audit_dxf_ascii(&astm.dxf_ascii, Some(DxfDialect::Astm));

    let (got_w, got_h) = if let Some(p0) = project.pieces.first() {
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for pt in &p0.raw_contour {
            min_x = min_x.min(pt.x);
            min_y = min_y.min(pt.y);
            max_x = max_x.max(pt.x);
            max_y = max_y.max(pt.y);
        }
        (max_x - min_x, max_y - min_y)
    } else {
        (0.0, 0.0)
    };
    let holes = project.pieces.first().map(|p| p.holes.len()).unwrap_or(0);
    let dw = (got_w - expect_w_mm).abs();
    let dh = (got_h - expect_h_mm).abs();
    let ok = project.pieces.len() == 1
        && holes >= min_holes
        && dw <= tol_mm
        && dh <= tol_mm
        && roundtrip_ok
        && aama_audit.valid
        && astm_audit.valid;

    println!(
        "{} | {case_name:<24} | pieces={} holes={}/{min_holes} dw={dw:.2}mm dh={dh:.2}mm aama={} astm={} | {desc}",
        if ok { "PASS" } else { "FAIL" },
        project.pieces.len(),
        holes,
        aama_audit.valid,
        astm_audit.valid,
    );
    ok
}

fn run_corpus(out_dir: &Path) -> bool {
    fs::create_dir_all(out_dir).expect("create corpus dir");
    let garments = build_garment_corpus();
    let mut passed = 0usize;
    let total = 14usize;

    // Track 2A: 7 clean realistic garment patterns (PGM)
    for g in &garments {
        let (gray, w, h, _, _) = render_garment_gray(g, 36);
        let (mnx, mny, mxx, mxy) = poly_bounds(&g.outer_mm);
        let opts = DigitizeOptions {
            auto_polarity: true,
            apply_illumination_norm: true,
            fallback_mm_per_px: g.scale_mm_per_px,
            extraction: scancad_vision::ExtractionConfig {
                min_piece_area_px: 800,
                min_hole_area_px: 60,
                ..Default::default()
            },
            ..Default::default()
        };
        let pgm = encode_pgm_p5(&gray, w, h);
        if run_single_check(
            out_dir,
            g.name,
            g.desc,
            &pgm,
            "pgm",
            mxx - mnx,
            mxy - mny,
            g.min_holes_expected,
            3.0,
            None,
            &opts,
        ) {
            passed += 1;
        }
    }

    // Track 2B: 7 varied capture-condition stress tests
    let bf = &garments[0]; // bodice_front
    let (bf_mnx, bf_mny, bf_mxx, bf_mxy) = poly_bounds(&bf.outer_mm);
    let bf_w_mm = bf_mxx - bf_mnx;
    let bf_h_mm = bf_mxy - bf_mny;
    let base_opts = DigitizeOptions {
        auto_polarity: true,
        apply_illumination_norm: true,
        fallback_mm_per_px: 1.0,
        extraction: scancad_vision::ExtractionConfig {
            min_piece_area_px: 800,
            min_hole_area_px: 60,
            ..Default::default()
        },
        ..Default::default()
    };

    // 8. Dark mat + light paper (`auto_polarity`)
    let mut bf_light = GarmentTruth {
        name: "cond_dark_mat",
        outer_mm: bf.outer_mm.clone(),
        holes_mm: bf.holes_mm.clone(),
        min_holes_expected: 1,
        scale_mm_per_px: 1.0,
        dark_piece_on_light: false,
        desc: "Light paper on dark cutting mat (auto_polarity)",
    };
    let (g_dm, w, h, _, _) = render_garment_gray(&bf_light, 36);
    if run_single_check(
        out_dir,
        bf_light.name,
        bf_light.desc,
        &encode_pgm_p5(&g_dm, w, h),
        "pgm",
        bf_w_mm,
        bf_h_mm,
        1,
        3.0,
        None,
        &base_opts,
    ) {
        passed += 1;
    }
    bf_light.dark_piece_on_light = true;

    // 9. Uneven illumination gradient ramp
    let (mut g_ramp, w, h, _, _) = render_garment_gray(bf, 36);
    for y in 0..h {
        for x in 0..w {
            let shade = 0.55 + 0.45 * (x as f64 / w as f64);
            let idx = y * w + x;
            g_ramp[idx] = (g_ramp[idx] as f64 * shade).round().clamp(0.0, 255.0) as u8;
        }
    }
    if run_single_check(
        out_dir,
        "cond_shadow_ramp",
        "45% horizontal shadow illumination gradient",
        &encode_pgm_p5(&g_ramp, w, h),
        "pgm",
        bf_w_mm,
        bf_h_mm,
        1,
        3.0,
        None,
        &base_opts,
    ) {
        passed += 1;
    }

    // 10. Mild 3x3 defocus blur
    let (g_clean, w, h, _, _) = render_garment_gray(bf, 36);
    let g_blur = box_blur_3x3(&g_clean, w, h);
    if run_single_check(
        out_dir,
        "cond_blur_3x3",
        "Mild 3x3 defocus blur",
        &encode_pgm_p5(&g_blur, w, h),
        "pgm",
        bf_w_mm,
        bf_h_mm,
        1,
        3.5,
        None,
        &base_opts,
    ) {
        passed += 1;
    }

    // 11. Textured surface noise (+/- 18 gray levels)
    let g_noise = add_surface_noise(&g_clean, w, h, 18);
    if run_single_check(
        out_dir,
        "cond_noise_tex",
        "Textured table surface noise (+/-18 luma)",
        &encode_pgm_p5(&g_noise, w, h),
        "pgm",
        bf_w_mm,
        bf_h_mm,
        1,
        3.5,
        None,
        &base_opts,
    ) {
        passed += 1;
    }

    // 12. Perspective keystone warp + 4-corner homography recovery
    let src_corners = [
        PixelPoint { x: 20.0, y: 20.0 },
        PixelPoint {
            x: w as f64 - 20.0,
            y: 20.0,
        },
        PixelPoint {
            x: w as f64 - 20.0,
            y: h as f64 - 20.0,
        },
        PixelPoint {
            x: 20.0,
            y: h as f64 - 20.0,
        },
    ];
    let dst_corners = [
        PixelPoint { x: 32.0, y: 28.0 },
        PixelPoint {
            x: w as f64 - 36.0,
            y: 18.0,
        },
        PixelPoint {
            x: w as f64 - 16.0,
            y: h as f64 - 24.0,
        },
        PixelPoint {
            x: 18.0,
            y: h as f64 - 18.0,
        },
    ];
    let world_corners: Vec<(PixelPoint, WorldPointMm)> = dst_corners
        .iter()
        .zip(src_corners.iter())
        .map(|(&dp, &sp)| {
            (
                dp,
                WorldPointMm {
                    x: sp.x,
                    y: h as f64 - sp.y,
                },
            )
        })
        .collect();
    let tr_fwd = solve_homography_least_squares("h_fwd", None, &world_corners, &[]);
    let h_fwd = tr_fwd.homography_pixel_to_world.expect("homography");
    // Build inverse warp (src_px -> dst_px) via direct least-squares mapping dst_px -> src_px
    let inv_pairs: Vec<(PixelPoint, WorldPointMm)> = dst_corners
        .iter()
        .zip(src_corners.iter())
        .map(|(&dp, &sp)| (dp, WorldPointMm { x: sp.x, y: sp.y }))
        .collect();
    let tr_inv = solve_homography_least_squares("h_inv", None, &inv_pairs, &[]);
    let h_inv = tr_inv.homography_pixel_to_world.expect("inv homography");
    let g_persp = warp_inverse(
        &g_clean,
        w,
        h,
        |dx, dy| {
            let p = apply_homography(&h_inv, PixelPoint { x: dx, y: dy })
                .unwrap_or(WorldPointMm { x: -1.0, y: -1.0 });
            (p.x, p.y)
        },
        232,
    );
    let _ = h_fwd;
    if run_single_check(
        out_dir,
        "cond_perspective",
        "Perspective keystone + 4-pt homography solve",
        &encode_pgm_p5(&g_persp, w, h),
        "pgm",
        bf_w_mm,
        bf_h_mm,
        1,
        5.0,
        Some(tr_fwd),
        &base_opts,
    ) {
        passed += 1;
    }

    // 13. EXIF Orientation 6 JPEG (rotate 90° CW phone capture)
    let rot_w = h;
    let rot_h = w;
    let mut g_rot = vec![232u8; rot_w * rot_h];
    // Store rotated CCW so EXIF Orientation=6 (90° CW) restores upright orientation.
    for y in 0..h {
        for x in 0..w {
            let rx = y;
            let ry = w - 1 - x;
            g_rot[ry * rot_w + rx] = g_clean[y * w + x];
        }
    }
    let jpg_exif6 = encode_minimal_jpeg_gray(&g_rot, rot_w, rot_h, 6);
    if run_single_check(
        out_dir,
        "cond_exif6_jpeg",
        "JPEG with EXIF orientation 6 auto-normalization",
        &jpg_exif6,
        "jpg",
        bf_w_mm,
        bf_h_mm,
        1,
        3.5,
        None,
        &base_opts,
    ) {
        passed += 1;
    }

    // 14. Mild radial barrel distortion (k1 = -0.06)
    let cx = w as f64 * 0.5;
    let cy = h as f64 * 0.5;
    let rn = cx.hypot(cy);
    let g_barrel = warp_inverse(
        &g_clean,
        w,
        h,
        |dx, dy| {
            let nx = (dx - cx) / rn;
            let ny = (dy - cy) / rn;
            let r2 = nx * nx + ny * ny;
            let k = 1.0 - 0.06 * r2;
            (cx + nx * rn / k, cy + ny * rn / k)
        },
        232,
    );
    if run_single_check(
        out_dir,
        "cond_barrel_dist",
        "Radial barrel distortion (k1=-0.06)",
        &encode_pgm_p5(&g_barrel, w, h),
        "pgm",
        bf_w_mm,
        bf_h_mm,
        1,
        12.0,
        None,
        &base_opts,
    ) {
        passed += 1;
    }

    println!("=== CORPUS SUMMARY: {passed}/{total} PASSED ===");
    passed == total
}

fn read_vm_hwm_kib() -> u64 {
    if let Ok(text) = fs::read_to_string("/proc/self/status") {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    if let Ok(v) = tok.parse::<u64>() {
                        return v;
                    }
                }
            }
        }
    }
    0
}

fn read_vm_rss_kib() -> u64 {
    if let Ok(text) = fs::read_to_string("/proc/self/status") {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                if let Some(tok) = rest.split_whitespace().next() {
                    if let Ok(v) = tok.parse::<u64>() {
                        return v;
                    }
                }
            }
        }
    }
    0
}

fn make_synth_frame(w: usize, h: usize) -> Vec<u8> {
    let mut g = vec![230u8; w * h];
    let x0 = w / 5;
    let x1 = (w * 4) / 5;
    let y0 = h / 6;
    let y1 = (h * 5) / 6;
    let hx = w / 2;
    let hy = h / 2;
    let hr = (w.min(h) / 14).max(12);
    for y in y0..y1 {
        for x in x0..x1 {
            let dx = x as isize - hx as isize;
            let dy = y as isize - hy as isize;
            if (dx * dx + dy * dy) as usize > hr * hr {
                g[y * w + x] = 35;
            }
        }
    }
    encode_pgm_p5(&g, w, h)
}

fn run_bench(mode: &str) {
    let opts = DigitizeOptions {
        auto_polarity: true,
        apply_illumination_norm: true,
        fallback_mm_per_px: 0.25,
        extraction: scancad_vision::ExtractionConfig {
            min_piece_area_px: 4000,
            min_hole_area_px: 100,
            ..Default::default()
        },
        ..Default::default()
    };

    let (w, h, count) = match mode {
        "2mp" => (1600usize, 1250usize, 1usize),
        "8mp" => (3264usize, 2448usize, 1usize),
        "12mp" => (4000usize, 3000usize, 1usize),
        "batch" => (3264usize, 2448usize, 4usize),
        other => {
            eprintln!("Unknown --bench-res '{other}' (expected 2mp|8mp|12mp|batch)");
            std::process::exit(1);
        }
    };

    let pgm = make_synth_frame(w, h);
    let mut times_ms = Vec::with_capacity(count);
    let mut pieces_total = 0usize;
    for i in 0..count {
        let t0 = Instant::now();
        let decoded = decode_image_to_grayscale(&pgm).expect("decode ok");
        let res = digitize_grayscale_buffer(
            format!("bench_{i}"),
            "Bench",
            &decoded.gray,
            decoded.width as usize,
            decoded.height as usize,
            None,
            &opts,
        )
        .expect("digitize ok");
        let _dxf = export_draft_dxf(&res.project, DxfDialect::Aama).expect("dxf ok");
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        times_ms.push(elapsed_ms);
        pieces_total += res.project.pieces.len();
    }
    let avg_ms = times_ms.iter().sum::<f64>() / times_ms.len() as f64;
    let peak_mib = read_vm_hwm_kib() as f64 / 1024.0;
    let final_rss_mib = read_vm_rss_kib() as f64 / 1024.0;
    println!(
        "{{\"mode\":\"{mode}\",\"width\":{w},\"height\":{h},\"frames\":{count},\"avg_ms\":{avg_ms:.2},\"peak_rss_mib\":{peak_mib:.2},\"final_rss_mib\":{final_rss_mib:.2},\"pieces\":{pieces_total}}}"
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--bench-res") {
        let mode = args.get(pos + 1).map(|s| s.as_str()).unwrap_or("2mp");
        run_bench(mode);
        return;
    }
    let out_dir = args
        .iter()
        .position(|a| a == "--corpus")
        .and_then(|i| args.get(i + 1))
        .map(Path::new)
        .unwrap_or_else(|| Path::new("qa/garment_corpus/generated"));
    if !run_corpus(out_dir) {
        std::process::exit(1);
    }
}
