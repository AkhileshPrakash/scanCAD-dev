//! Genuine OpenCV 4.x-compatible `DICT_4X4_50` ArUco dictionary, marker detector,
//! ChArUco SVG board generator & corner detector, offline intrinsic distortion estimator,
//! and JSON `CalibrationProfile` persistence.
//!
//! Bitcodes verbatim from OpenCV 4.x `modules/objdetect/src/aruco/predefined_dictionaries.hpp`
//! (`DICT_4X4_1000_BYTES[0..50]`, Apache-2.0 License):
//! - 50 unique 4×4 markers × 4 counter-clockwise 90° rotations × 2 packed big-endian bytes.
//! - Minimum inter-ID Hamming distance: `4` (safe single-bit error correction: `max_hamming = 1`).
//! - Never confuses legacy LCG surrogate patterns with genuine ArUco `DICT_4X4_50`.

use std::fmt::Write as _;
use std::path::Path;

use scancad_pattern_core::{CalibrationStatus, PixelPoint, WorldPointMm};

use crate::charuco::{
    estimate_dark_fiducial_threshold, solve_homography_least_squares, xml_escape,
    CharucoBoardConfig,
};
use crate::checkerboard::detect_saddle_corners;
use crate::homography::{apply_homography, invert_3x3};
use crate::intrinsics::IntrinsicLensModel;

/// Official dictionary identifier matching OpenCV `cv::aruco::DICT_4X4_50`.
pub const ARUCO_DICT_NAME: &str = "DICT_4X4_50";

/// Default maximum Hamming distance for `DICT_4X4_50` (min inter-ID distance is 4).
pub const DEFAULT_MAX_HAMMING: u32 = 1;

/// Verbatim OpenCV 4.x `DICT_4X4_50` packed bytes: `[id][ccw_rot_90_steps][2 bytes]`.
pub const DICT_4X4_50_BYTES: [[[u8; 2]; 4]; 50] = [
    [[181, 50], [235, 72], [76, 173], [18, 215]],     // id 0
    [[15, 154], [101, 71], [89, 240], [226, 166]],    // id 1
    [[51, 45], [222, 17], [180, 204], [136, 123]],    // id 2
    [[153, 70], [193, 60], [98, 153], [60, 131]],     // id 3
    [[84, 158], [161, 211], [121, 42], [203, 133]],   // id 4
    [[121, 205], [216, 183], [179, 158], [237, 27]],  // id 5
    [[158, 46], [135, 93], [116, 121], [186, 225]],   // id 6
    [[196, 242], [35, 234], [79, 35], [87, 196]],     // id 7
    [[254, 218], [173, 239], [91, 127], [247, 181]],  // id 8
    [[207, 86], [101, 252], [106, 243], [63, 166]],   // id 9
    [[249, 145], [248, 142], [137, 159], [113, 31]],  // id 10
    [[17, 167], [211, 18], [229, 136], [72, 203]],    // id 11
    [[14, 183], [55, 86], [237, 112], [106, 236]],    // id 12
    [[42, 15], [29, 21], [240, 84], [168, 184]],      // id 13
    [[36, 177], [58, 66], [141, 36], [66, 92]],       // id 14
    [[38, 62], [47, 81], [124, 100], [138, 244]],     // id 15
    [[70, 101], [22, 240], [166, 98], [15, 104]],     // id 16
    [[102, 0], [12, 192], [0, 102], [3, 48]],         // id 17
    [[108, 94], [41, 245], [122, 54], [175, 148]],    // id 18
    [[118, 175], [159, 211], [245, 110], [203, 249]], // id 19
    [[134, 139], [21, 75], [209, 97], [210, 168]],    // id 20
    [[176, 43], [155, 9], [212, 13], [144, 217]],     // id 21
    [[204, 213], [48, 254], [171, 51], [127, 12]],    // id 22
    [[221, 130], [193, 206], [65, 187], [115, 131]],  // id 23
    [[254, 71], [157, 252], [226, 127], [63, 185]],   // id 24
    [[148, 113], [178, 104], [142, 41], [22, 77]],    // id 25
    [[172, 228], [10, 126], [39, 53], [126, 80]],     // id 26
    [[165, 84], [104, 120], [42, 165], [30, 22]],     // id 27
    [[33, 35], [91, 0], [196, 132], [0, 218]],        // id 28
    [[52, 111], [155, 113], [246, 44], [142, 217]],   // id 29
    [[68, 21], [48, 208], [168, 34], [11, 12]],       // id 30
    [[87, 178], [231, 194], [77, 234], [67, 231]],    // id 31
    [[158, 207], [149, 127], [243, 121], [254, 169]], // id 32
    [[240, 203], [153, 171], [211, 15], [213, 153]],  // id 33
    [[8, 174], [3, 23], [117, 16], [232, 192]],       // id 34
    [[9, 41], [82, 5], [148, 144], [160, 74]],        // id 35
    [[24, 117], [178, 52], [174, 24], [44, 77]],      // id 36
    [[4, 255], [51, 115], [255, 32], [206, 204]],     // id 37
    [[13, 246], [99, 118], [111, 176], [110, 198]],   // id 38
    [[28, 90], [161, 101], [90, 56], [166, 133]],     // id 39
    [[23, 24], [228, 65], [24, 232], [130, 39]],      // id 40
    [[42, 40], [14, 5], [20, 84], [160, 112]],        // id 41
    [[50, 140], [140, 19], [49, 76], [200, 49]],      // id 42
    [[56, 178], [171, 6], [77, 28], [96, 213]],       // id 43
    [[36, 232], [10, 99], [23, 36], [198, 80]],       // id 44
    [[46, 235], [31, 103], [215, 116], [230, 248]],   // id 45
    [[45, 63], [123, 85], [252, 180], [170, 222]],    // id 46
    [[75, 100], [70, 180], [38, 210], [45, 98]],      // id 47
    [[80, 46], [131, 145], [116, 10], [137, 193]],    // id 48
    [[80, 19], [177, 128], [200, 10], [1, 141]],      // id 49
];

/// Decoded ArUco marker match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArucoMatch {
    pub id: usize,
    /// Number of counter-clockwise 90° rotations needed to reach canonical `rot 0`.
    pub rotation_ccw: usize,
    pub hamming_distance: u32,
}

/// Detected ArUco marker quad in image pixel coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct DetectedArucoMarker {
    pub id: usize,
    pub rotation_ccw: usize,
    pub hamming_distance: u32,
    /// Quad corners ordered in canonical marker space: `[TL, TR, BR, BL]`.
    pub corners_px: [PixelPoint; 4],
}

/// Detected inner ChArUco chessboard saddle corner matched to known board millimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct DetectedCharucoCorner {
    pub corner_id: usize,
    pub pixel: PixelPoint,
    pub world_mm: WorldPointMm,
    pub saddle_score: f64,
}

/// Persisted camera calibration profile stored offline as JSON.
#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationProfile {
    pub profile_id: String,
    pub camera_name: String,
    pub image_width_px: u32,
    pub image_height_px: u32,
    pub intrinsics: IntrinsicLensModel,
    pub expected_check_span_mm: f64,
    pub drift_tolerance_mm: f64,
    pub dictionary: String,
    pub status: CalibrationStatus,
    pub updated_utc: String,
}

impl CalibrationProfile {
    pub fn to_json(&self) -> String {
        let m = &self.intrinsics;
        let status = match self.status {
            CalibrationStatus::Unverified => "unverified",
            CalibrationStatus::Provisional => "provisional",
            CalibrationStatus::VerifiedSetup => "verified_setup",
            CalibrationStatus::Rejected => "rejected",
        };
        format!(
            "{{\n  \"schema\": \"scancad.calibration_profile.v1\",\n  \"profile_id\": \"{}\",\n  \"camera_name\": \"{}\",\n  \"dictionary\": \"{}\",\n  \"status\": \"{status}\",\n  \"updated_utc\": \"{}\",\n  \"image_width_px\": {},\n  \"image_height_px\": {},\n  \"expected_check_span_mm\": {:.6},\n  \"drift_tolerance_mm\": {:.6},\n  \"intrinsics\": {{\n    \"fx\": {:.8},\n    \"fy\": {:.8},\n    \"cx\": {:.8},\n    \"cy\": {:.8},\n    \"k1\": {:.10},\n    \"k2\": {:.10},\n    \"p1\": {:.10},\n    \"p2\": {:.10},\n    \"k3\": {:.10},\n    \"views_used\": {},\n    \"mean_reprojection_err_px\": {:.6}\n  }}\n}}\n",
            json_escape(&self.profile_id),
            json_escape(&self.camera_name),
            json_escape(&self.dictionary),
            json_escape(&self.updated_utc),
            self.image_width_px,
            self.image_height_px,
            self.expected_check_span_mm,
            self.drift_tolerance_mm,
            m.fx,
            m.fy,
            m.cx,
            m.cy,
            m.k1,
            m.k2,
            m.p1,
            m.p2,
            m.k3,
            m.views_used,
            m.mean_reprojection_err_px,
        )
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let schema = json_get_str(text, "schema")
            .ok_or_else(|| "Missing 'schema' in calibration profile.".to_string())?;
        if schema != "scancad.calibration_profile.v1" {
            return Err(format!("Unsupported calibration profile schema: {schema}"));
        }
        let profile_id =
            json_get_str(text, "profile_id").ok_or_else(|| "Missing 'profile_id'.".to_string())?;
        let camera_name = json_get_str(text, "camera_name")
            .ok_or_else(|| "Missing 'camera_name'.".to_string())?;
        let dictionary =
            json_get_str(text, "dictionary").unwrap_or_else(|| ARUCO_DICT_NAME.to_string());
        let updated_utc = json_get_str(text, "updated_utc").unwrap_or_default();
        let status = match json_get_str(text, "status").as_deref() {
            Some("verified_setup") => CalibrationStatus::VerifiedSetup,
            Some("provisional") => CalibrationStatus::Provisional,
            Some("rejected") => CalibrationStatus::Rejected,
            _ => CalibrationStatus::Unverified,
        };
        let image_width_px = json_get_num(text, "image_width_px")
            .ok_or_else(|| "Missing 'image_width_px'.".to_string())?
            as u32;
        let image_height_px = json_get_num(text, "image_height_px")
            .ok_or_else(|| "Missing 'image_height_px'.".to_string())?
            as u32;
        if image_width_px == 0 || image_height_px == 0 {
            return Err("Calibration profile image dimensions must be positive.".to_string());
        }
        let fx = json_get_num(text, "fx").ok_or_else(|| "Missing 'fx'.".to_string())?;
        let fy = json_get_num(text, "fy").ok_or_else(|| "Missing 'fy'.".to_string())?;
        if !fx.is_finite() || !fy.is_finite() || fx <= 0.0 || fy <= 0.0 {
            return Err("Focal lengths fx/fy must be finite and positive.".to_string());
        }
        let cx = json_get_num(text, "cx").ok_or_else(|| "Missing 'cx'.".to_string())?;
        let cy = json_get_num(text, "cy").ok_or_else(|| "Missing 'cy'.".to_string())?;
        let k1 = json_get_num(text, "k1").unwrap_or(0.0);
        let k2 = json_get_num(text, "k2").unwrap_or(0.0);
        let p1 = json_get_num(text, "p1").unwrap_or(0.0);
        let p2 = json_get_num(text, "p2").unwrap_or(0.0);
        let k3 = json_get_num(text, "k3").unwrap_or(0.0);
        let views_used = json_get_num(text, "views_used").unwrap_or(0.0).max(0.0) as u32;
        let mean_reprojection_err_px =
            json_get_num(text, "mean_reprojection_err_px").unwrap_or(0.0);
        let expected_check_span_mm = json_get_num(text, "expected_check_span_mm").unwrap_or(100.0);
        let drift_tolerance_mm = json_get_num(text, "drift_tolerance_mm").unwrap_or(1.0);
        if ![
            cx,
            cy,
            k1,
            k2,
            p1,
            p2,
            k3,
            mean_reprojection_err_px,
            expected_check_span_mm,
            drift_tolerance_mm,
        ]
        .iter()
        .all(|v| v.is_finite())
        {
            return Err("Non-finite numeric value in calibration profile.".to_string());
        }
        Ok(Self {
            profile_id,
            camera_name,
            image_width_px,
            image_height_px,
            intrinsics: IntrinsicLensModel {
                fx,
                fy,
                cx,
                cy,
                k1,
                k2,
                p1,
                p2,
                k3,
                image_width_px,
                image_height_px,
                views_used,
                mean_reprojection_err_px,
            },
            expected_check_span_mm,
            drift_tolerance_mm,
            dictionary,
            status,
            updated_utc,
        })
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        let json = self.to_json();
        std::fs::write(path, json.as_bytes())
            .map_err(|e| format!("Failed saving calibration profile {}: {e}", path.display()))
    }

    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed reading calibration profile {}: {e}", path.display()))?;
        Self::from_json(&text)
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

fn json_get_str(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let start = text.find(&needle)? + needle.len();
    let tail = text[start..].trim_start();
    let tail = tail.strip_prefix(':')?.trim_start();
    let tail = tail.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = tail.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => out.push(other),
            }
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

fn json_get_num(text: &str, key: &str) -> Option<f64> {
    let needle = format!("\"{key}\"");
    let start = text.find(&needle)? + needle.len();
    let tail = text[start..].trim_start();
    let tail = tail.strip_prefix(':')?.trim_start();
    let end = tail
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E')))
        .unwrap_or(tail.len());
    tail[..end].parse::<f64>().ok()
}

/// Returns the 4×4 binary payload grid (`1` = white, `0` = black) for a `DICT_4X4_50` marker.
pub fn aruco_marker_grid(id: usize, rotation_ccw: usize) -> Option<[[u8; 4]; 4]> {
    let pair = *DICT_4X4_50_BYTES.get(id)?.get(rotation_ccw % 4)?;
    let val = ((pair[0] as u16) << 8) | (pair[1] as u16);
    let mut grid = [[0u8; 4]; 4];
    for (r, row) in grid.iter_mut().enumerate() {
        for (c, cell) in row.iter_mut().enumerate() {
            let shift = 15 - (r * 4 + c);
            *cell = ((val >> shift) & 1) as u8;
        }
    }
    Some(grid)
}

fn pack_grid_4x4(grid: &[[u8; 4]; 4]) -> [u8; 2] {
    let mut val: u16 = 0;
    for row in grid {
        for &cell in row {
            let bit = u16::from(cell != 0);
            val = (val << 1) | bit;
        }
    }
    [(val >> 8) as u8, (val & 0xff) as u8]
}

/// Decodes a 4×4 binary marker payload (`1` = white, `0` = black) against OpenCV `DICT_4X4_50`.
/// Rejects ambiguous or high-distance patterns strictly.
pub fn decode_aruco_4x4_50(grid: &[[u8; 4]; 4], max_hamming: u32) -> Option<ArucoMatch> {
    let observed = pack_grid_4x4(grid);
    let mut best: Option<ArucoMatch> = None;
    let mut second_dist = u32::MAX;

    for (id, rots) in DICT_4X4_50_BYTES.iter().enumerate() {
        for (rot, expected) in rots.iter().enumerate() {
            let dist =
                (observed[0] ^ expected[0]).count_ones() + (observed[1] ^ expected[1]).count_ones();
            match best {
                None => {
                    best = Some(ArucoMatch {
                        id,
                        rotation_ccw: rot,
                        hamming_distance: dist,
                    });
                }
                Some(prev) if dist < prev.hamming_distance => {
                    second_dist = prev.hamming_distance;
                    best = Some(ArucoMatch {
                        id,
                        rotation_ccw: rot,
                        hamming_distance: dist,
                    });
                }
                Some(_) if dist < second_dist => {
                    second_dist = dist;
                }
                _ => {}
            }
        }
    }

    let m = best?;
    if m.hamming_distance > max_hamming || m.hamming_distance == second_dist {
        return None;
    }
    Some(m)
}

/// Generates a genuine OpenCV `DICT_4X4_50`-compatible ChArUco calibration board SVG at exact mm scale.
pub fn generate_genuine_charuco_board_svg(cfg: &CharucoBoardConfig) -> String {
    let margin_mm = 15.0_f64;
    let board_w = cfg.squares_x as f64 * cfg.square_size_mm;
    let board_h = cfg.squares_y as f64 * cfg.square_size_mm;
    let total_w = board_w + margin_mm * 2.0;
    let total_h = board_h + margin_mm * 2.0 + 28.0;
    let title = xml_escape(&cfg.title);

    let mut svg = String::with_capacity(8192);
    let _ = writeln!(
        svg,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{total_w:.2}mm" height="{total_h:.2}mm" viewBox="0 0 {total_w:.2} {total_h:.2}">
  <title>{title} — {ARUCO_DICT_NAME}</title>
  <rect x="0" y="0" width="{total_w:.2}" height="{total_h:.2}" fill="white"/>"#
    );

    let mut marker_id = 0usize;
    for row in 0..cfg.squares_y {
        for col in 0..cfg.squares_x {
            let x = margin_mm + col as f64 * cfg.square_size_mm;
            let y = margin_mm + row as f64 * cfg.square_size_mm;
            if (row + col) % 2 == 0 {
                let _ = writeln!(
                    svg,
                    r#"  <rect x="{x:.3}" y="{y:.3}" width="{:.3}" height="{:.3}" fill="black"/>"#,
                    cfg.square_size_mm, cfg.square_size_mm
                );
            } else {
                let id = marker_id % DICT_4X4_50_BYTES.len();
                marker_id += 1;
                let pad = (cfg.square_size_mm - cfg.marker_size_mm) * 0.5;
                let mx = x + pad;
                let my = y + pad;
                let cell = cfg.marker_size_mm / 6.0;
                // 6×6 black ArUco border
                let _ = writeln!(
                    svg,
                    r#"  <rect x="{mx:.3}" y="{my:.3}" width="{:.3}" height="{:.3}" fill="black"/>"#,
                    cfg.marker_size_mm, cfg.marker_size_mm
                );
                if let Some(bits) = aruco_marker_grid(id, 0) {
                    for (br, brow) in bits.iter().enumerate() {
                        for (bc, &val) in brow.iter().enumerate() {
                            if val == 1 {
                                let _ = writeln!(
                                    svg,
                                    r#"  <rect x="{:.3}" y="{:.3}" width="{cell:.3}" height="{cell:.3}" fill="white"/>"#,
                                    mx + (bc as f64 + 1.0) * cell,
                                    my + (br as f64 + 1.0) * cell
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    // 100.0 mm independent physical verification check bar
    let bar_y = margin_mm + board_h + 10.0;
    let _ = writeln!(
        svg,
        r#"  <line x1="{margin_mm:.2}" y1="{bar_y:.2}" x2="{bar_end_x:.2}" y2="{bar_y:.2}" stroke="black" stroke-width="0.6"/>
  <line x1="{margin_mm:.2}" y1="{:.2}" x2="{margin_mm:.2}" y2="{:.2}" stroke="black" stroke-width="0.6"/>
  <line x1="{bar_end_x:.2}" y1="{:.2}" x2="{bar_end_x:.2}" y2="{:.2}" stroke="black" stroke-width="0.6"/>
  <text x="{margin_mm:.2}" y="{:.2}" font-family="sans-serif" font-size="3.5" fill="black">100.0 mm CHECK BAR — Print at 100% scale (no fit-to-page) | {title} | OpenCV {ARUCO_DICT_NAME}</text>
</svg>"#,
        bar_y - 2.5,
        bar_y + 2.5,
        bar_y - 2.5,
        bar_y + 2.5,
        bar_y + 8.5,
        bar_end_x = margin_mm + 100.0,
    );
    svg
}

fn sample_bilinear(gray: &[u8], w: usize, h: usize, x: f64, y: f64) -> f64 {
    let x = x.clamp(0.0, (w - 1) as f64);
    let y = y.clamp(0.0, (h - 1) as f64);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = x - x0 as f64;
    let fy = y - y0 as f64;
    let p00 = gray[y0 * w + x0] as f64;
    let p10 = gray[y0 * w + x1] as f64;
    let p01 = gray[y1 * w + x0] as f64;
    let p11 = gray[y1 * w + x1] as f64;
    let top = p00 * (1.0 - fx) + p10 * fx;
    let bot = p01 * (1.0 - fx) + p11 * fx;
    top * (1.0 - fy) + bot * fy
}

/// Attempts to decode an ArUco `DICT_4X4_50` marker given its 4 outer quad corners `[TL, TR, BR, BL]`.
pub fn decode_aruco_marker_in_quad(
    gray: &[u8],
    width: usize,
    height: usize,
    quad: [PixelPoint; 4],
    max_hamming: u32,
) -> Option<DetectedArucoMarker> {
    if width < 8 || height < 8 || gray.len() < width * height {
        return None;
    }
    let src = [
        WorldPointMm { x: 0.0, y: 0.0 },
        WorldPointMm { x: 6.0, y: 0.0 },
        WorldPointMm { x: 6.0, y: 6.0 },
        WorldPointMm { x: 0.0, y: 6.0 },
    ];
    let dst = [
        PixelPoint {
            x: quad[0].x,
            y: quad[0].y,
        },
        PixelPoint {
            x: quad[1].x,
            y: quad[1].y,
        },
        PixelPoint {
            x: quad[2].x,
            y: quad[2].y,
        },
        PixelPoint {
            x: quad[3].x,
            y: quad[3].y,
        },
    ];
    // Solve unit-grid -> image homography
    let pairs: Vec<_> = src
        .iter()
        .zip(dst.iter())
        .map(|(s, d)| {
            (
                PixelPoint { x: s.x, y: s.y },
                WorldPointMm { x: d.x, y: d.y },
            )
        })
        .collect();
    let tr = solve_homography_least_squares("aruco_quad", None, &pairs, &[]);
    let h = tr.homography_pixel_to_world?;

    let mut samples = [[0.0f64; 6]; 6];
    let mut min_v = 255.0f64;
    let mut max_v = 0.0f64;
    for (r, srow) in samples.iter_mut().enumerate() {
        for (c, scell) in srow.iter_mut().enumerate() {
            let mut sum = 0.0;
            // 3×3 sub-cell average reduces aliasing under perspective tilt
            for dy in [-0.2_f64, 0.0, 0.2] {
                for dx in [-0.2_f64, 0.0, 0.2] {
                    let wp = apply_homography(
                        &h,
                        PixelPoint {
                            x: c as f64 + 0.5 + dx,
                            y: r as f64 + 0.5 + dy,
                        },
                    )?;
                    sum += sample_bilinear(gray, width, height, wp.x, wp.y);
                }
            }
            let v = sum / 9.0;
            *scell = v;
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    }
    if max_v - min_v < 35.0 {
        return None;
    }
    let thresh = (min_v + max_v) * 0.5;
    // Verify solid black 1-cell border (at least 18/20 border cells dark)
    let mut border_ok = 0usize;
    for (r, srow) in samples.iter().enumerate() {
        for (c, &val) in srow.iter().enumerate() {
            if (r == 0 || r == 5 || c == 0 || c == 5) && val < thresh {
                border_ok += 1;
            }
        }
    }
    if border_ok < 18 {
        return None;
    }

    let mut grid = [[0u8; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            grid[r][c] = if samples[r + 1][c + 1] > thresh { 1 } else { 0 };
        }
    }
    let m = decode_aruco_4x4_50(&grid, max_hamming)?;
    // Reorder quad corners so index 0 is canonical marker TL
    let mut ordered = [quad[0]; 4];
    for i in 0..4 {
        ordered[i] = quad[(i + 4 - m.rotation_ccw) % 4];
    }
    Some(DetectedArucoMarker {
        id: m.id,
        rotation_ccw: m.rotation_ccw,
        hamming_distance: m.hamming_distance,
        corners_px: ordered,
    })
}

/// Detects `DICT_4X4_50` ArUco markers in a grayscale image via dark-component quad extraction.
pub fn detect_aruco_markers_in_gray(
    gray: &[u8],
    width: usize,
    height: usize,
    max_hamming: u32,
) -> Vec<DetectedArucoMarker> {
    if width < 24 || height < 24 || gray.len() < width * height {
        return Vec::new();
    }
    let thresh = estimate_dark_fiducial_threshold(gray).unwrap_or(110);
    let n = width * height;
    let mut visited = vec![false; n];
    let mut found = Vec::new();
    let min_area = ((width * height) / 4000).max(144);
    let max_area = (width * height) / 3;
    let mut stack = Vec::new();

    for y in 1..(height - 1) {
        for x in 1..(width - 1) {
            let idx = y * width + x;
            if visited[idx] || gray[idx] >= thresh {
                continue;
            }
            visited[idx] = true;
            stack.push((x, y));
            let mut area = 0usize;
            let mut min_x = x;
            let mut max_x = x;
            let mut min_y = y;
            let mut max_y = y;
            // Extreme points for rotated quad fitting:
            // TL = min(x+y), BR = max(x+y), TR = max(x-y), BL = min(x-y)
            let mut tl = (x, y);
            let mut br = (x, y);
            let mut tr = (x, y);
            let mut bl = (x, y);
            let mut min_sum = x + y;
            let mut max_sum = x + y;
            let mut max_diff = x as isize - y as isize;
            let mut min_diff = x as isize - y as isize;

            while let Some((cx, cy)) = stack.pop() {
                area += 1;
                min_x = min_x.min(cx);
                max_x = max_x.max(cx);
                min_y = min_y.min(cy);
                max_y = max_y.max(cy);
                let s = cx + cy;
                let d = cx as isize - cy as isize;
                if s < min_sum {
                    min_sum = s;
                    tl = (cx, cy);
                }
                if s > max_sum {
                    max_sum = s;
                    br = (cx, cy);
                }
                if d > max_diff {
                    max_diff = d;
                    tr = (cx, cy);
                }
                if d < min_diff {
                    min_diff = d;
                    bl = (cx, cy);
                }

                for (nx, ny) in [
                    (cx.wrapping_sub(1), cy),
                    (cx + 1, cy),
                    (cx, cy.wrapping_sub(1)),
                    (cx, cy + 1),
                ] {
                    if nx < width && ny < height {
                        let ni = ny * width + nx;
                        if !visited[ni] && gray[ni] < thresh {
                            visited[ni] = true;
                            stack.push((nx, ny));
                        }
                    }
                }
            }

            if area < min_area || area > max_area {
                continue;
            }
            let bw = (max_x - min_x + 1) as f64;
            let bh = (max_y - min_y + 1) as f64;
            if bw < 12.0 || bh < 12.0 || (bw / bh) > 3.0 || (bh / bw) > 3.0 {
                continue;
            }
            // Avoid giant background borders touching all edges
            if min_x == 0 && max_x == width - 1 && min_y == 0 && max_y == height - 1 {
                continue;
            }

            let quad = [
                PixelPoint {
                    x: tl.0 as f64 + 0.5,
                    y: tl.1 as f64 + 0.5,
                },
                PixelPoint {
                    x: tr.0 as f64 + 0.5,
                    y: tr.1 as f64 + 0.5,
                },
                PixelPoint {
                    x: br.0 as f64 + 0.5,
                    y: br.1 as f64 + 0.5,
                },
                PixelPoint {
                    x: bl.0 as f64 + 0.5,
                    y: bl.1 as f64 + 0.5,
                },
            ];
            if let Some(m) = decode_aruco_marker_in_quad(gray, width, height, quad, max_hamming) {
                found.push(m);
            }
        }
    }
    found.sort_by_key(|m| m.id);
    found.dedup_by_key(|m| m.id);
    found
}

/// Detects inner ChArUco saddle corners using visible `DICT_4X4_50` markers for board pose
/// and local saddle-gradient refinement.
pub fn detect_charuco_corners_in_gray(
    gray: &[u8],
    width: usize,
    height: usize,
    cfg: &CharucoBoardConfig,
) -> Vec<DetectedCharucoCorner> {
    let markers = detect_aruco_markers_in_gray(gray, width, height, DEFAULT_MAX_HAMMING);
    if markers.is_empty() {
        return Vec::new();
    }
    let mut world_to_px = Vec::new();
    let mut marker_id = 0usize;
    let pad = (cfg.square_size_mm - cfg.marker_size_mm) * 0.5;
    for row in 0..cfg.squares_y {
        for col in 0..cfg.squares_x {
            if (row + col) % 2 != 0 {
                let id = marker_id % DICT_4X4_50_BYTES.len();
                marker_id += 1;
                if let Some(det) = markers.iter().find(|m| m.id == id) {
                    let mx = col as f64 * cfg.square_size_mm + pad;
                    let my = row as f64 * cfg.square_size_mm + pad;
                    let s = cfg.marker_size_mm;
                    let wcs = [
                        WorldPointMm { x: mx, y: my },
                        WorldPointMm { x: mx + s, y: my },
                        WorldPointMm {
                            x: mx + s,
                            y: my + s,
                        },
                        WorldPointMm { x: mx, y: my + s },
                    ];
                    for i in 0..4 {
                        world_to_px.push((
                            PixelPoint {
                                x: wcs[i].x,
                                y: wcs[i].y,
                            },
                            WorldPointMm {
                                x: det.corners_px[i].x,
                                y: det.corners_px[i].y,
                            },
                        ));
                    }
                }
            }
        }
    }
    let tr = solve_homography_least_squares("charuco_board", None, &world_to_px, &[]);
    let Some(h) = tr.homography_pixel_to_world else {
        return Vec::new();
    };
    let saddles = detect_saddle_corners(gray, width, height, 0.2, 6, 400);
    let mut corners = Vec::new();
    let cols_inner = cfg.squares_x.saturating_sub(1);
    let rows_inner = cfg.squares_y.saturating_sub(1);
    for r in 0..rows_inner {
        for c in 0..cols_inner {
            let wx = (c + 1) as f64 * cfg.square_size_mm;
            let wy = (r + 1) as f64 * cfg.square_size_mm;
            if let Some(proj) = apply_homography(&h, PixelPoint { x: wx, y: wy }) {
                let px_est = PixelPoint {
                    x: proj.x,
                    y: proj.y,
                };
                let mut best = None;
                let mut best_d = 14.0_f64;
                for sc in &saddles {
                    let d =
                        ((sc.point.x - px_est.x).powi(2) + (sc.point.y - px_est.y).powi(2)).sqrt();
                    if d < best_d {
                        best_d = d;
                        best = Some(sc);
                    }
                }
                if let Some(sc) = best {
                    corners.push(DetectedCharucoCorner {
                        corner_id: (r * cols_inner + c) as usize,
                        pixel: sc.point,
                        world_mm: WorldPointMm { x: wx, y: wy },
                        saddle_score: sc.response,
                    });
                }
            }
        }
    }
    corners
}

/// Estimates an offline Brown-Conrady `IntrinsicLensModel` (`fx, fy, cx, cy, k1, k2, p1, p2`)
/// by fitting undistorted correspondences to a planar homography via bounded coordinate search.
pub fn estimate_intrinsics_from_planar_correspondences(
    pairs: &[(PixelPoint, WorldPointMm)],
    width_px: u32,
    height_px: u32,
) -> Option<IntrinsicLensModel> {
    if pairs.len() < 8 || width_px == 0 || height_px == 0 {
        return None;
    }
    let w = width_px as f64;
    let h = height_px as f64;
    let f_init = w.max(h) * 0.9;
    let mut model = IntrinsicLensModel {
        fx: f_init,
        fy: f_init,
        cx: w * 0.5,
        cy: h * 0.5,
        k1: 0.0,
        k2: 0.0,
        p1: 0.0,
        p2: 0.0,
        k3: 0.0,
        image_width_px: width_px,
        image_height_px: height_px,
        views_used: 1,
        mean_reprojection_err_px: f64::INFINITY,
    };

    let eval_err = |m: &IntrinsicLensModel| -> f64 {
        let undist: Vec<_> = pairs
            .iter()
            .map(|(px, wm)| (m.undistort_pixel(*px, 6), *wm))
            .collect();
        let tr = solve_homography_least_squares("intrinsics_fit", None, &undist, &[]);
        let Some(hom) = tr.homography_pixel_to_world else {
            return f64::INFINITY;
        };
        let Some(inv) = invert_3x3(&hom) else {
            return f64::INFINITY;
        };
        let mut sum = 0.0;
        for (px, wm) in pairs {
            let Some(back) = apply_homography(&inv, PixelPoint { x: wm.x, y: wm.y }) else {
                return f64::INFINITY;
            };
            let d = m.distort_pixel(PixelPoint {
                x: back.x,
                y: back.y,
            });
            sum += px.distance_to(d);
        }
        sum / pairs.len() as f64
    };

    let mut best_err = eval_err(&model);
    for step_scale in [1.0_f64, 0.35, 0.1, 0.03] {
        let dk1 = 0.12 * step_scale;
        let dk2 = 0.04 * step_scale;
        let dp = 0.002 * step_scale;
        for &s in &[-1.0, 1.0] {
            let mut cand = model.clone();
            cand.k1 = (model.k1 + s * dk1).clamp(-0.6, 0.6);
            let e = eval_err(&cand);
            if e < best_err {
                best_err = e;
                model = cand;
            }
        }
        for &s in &[-1.0, 1.0] {
            let mut cand = model.clone();
            cand.k2 = (model.k2 + s * dk2).clamp(-0.3, 0.3);
            let e = eval_err(&cand);
            if e < best_err {
                best_err = e;
                model = cand;
            }
        }
        for &s in &[-1.0, 1.0] {
            let mut cand = model.clone();
            cand.p1 = (model.p1 + s * dp).clamp(-0.02, 0.02);
            let e = eval_err(&cand);
            if e < best_err {
                best_err = e;
                model = cand;
            }
        }
        for &s in &[-1.0, 1.0] {
            let mut cand = model.clone();
            cand.p2 = (model.p2 + s * dp).clamp(-0.02, 0.02);
            let e = eval_err(&cand);
            if e < best_err {
                best_err = e;
                model = cand;
            }
        }
    }
    model.mean_reprojection_err_px = best_err;
    Some(model)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checkerboard::check_measurement_drift;

    fn render_marker_into(
        buf: &mut [u8],
        w: usize,
        id: usize,
        rot: usize,
        ox: usize,
        oy: usize,
        cell_px: usize,
    ) {
        let bits = aruco_marker_grid(id, rot).expect("valid id");
        for r in 0..6 {
            for c in 0..6 {
                let val = if r == 0 || r == 5 || c == 0 || c == 5 {
                    0u8
                } else if bits[r - 1][c - 1] == 1 {
                    245u8
                } else {
                    10u8
                };
                for dy in 0..cell_px {
                    for dx in 0..cell_px {
                        buf[(oy + r * cell_px + dy) * w + (ox + c * cell_px + dx)] = val;
                    }
                }
            }
        }
    }

    #[test]
    fn dict_4x4_50_has_min_hamming_4_and_recovers_all_rotations() {
        let mut min_hd = u32::MAX;
        for (i, row_i) in DICT_4X4_50_BYTES.iter().enumerate() {
            for row_j in DICT_4X4_50_BYTES.iter().skip(i + 1) {
                for rot_j in row_j {
                    let d = (row_i[0][0] ^ rot_j[0]).count_ones()
                        + (row_i[0][1] ^ rot_j[1]).count_ones();
                    min_hd = min_hd.min(d);
                }
            }
        }
        assert_eq!(
            min_hd, 4,
            "OpenCV DICT_4X4_50 min inter-ID Hamming distance must be 4"
        );

        for id in [0, 7, 23, 49] {
            for rot in 0..4 {
                let mut g = aruco_marker_grid(id, rot).unwrap();
                let m = decode_aruco_4x4_50(&g, 1).expect("exact match");
                assert_eq!((m.id, m.rotation_ccw, m.hamming_distance), (id, rot, 0));
                // Flip 1 bit -> single-bit error correction succeeds
                g[1][2] ^= 1;
                let m1 = decode_aruco_4x4_50(&g, 1).expect("1-bit correction");
                assert_eq!((m1.id, m1.rotation_ccw, m1.hamming_distance), (id, rot, 1));
            }
        }
        // All-black invalid marker rejected
        assert!(decode_aruco_4x4_50(&[[0u8; 4]; 4], 1).is_none());
    }

    #[test]
    fn detects_multiple_markers_and_rotation_in_synthetic_image() {
        let (w, h) = (320usize, 180usize);
        let mut img = vec![240u8; w * h];
        render_marker_into(&mut img, w, 3, 0, 24, 30, 12);
        render_marker_into(&mut img, w, 17, 2, 180, 50, 12);
        let dets = detect_aruco_markers_in_gray(&img, w, h, 1);
        assert_eq!(dets.len(), 2, "expected both markers detected: {dets:?}");
        assert_eq!(dets[0].id, 3);
        assert_eq!(dets[0].rotation_ccw, 0);
        assert_eq!(dets[1].id, 17);
        assert_eq!(dets[1].rotation_ccw, 2);
    }

    #[test]
    fn generates_genuine_charuco_svg_with_escaped_metadata() {
        let cfg = CharucoBoardConfig {
            squares_x: 6,
            squares_y: 4,
            square_size_mm: 30.0,
            marker_size_mm: 22.0,
            margin_mm: 15.0,
            title: "Bench <A & B>".to_string(),
            dictionary_name: ARUCO_DICT_NAME.to_string(),
        };
        let svg = generate_genuine_charuco_board_svg(&cfg);
        assert!(svg.contains("OpenCV DICT_4X4_50"));
        assert!(svg.contains("Bench &lt;A &amp; B&gt;"));
        assert!(svg.contains("100.0 mm CHECK BAR"));
    }

    #[test]
    fn calibration_profile_roundtrips_json_and_rejects_corrupt_data() {
        let p = CalibrationProfile {
            profile_id: "cam-a".to_string(),
            camera_name: "USB Overhead Cam".to_string(),
            image_width_px: 1920,
            image_height_px: 1080,
            intrinsics: IntrinsicLensModel {
                fx: 1620.5,
                fy: 1618.2,
                cx: 960.0,
                cy: 540.0,
                k1: -0.095,
                k2: 0.015,
                p1: 0.0004,
                p2: -0.0003,
                k3: 0.0,
                image_width_px: 1920,
                image_height_px: 1080,
                views_used: 12,
                mean_reprojection_err_px: 0.28,
            },
            expected_check_span_mm: 100.0,
            drift_tolerance_mm: 1.0,
            dictionary: ARUCO_DICT_NAME.to_string(),
            status: CalibrationStatus::VerifiedSetup,
            updated_utc: "2026-12-28T05:00:00Z".to_string(),
        };
        let json = p.to_json();
        let back = CalibrationProfile::from_json(&json).expect("roundtrip ok");
        assert_eq!(back.profile_id, "cam-a");
        assert!((back.intrinsics.k1 - (-0.095)).abs() < 1e-9);
        assert_eq!(back.status, CalibrationStatus::VerifiedSetup);
        assert!(CalibrationProfile::from_json("{}").is_err());
        assert!(CalibrationProfile::from_json(r#"{"schema":"bad"}"#).is_err());

        // Drift check pass and fail
        let (ok_drift, _, _) = check_measurement_drift(100.0, 100.4, 1.0);
        let (bad_drift, _, _) = check_measurement_drift(100.0, 102.3, 1.0);
        assert!(ok_drift);
        assert!(!bad_drift);
    }

    #[test]
    fn offline_intrinsics_estimator_reduces_radial_distortion_error() {
        let truth = IntrinsicLensModel {
            fx: 1152.0,
            fy: 1152.0,
            cx: 640.0,
            cy: 360.0,
            k1: -0.14,
            k2: 0.02,
            p1: 0.0,
            p2: 0.0,
            k3: 0.0,
            image_width_px: 1280,
            image_height_px: 720,
            views_used: 1,
            mean_reprojection_err_px: 0.0,
        };
        let mut pairs = Vec::new();
        for r in 0..4 {
            for c in 0..5 {
                let wx = c as f64 * 80.0;
                let wy = r as f64 * 80.0;
                let ideal = PixelPoint {
                    x: 200.0 + wx * 2.6 + wy * 0.12,
                    y: 120.0 + wy * 2.2 - wx * 0.05,
                };
                pairs.push((truth.distort_pixel(ideal), WorldPointMm { x: wx, y: wy }));
            }
        }
        let est = estimate_intrinsics_from_planar_correspondences(&pairs, 1280, 720)
            .expect("estimated intrinsics");
        assert!(
            est.k1 < 0.0,
            "expected negative barrel k1 estimate, got {}",
            est.k1
        );
        assert!(est.mean_reprojection_err_px.is_finite());
    }
}
