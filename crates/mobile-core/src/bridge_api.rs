//! Pure-Rust JSON-returning API consumed by the Android JNI bridge and integration tests.

use std::path::Path;

use scancad_calibration::{generate_genuine_charuco_board_svg, CharucoBoardConfig};
use scancad_camera_quality::analyze_capture_frame;
use scancad_transfer_protocol::{
    build_capture_package, build_signed_headers, unix_timestamp_secs, CapturePackageFile,
    PairingOffer, SignedRequestInput,
};

use crate::store::{OfflineCaptureStore, StoreError};

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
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

/// Evaluates a grayscale camera frame and returns a structured JSON guidance report.
pub fn analyze_capture_frame_json(
    gray: &[u8],
    width: usize,
    height: usize,
    prev_gray: Option<&[u8]>,
) -> String {
    let r = analyze_capture_frame(gray, width, height, prev_gray, false, 4, true);
    let mut issues = String::new();
    for (i, iss) in r.issues.iter().enumerate() {
        if i > 0 {
            issues.push(',');
        }
        issues.push_str(&format!(
            "{{\"code\":\"{}\",\"severity\":\"{}\",\"headline\":\"{}\",\"instruction\":\"{}\",\"metric\":\"{}\"}}",
            esc(iss.code),
            iss.severity.as_str(),
            esc(&iss.headline),
            esc(&iss.instruction),
            esc(&iss.metric),
        ));
    }
    format!(
        "{{\"width\":{},\"height\":{},\"sharpness_laplacian\":{:.2},\"mean_luma\":{:.2},\"dark_ratio\":{:.4},\"blown_ratio\":{:.4},\"uneven_illumination_spread\":{:.2},\"directional_blur_ratio\":{:.2},\"contrast_delta\":{:.2},\"estimated_coverage_ratio\":{:.3},\"detected_aruco_markers\":{},\"detected_charuco_corners\":{},\"perspective_skew_ratio\":{:.3},\"calibration_status\":\"{}\",\"border_clipped\":{},\"ready_to_capture\":{},\"recommend_retake\":{},\"issues\":[{issues}]}}",
        r.width,
        r.height,
        r.sharpness_laplacian,
        r.mean_luma,
        r.dark_ratio,
        r.blown_ratio,
        r.uneven_illumination_spread,
        r.directional_blur_ratio,
        r.contrast_delta,
        r.estimated_coverage_ratio,
        r.detected_aruco_markers,
        r.detected_charuco_corners,
        r.perspective_skew_ratio,
        r.calibration_status.badge_label(),
        r.border_clipped,
        r.ready_to_capture,
        r.recommend_retake,
    )
}

/// Parses a `scancad-pair://v1?...` QR URI and returns JSON (or `{"error":"..."}`).
pub fn parse_pairing_uri_json(uri: &str) -> String {
    match PairingOffer::from_qr_uri(uri) {
        Ok(offer) => offer.to_json(),
        Err(e) => format!("{{\"error\":\"{}\"}}", esc(&e)),
    }
}

/// Generates signed HMAC-SHA256 upload request headers for Kotlin HTTP clients.
pub fn build_signed_upload_headers_json(
    device_id: &str,
    shared_secret_hex: &str,
    method: &str,
    path: &str,
    timestamp_unix: u64,
    nonce: &str,
    body: &[u8],
) -> String {
    let auth = build_signed_headers(
        device_id,
        shared_secret_hex,
        &SignedRequestInput {
            method,
            path,
            timestamp_unix,
            nonce,
            body,
        },
    );
    format!(
        "{{\"X-ScanCAD-Version\":\"{}\",\"X-ScanCAD-Device\":\"{}\",\"X-ScanCAD-Timestamp\":\"{}\",\"X-ScanCAD-Nonce\":\"{}\",\"X-ScanCAD-Body-Sha256\":\"{}\",\"X-ScanCAD-Signature\":\"{}\"}}",
        esc(&auth.protocol_version),
        esc(&auth.device_id),
        auth.timestamp_unix,
        esc(&auth.nonce),
        esc(&auth.body_sha256),
        esc(&auth.signature_hex),
    )
}

/// Exports an offline `.scancadcap.zip` package directly from an `OfflineCaptureStore` project.
pub fn export_project_package(
    store: &OfflineCaptureStore,
    project_id: &str,
    source_device: &str,
    output_zip: &Path,
) -> Result<usize, StoreError> {
    let proj = store
        .get_project(project_id)
        .ok_or_else(|| StoreError(format!("Unknown project '{project_id}'")))?;
    let mut assets = Vec::with_capacity(proj.captures.len());
    for cap in &proj.captures {
        let bytes = store.read_capture_bytes(cap)?;
        let fname = Path::new(&cap.relative_image_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("capture.bin");
        assets.push((
            CapturePackageFile {
                relative_path: format!("images/{fname}"),
                piece_name: cap.piece_name.clone(),
                piece_kind: cap.piece_kind.as_str().to_string(),
                calibration_status: cap.calibration_badge.as_str().to_string(),
                sha256: cap.sha256.clone(),
                byte_len: bytes.len() as u64,
                exif_orientation: cap.exif_orientation,
            },
            bytes,
        ));
    }
    let count = assets.len();
    build_capture_package(
        output_zip,
        &proj.project_id,
        &proj.name,
        source_device,
        unix_timestamp_secs(),
        &proj.notes,
        &assets,
    )
    .map_err(StoreError)?;
    Ok(count)
}

/// Generates a genuine printable ChArUco calibration board SVG directly from `scancad-calibration`.
pub fn generate_charuco_board_svg_doc(
    cols: usize,
    rows: usize,
    square_mm: f64,
    marker_mm: f64,
) -> Result<String, String> {
    if cols < 2 || rows < 2 || square_mm <= 0.0 || marker_mm <= 0.0 || marker_mm >= square_mm {
        return Err("Invalid ChArUco board dimensions".to_string());
    }
    let cfg = CharucoBoardConfig {
        squares_x: cols as u32,
        squares_y: rows as u32,
        square_size_mm: square_mm,
        marker_size_mm: marker_mm,
        ..CharucoBoardConfig::default()
    };
    Ok(generate_genuine_charuco_board_svg(&cfg))
}
