//! Isolated FFI adapter exposing shared **scanCAD** pure-Rust logic to the native
//! Android Kotlin/Jetpack Compose application (**scanCAD Capture**).
//!
//! Safety architecture:
//! - Safe APIs (`analyze_frame`, `parse_pairing_uri`, `build_signed_headers`,
//!   `charuco_board_svg`, `validate_package_file`) contain ZERO `unsafe` code.
//! - Raw C-ABI exports live strictly inside `#[cfg(feature = "android-jni")] pub mod c_abi`,
//!   wrapped in `std::panic::catch_unwind`, enforcing null checks, maximum buffer caps,
//!   and explicit caller-freed string buffers (`scancad_bridge_free_string`).

use std::path::Path;

use scancad_mobile_core::{
    analyze_capture_frame_json, build_signed_upload_headers_json, generate_charuco_board_svg_doc,
    parse_pairing_uri_json,
};
use scancad_transfer_protocol::{validate_capture_package, PROTOCOL_VERSION};

/// Maximum grayscale frame accepted across the mobile bridge (~48 MP).
pub const MAX_BRIDGE_FRAME_BYTES: usize = 48 * 1024 * 1024;

/// Returns the shared protocol version string.
pub fn protocol_version() -> &'static str {
    PROTOCOL_VERSION
}

/// Evaluates a grayscale camera frame and returns structured guidance JSON.
pub fn analyze_frame(
    gray: &[u8],
    width: usize,
    height: usize,
    prev_gray: Option<&[u8]>,
) -> Result<String, String> {
    if width == 0 || height == 0 {
        return Err("Frame dimensions must be nonzero".to_string());
    }
    let expected = width
        .checked_mul(height)
        .ok_or_else(|| "Frame dimension overflow".to_string())?;
    if expected > MAX_BRIDGE_FRAME_BYTES || gray.len() < expected {
        return Err("Frame buffer length invalid or exceeds bridge cap".to_string());
    }
    let prev = prev_gray.filter(|p| p.len() >= expected).map(|p| &p[..expected]);
    Ok(analyze_capture_frame_json(&gray[..expected], width, height, prev))
}

/// Parses and validates a `scancad-pair://v1?...` URI into JSON.
pub fn parse_pairing_uri(uri: &str) -> String {
    parse_pairing_uri_json(uri)
}

/// Computes RFC 2104 HMAC-SHA256 authentication headers as JSON for Kotlin HTTP uploads.
pub fn build_signed_headers(
    device_id: &str,
    shared_secret_hex: &str,
    method: &str,
    path: &str,
    timestamp_unix: u64,
    nonce: &str,
    body: &[u8],
) -> String {
    build_signed_upload_headers_json(device_id, shared_secret_hex, method, path, timestamp_unix, nonce, body)
}

/// Generates a genuine printable ChArUco calibration board SVG document.
pub fn charuco_board_svg(
    cols: usize,
    rows: usize,
    square_mm: f64,
    marker_mm: f64,
) -> Result<String, String> {
    generate_charuco_board_svg_doc(cols, rows, square_mm, marker_mm)
}

/// Validates an offline `.scancadcap.zip` package (CRC-32, traversal, size, SHA-256).
pub fn validate_package_file(path: &Path) -> Result<String, String> {
    let rep = validate_capture_package(path)?;
    Ok(format!(
        "{{\"ok\":true,\"verified_files\":{},\"total_bytes\":{}}}",
        rep.verified_files, rep.total_bytes
    ))
}

#[cfg(feature = "android-jni")]
pub mod c_abi {
    //! Feature-gated C ABI for `jni_shim.c` (compiled only via Android NDK / `cargo-ndk`).
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_int};
    use std::panic::catch_unwind;
    use std::slice;

    use super::*;

    fn to_c_string(s: String) -> *mut c_char {
        CString::new(s)
            .unwrap_or_else(|_| CString::new("{\"error\":\"nul byte in bridge output\"}").unwrap())
            .into_raw()
    }

    /// Frees a string allocated by any `scancad_bridge_*` function.
    ///
    /// # Safety
    /// `ptr` must be null or a pointer returned by this crate that has not yet been freed.
    #[no_mangle]
    pub unsafe extern "C" fn scancad_bridge_free_string(ptr: *mut c_char) {
        if !ptr.is_null() {
            drop(CString::from_raw(ptr));
        }
    }

    /// Returns JSON guidance for a grayscale luma buffer (`width * height` bytes).
    ///
    /// # Safety
    /// Caller must provide valid readable pointers for `gray_ptr[0..gray_len]` and optionally
    /// `prev_ptr[0..prev_len]`. Returns a heap-allocated C string freed via `scancad_bridge_free_string`.
    #[no_mangle]
    pub unsafe extern "C" fn scancad_bridge_analyze_frame(
        gray_ptr: *const u8,
        gray_len: usize,
        width: c_int,
        height: c_int,
        prev_ptr: *const u8,
        prev_len: usize,
    ) -> *mut c_char {
        let out = catch_unwind(|| {
            if gray_ptr.is_null() || width <= 0 || height <= 0 {
                return "{\"error\":\"Invalid frame pointer or dimensions\"}".to_string();
            }
            if gray_len > MAX_BRIDGE_FRAME_BYTES {
                return "{\"error\":\"Frame exceeds bridge safety cap\"}".to_string();
            }
            let gray = slice::from_raw_parts(gray_ptr, gray_len);
            let prev = if !prev_ptr.is_null() && prev_len >= gray_len && prev_len <= MAX_BRIDGE_FRAME_BYTES {
                Some(slice::from_raw_parts(prev_ptr, prev_len))
            } else {
                None
            };
            match analyze_frame(gray, width as usize, height as usize, prev) {
                Ok(json) => json,
                Err(e) => {
                    let mut escaped = String::with_capacity(e.len());
                    for ch in e.chars() {
                        match ch {
                            '"' => escaped.push_str("\\\""),
                            '\\' => escaped.push_str("\\\\"),
                            '\n' => escaped.push_str("\\n"),
                            '\r' => escaped.push_str("\\r"),
                            c if (c as u32) < 0x20 => escaped.push(' '),
                            c => escaped.push(c),
                        }
                    }
                    format!("{{\"error\":\"{escaped}\"}}")
                }
            }
        })
        .unwrap_or_else(|_| "{\"error\":\"panic caught in scancad_bridge_analyze_frame\"}".to_string());
        to_c_string(out)
    }

    /// Validates a `scancad-pair://v1?...` URI and returns JSON.
    ///
    /// # Safety
    /// `uri_ptr` must be a valid NUL-terminated UTF-8 C string.
    #[no_mangle]
    pub unsafe extern "C" fn scancad_bridge_parse_pairing_uri(
        uri_ptr: *const c_char,
    ) -> *mut c_char {
        let out = catch_unwind(|| {
            if uri_ptr.is_null() {
                return "{\"error\":\"Null pairing URI pointer\"}".to_string();
            }
            match CStr::from_ptr(uri_ptr).to_str() {
                Ok(uri) => parse_pairing_uri(uri),
                Err(_) => "{\"error\":\"Invalid UTF-8 pairing URI\"}".to_string(),
            }
        })
        .unwrap_or_else(|_| "{\"error\":\"panic caught in parse_pairing_uri\"}".to_string());
        to_c_string(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_analyzes_frame_and_validates_bounds() {
        assert!(analyze_frame(&[], 0, 10, None).is_err());
        assert!(analyze_frame(&[0u8; 4], 10, 10, None).is_err());

        let gray = vec![180u8; 160 * 120];
        let json = analyze_frame(&gray, 160, 120, None).expect("analyze");
        assert!(json.contains("\"calibration_status\":\"UNCALIBRATED\""));
        assert!(json.contains("\"issues\""));

        let parsed = parse_pairing_uri("scancad-pair://v1?v=scancad-transfer/v1&id=d1&name=PC&host=192.168.1.5&port=47812&code=123456&exp=1999999999");
        assert!(parsed.contains("\"desktop_id\":\"d1\""));

        let svg = charuco_board_svg(5, 7, 30.0, 22.0).expect("svg");
        assert!(svg.contains("<svg"));
    }
}
