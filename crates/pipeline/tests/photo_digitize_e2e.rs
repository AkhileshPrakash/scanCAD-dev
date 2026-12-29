//! Deterministic end-to-end photograph digitization integration tests:
//! Real PNG (RGB 8-bit) and EXIF-rotated baseline JPEG -> bounded-memory decode ->
//! EXIF normalization -> planar homography calibration -> contour/hole/notch/grainline ->
//! lossless project.json round-trip -> AAMA/ASTM DXF export & QC loss report.
//!
//! All fixtures are strictly synthetic (zero personal/factory data). Measured errors
//! reflect synthetic discrete raster quantization only, NOT claimed factory accuracy.

use png::{BitDepth, ColorType, Encoder as PngEncoder};
use scancad_apparel_dxf::{
    audit_dxf_ascii, build_loss_report, export_draft_dxf, tessellate_contour_path, DxfDialect,
    DEFAULT_CHORD_TOLERANCE_MM,
};
use scancad_calibration::solve_homography_least_squares;
use scancad_geometry::bounding_box;
use scancad_pattern_core::{
    BoundaryRole, CalibrationStatus, CheckDistance, ExportLabel, FeatureStatus, PixelPoint,
    WorldPointMm,
};
use scancad_pipeline::{digitize_image_bytes, DigitizeOptions};
use scancad_project_store::{deserialize_project_full, serialize_project_full};

fn encode_rgb_png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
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

fn encode_baseline_gray_jpeg(
    width: u16,
    height: u16,
    gray: &[u8],
    exif_orientation: Option<u8>,
) -> Vec<u8> {
    assert_eq!(width % 8, 0);
    assert_eq!(height % 8, 0);
    let mut out = Vec::new();
    out.extend_from_slice(&[0xFF, 0xD8]);
    if let Some(orient) = exif_orientation {
        out.extend_from_slice(&[0xFF, 0xE1]);
        let mut payload = Vec::new();
        payload.extend_from_slice(b"Exif\0\0II");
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
    out.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x43, 0x00]);
    out.extend_from_slice(&[1u8; 64]);
    out.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x0B, 0x08]);
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&[0x01, 0x01, 0x11, 0x00]);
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
    let mut ac_counts = [0u8; 16];
    ac_counts[0] = 1;
    out.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x14, 0x10]);
    out.extend_from_slice(&ac_counts);
    out.push(0x00);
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
    for by in 0..(height / 8) as usize {
        for bx in 0..(width / 8) as usize {
            let mut sum = 0i32;
            for dy in 0..8 {
                for dx in 0..8 {
                    sum += i32::from(gray[(by * 8 + dy) * w + (bx * 8 + dx)]);
                }
            }
            let avg = (sum + 32) / 64;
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
            bw.write(0, 1);
        }
    }
    bw.flush();
    out.extend_from_slice(&bw.buf);
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

/// Builds a 240x180 synthetic panel photo (0.5 mm/px => 120x90 mm table):
/// - Dark garment panel: x in [20, 220), y in [20, 160)  => 100.0 x 70.0 mm
/// - Circular hole: center (120, 90), radius 12 px (6.0 mm)
/// - V-notch on top edge: center x=120, width 16 px (8.0 mm), depth 12 px (6.0 mm)
fn synthetic_panel_gray(w: usize, h: usize) -> Vec<u8> {
    let mut gray = vec![238u8; w * h];
    for y in 20..160 {
        for x in 20..220 {
            let dx = x as f64 - 120.0;
            let dy = y as f64 - 90.0;
            let in_hole = (dx * dx + dy * dy) <= 12.0 * 12.0;
            // V-notch opening downwards from y=20..32 centered at x=120
            let notch_dy = (y as i32) - 20;
            let in_notch =
                (0..12).contains(&notch_dy) && ((x as i32) - 120).abs() * 12 <= (12 - notch_dy) * 8;
            if !in_hole && !in_notch {
                // Dark navy/charcoal cloth tone
                gray[y * w + x] = 28;
            }
        }
    }
    gray
}

fn exact_half_mm_transform(
    oriented_w: f64,
    oriented_h: f64,
) -> scancad_pattern_core::CaptureTransform {
    // 2 px/mm (0.5 mm/px), right-handed Y up
    let pairs = [
        (
            PixelPoint { x: 0.0, y: 0.0 },
            WorldPointMm {
                x: 0.0,
                y: oriented_h * 0.5,
            },
        ),
        (
            PixelPoint {
                x: oriented_w,
                y: 0.0,
            },
            WorldPointMm {
                x: oriented_w * 0.5,
                y: oriented_h * 0.5,
            },
        ),
        (
            PixelPoint {
                x: oriented_w,
                y: oriented_h,
            },
            WorldPointMm {
                x: oriented_w * 0.5,
                y: 0.0,
            },
        ),
        (
            PixelPoint {
                x: 0.0,
                y: oriented_h,
            },
            WorldPointMm { x: 0.0, y: 0.0 },
        ),
    ];
    let held_out = [CheckDistance {
        id: "chk_1".to_string(),
        label: "synthetic_100mm_bar".to_string(),
        pixel_a: PixelPoint { x: 20.0, y: 10.0 },
        pixel_b: PixelPoint { x: 220.0, y: 10.0 },
        measured_mm: 100.0,
    }];
    solve_homography_least_squares("e2e_homog", Some("src_1".to_string()), &pairs, &held_out)
}

#[test]
fn e2e_calibrated_rgb_png_photo_to_dxf_and_json_roundtrip() {
    let w = 240usize;
    let h = 180usize;
    let gray = synthetic_panel_gray(w, h);
    let mut rgb = Vec::with_capacity(w * h * 3);
    for g in &gray {
        // Tint lightly blue-grey to verify RGB->BT.601 conversion
        rgb.push(g.saturating_sub(2));
        rgb.push(*g);
        rgb.push(g.saturating_add(4));
    }
    let png_bytes = encode_rgb_png(w as u32, h as u32, &rgb);
    let tr = exact_half_mm_transform(w as f64, h as f64);
    // Homography without ChArUco lens distortion profile honestly remains Provisional
    assert_eq!(tr.status, CalibrationStatus::Provisional);
    assert!(tr.max_fit_residual_mm.expect("fit residual") < 1e-6);
    assert!(tr.check_residuals[0].abs_error_mm < 1e-6);

    let opts = DigitizeOptions {
        apply_illumination_norm: false,
        curve_fit_tolerance_mm: 0.4,
        ..DigitizeOptions::default()
    };
    let res = digitize_image_bytes(
        "e2e_png",
        "Synthetic PNG Panel",
        &png_bytes,
        "/private/ignored/panel_rgb.png",
        Some(tr),
        &opts,
    )
    .expect("digitize png ok");

    // Verify source provenance never leaks absolute local path
    assert_eq!(res.project.sources.len(), 1);
    let src = &res.project.sources[0];
    assert_eq!(src.mime_type, "image/png");
    assert_eq!(src.relative_path, "originals/panel_rgb.png");
    assert_eq!(src.original_width_px, 240);
    assert_eq!(src.original_height_px, 180);
    assert_eq!(src.normalized_width_px, 240);
    assert_eq!(src.normalized_height_px, 180);
    assert_eq!(src.exif_orientation, 1);
    assert_eq!(src.sha256_hex.len(), 64);

    assert_eq!(res.project.pieces.len(), 1);
    let piece = &res.project.pieces[0];
    assert_eq!(piece.source_id.as_deref(), Some("src_1"));
    assert_eq!(piece.boundary_role, BoundaryRole::Unknown);
    assert_eq!(piece.review_state, FeatureStatus::Proposed);
    assert_eq!(piece.holes.len(), 1, "expected 1 circular hole");
    assert!(piece.grain_line.is_some(), "expected proposed grainline");
    assert_eq!(
        piece.grain_line.as_ref().expect("grain").status,
        FeatureStatus::Proposed
    );
    for n in &piece.notches {
        assert_eq!(n.status, FeatureStatus::Proposed);
    }

    // Measure actual bounding-box accuracy against ground truth 100.0 x 70.0 mm
    let cut_pts = tessellate_contour_path(&piece.cut_boundary, DEFAULT_CHORD_TOLERANCE_MM);
    let (minx, miny, maxx, maxy) = bounding_box(&cut_pts).expect("bbox");
    let got_w = maxx - minx;
    let got_h = maxy - miny;
    let err_w = (got_w - 100.0).abs();
    let err_h = (got_h - 70.0).abs();
    let fit = &res.curve_fit_reports[0];

    eprintln!(
        "E2E PNG: got={got_w:.3}x{got_h:.3}mm (truth 100.000x70.000mm), err=({err_w:.3},{err_h:.3})mm, fit_max={:.3}mm, fit_rms={:.3}mm, notches={}, holes={}",
        fit.max_error_mm,
        fit.rms_error_mm,
        piece.notches.len(),
        piece.holes.len()
    );
    // At 0.5 mm/px raster resolution, discrete pixel boundary centers sit within <= 1.5 mm
    assert!(err_w <= 1.5, "width error {err_w:.3}mm exceeded 1.5mm");
    assert!(err_h <= 1.5, "height error {err_h:.3}mm exceeded 1.5mm");
    assert!(
        fit.max_error_mm <= 0.6,
        "fit max error {:.3}mm too high",
        fit.max_error_mm
    );

    // Export both AAMA and ASTM DXF + QC loss report
    for dialect in [DxfDialect::Aama, DxfDialect::Astm] {
        let dxf = export_draft_dxf(&res.project, dialect).expect("dxf export");
        assert_eq!(dxf.report.export_label, ExportLabel::DraftUncalibrated);
        assert!(dxf.dxf_ascii.contains("SECTION"));
        assert!(dxf.dxf_ascii.contains("BLOCKS"));
        assert!(dxf.dxf_ascii.contains("ENTITIES"));
        assert!(dxf.dxf_ascii.contains("EOF"));
        assert!(!dxf.dxf_ascii.contains("NaN"));
        assert!(!dxf.dxf_ascii.contains("inf"));
        let loss = build_loss_report(&res.project, &dxf.report, &dxf.findings);
        assert_eq!(loss.piece_count, 1);
        let audit = audit_dxf_ascii(&dxf.dxf_ascii, Some(dialect));
        assert!(audit.valid, "{}: {:?}", dialect.as_str(), audit.errors);
        assert_eq!(audit.blocks.len(), 1);
        assert_eq!(audit.inserts.len(), 1);
    }

    // Verify lossless project.json round-trip keeps SourceImage intact
    let json = serialize_project_full(&res.project);
    let reloaded = deserialize_project_full(&json).expect("reload ok");
    assert_eq!(reloaded.sources.len(), 1);
    assert_eq!(reloaded.sources[0].sha256_hex, src.sha256_hex);
    assert_eq!(reloaded.pieces.len(), 1);
}

#[test]
fn e2e_exif_rotated_jpeg_photo_restores_orientation_and_exports_dxf() {
    // Store the 240x180 panel rotated 90° CCW so EXIF Orientation=6 (90° CW) restores it to 240x180.
    // Raw buffer is 184x240 (multiples of 8 for clean 8x8 DCT blocks).
    let raw_w = 184usize;
    let raw_h = 240usize;
    let mut raw_gray = vec![238u8; raw_w * raw_h];
    // Panel after 90° CW maps raw (x, y) -> out (raw_h - 1 - y, x) = (239 - y, x).
    // Place panel in out x in [24, 216) (width 192 px = 96 mm), y in [24, 160) (height 136 px = 68 mm),
    // hole at out center (120, 92) r=16 px.
    for y in 0..raw_h {
        for x in 0..raw_w {
            let ox = (raw_h - 1 - y) as i32;
            let oy = x as i32;
            if (24..216).contains(&ox) && (24..160).contains(&oy) {
                let dx = (ox - 120) as f64;
                let dy = (oy - 92) as f64;
                if dx * dx + dy * dy > 16.0 * 16.0 {
                    raw_gray[y * raw_w + x] = 24;
                }
            }
        }
    }
    let jpg_bytes = encode_baseline_gray_jpeg(raw_w as u16, raw_h as u16, &raw_gray, Some(6));
    let tr = exact_half_mm_transform(raw_h as f64, raw_w as f64);
    let opts = DigitizeOptions {
        apply_illumination_norm: false,
        curve_fit_tolerance_mm: 0.5,
        ..DigitizeOptions::default()
    };
    let res = digitize_image_bytes(
        "e2e_jpg",
        "Synthetic EXIF JPEG Panel",
        &jpg_bytes,
        "m20_capture_exif6.jpg",
        Some(tr),
        &opts,
    )
    .expect("digitize exif jpeg ok");

    let src = &res.project.sources[0];
    assert_eq!(src.mime_type, "image/jpeg");
    assert_eq!(src.exif_orientation, 6);
    assert_eq!((src.original_width_px, src.original_height_px), (184, 240));
    assert_eq!(
        (src.normalized_width_px, src.normalized_height_px),
        (240, 184)
    );
    assert_eq!(res.project.pieces.len(), 1);
    let piece = &res.project.pieces[0];
    assert_eq!(
        piece.holes.len(),
        1,
        "expected hole preserved across JPEG+EXIF"
    );

    let cut_pts = tessellate_contour_path(&piece.cut_boundary, DEFAULT_CHORD_TOLERANCE_MM);
    let (minx, miny, maxx, maxy) = bounding_box(&cut_pts).expect("bbox");
    let got_w = maxx - minx;
    let got_h = maxy - miny;
    let err_w = (got_w - 96.0).abs();
    let err_h = (got_h - 68.0).abs();
    eprintln!(
        "E2E JPEG EXIF-6: got={got_w:.3}x{got_h:.3}mm (truth 96.000x68.000mm), err=({err_w:.3},{err_h:.3})mm, fit_max={:.3}mm, fit_rms={:.3}mm",
        res.curve_fit_reports[0].max_error_mm,
        res.curve_fit_reports[0].rms_error_mm
    );
    // 8x8 DCT block-averaged JPEG adds up to ±4 px (±2.0 mm at 0.5 mm/px) quantization tolerance
    assert!(err_w <= 4.5, "JPEG width error {err_w:.3}mm exceeded 4.5mm");
    assert!(
        err_h <= 4.5,
        "JPEG height error {err_h:.3}mm exceeded 4.5mm"
    );

    let dxf = export_draft_dxf(&res.project, DxfDialect::Aama).expect("jpeg dxf export");
    assert_eq!(dxf.report.export_label, ExportLabel::DraftUncalibrated);
    assert!(dxf.dxf_ascii.contains("EOF"));
    let audit = audit_dxf_ascii(&dxf.dxf_ascii, Some(DxfDialect::Aama));
    assert!(audit.valid, "jpeg dxf audit errors: {:?}", audit.errors);
}

#[test]
fn rejects_corrupt_and_truncated_photos_cleanly() {
    let opts = DigitizeOptions::default();
    assert!(digitize_image_bytes("bad", "Bad", b"not an image", "bad.jpg", None, &opts).is_err());
    let png = encode_rgb_png(8, 8, &[128u8; 8 * 8 * 3]);
    assert!(digitize_image_bytes(
        "trunc",
        "Trunc",
        &png[..png.len() / 2],
        "t.png",
        None,
        &opts
    )
    .is_err());
}

#[test]
fn e2e_perspective_warped_four_fiducial_png_rectifies_and_audits_dxf() {
    use scancad_calibration::{apply_homography, solve_homography_from_four_fiducials};
    use scancad_pipeline::RoiRectPx;

    let board_w = 320.0_f64;
    let board_h = 220.0_f64;
    // Tilted keystone quad in a 360x260 RGB frame (simulates non-perpendicular camera tilt).
    let cam_pairs = [
        (
            PixelPoint { x: 56.0, y: 36.0 },
            WorldPointMm { x: 0.0, y: board_h },
        ),
        (
            PixelPoint { x: 304.0, y: 48.0 },
            WorldPointMm {
                x: board_w,
                y: board_h,
            },
        ),
        (
            PixelPoint { x: 332.0, y: 224.0 },
            WorldPointMm { x: board_w, y: 0.0 },
        ),
        (
            PixelPoint { x: 28.0, y: 212.0 },
            WorldPointMm { x: 0.0, y: 0.0 },
        ),
    ];
    let gt = solve_homography_least_squares("gt_warp", None, &cam_pairs, &[]);
    let h_p2w = gt.homography_pixel_to_world.expect("gt homography");

    let img_w = 360usize;
    let img_h = 260usize;
    let mut gray = vec![236u8; img_w * img_h];
    let corners = [
        (0.0, board_h),
        (board_w, board_h),
        (board_w, 0.0),
        (0.0, 0.0),
    ];

    for y in 0..img_h {
        for x in 0..img_w {
            let Some(wpt) = apply_homography(
                &h_p2w,
                PixelPoint {
                    x: x as f64 + 0.5,
                    y: y as f64 + 0.5,
                },
            ) else {
                continue;
            };
            // 16x16 mm dark corner fiducials centered on the four board corners
            let in_fiducial = corners
                .iter()
                .any(|&(cx, cy)| (wpt.x - cx).abs() <= 8.0 && (wpt.y - cy).abs() <= 8.0);
            // 120x80 mm dark garment panel at x in [100, 220], y in [70, 150] with r=12 mm hole
            let in_panel = wpt.x >= 100.0 && wpt.x <= 220.0 && wpt.y >= 70.0 && wpt.y <= 150.0;
            let dx = wpt.x - 160.0;
            let dy = wpt.y - 110.0;
            let in_hole = dx * dx + dy * dy <= 12.0 * 12.0;
            if in_fiducial {
                gray[y * img_w + x] = 20;
            } else if in_panel && !in_hole {
                gray[y * img_w + x] = 28;
            }
        }
    }

    let mut rgb = Vec::with_capacity(img_w * img_h * 3);
    for g in &gray {
        rgb.extend_from_slice(&[*g, *g, *g]);
    }
    let png_bytes = encode_rgb_png(img_w as u32, img_h as u32, &rgb);

    // Solve calibration strictly from the rendered image's 4 fiducial centroids (no ground truth leaked!)
    let tr = solve_homography_from_four_fiducials(
        "auto_warp_fid",
        Some("src_1".to_string()),
        &gray,
        img_w,
        img_h,
        board_w,
        board_h,
        70,
        40,
        1200,
        &[],
    )
    .expect("detect 4 warped fiducials");
    assert_eq!(tr.status, CalibrationStatus::Provisional);
    assert!(tr.max_fit_residual_mm.expect("fit res") < 1e-4);

    // Crop ROI strictly inside the fiducials to isolate the panel region
    let opts = DigitizeOptions {
        roi: Some(RoiRectPx {
            x: 80,
            y: 70,
            width: 210,
            height: 120,
        }),
        apply_illumination_norm: false,
        curve_fit_tolerance_mm: 0.5,
        ..DigitizeOptions::default()
    };
    let res = digitize_image_bytes(
        "e2e_warp",
        "Perspective Warped 4-Fiducial Board",
        &png_bytes,
        "warped_board.png",
        Some(tr),
        &opts,
    )
    .expect("digitize warped board ok");

    assert_eq!(res.project.pieces.len(), 1);
    let piece = &res.project.pieces[0];
    assert_eq!(piece.holes.len(), 1, "expected hole preserved under warp");

    let cut_pts = tessellate_contour_path(&piece.cut_boundary, DEFAULT_CHORD_TOLERANCE_MM);
    let (minx, miny, maxx, maxy) = bounding_box(&cut_pts).expect("bbox");
    let got_w = maxx - minx;
    let got_h = maxy - miny;
    let err_w = (got_w - 120.0).abs();
    let err_h = (got_h - 80.0).abs();
    eprintln!(
        "E2E WARPED 4-FIDUCIAL: got={got_w:.3}x{got_h:.3}mm (truth 120.000x80.000mm), err=({err_w:.3},{err_h:.3})mm, bounds=[{minx:.2},{miny:.2},{maxx:.2},{maxy:.2}]"
    );
    // Perspective tilt at ~1.2-1.4 mm/px discrete sampling: allow <= 2.5 mm synthetic raster error
    assert!(
        err_w <= 2.5,
        "warped width error {err_w:.3}mm exceeded 2.5mm"
    );
    assert!(
        err_h <= 2.5,
        "warped height error {err_h:.3}mm exceeded 2.5mm"
    );
    assert!((minx - 100.0).abs() <= 2.0);
    assert!((miny - 70.0).abs() <= 2.0);

    let dxf = export_draft_dxf(&res.project, DxfDialect::Aama).expect("warped dxf export");
    assert_eq!(dxf.report.export_label, ExportLabel::DraftUncalibrated);
    let audit = audit_dxf_ascii(&dxf.dxf_ascii, Some(DxfDialect::Aama));
    assert!(audit.valid, "warped dxf audit errors: {:?}", audit.errors);
}
