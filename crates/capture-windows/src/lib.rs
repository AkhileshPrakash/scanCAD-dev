//! Isolated Windows Media Foundation (UVC camera) and Windows Portable Devices (Android MTP)
//! adapter for `scanCAD by Nexvora`.
//!
//! All `unsafe` Win32 FFI calls are confined strictly to this crate so `scancad-capture` and
//! all core geometry/vision/DXF crates remain `#![forbid(unsafe_code)]`.

use scancad_capture::{
    CameraMode, CaptureError, CaptureFrame, CaptureSource, DeviceInfo, MtpDeviceInfo,
    MAX_CAPTURE_FRAME_BYTES,
};

#[cfg(target_os = "windows")]
extern "C" {
    fn scancad_mf_list_cameras(out_json: *mut u8, out_cap: usize) -> i32;
    fn scancad_mf_capture_gray_frame(
        device_index: u32,
        preferred_w: u32,
        preferred_h: u32,
        out_gray: *mut u8,
        out_cap: usize,
        out_w: *mut u32,
        out_h: *mut u32,
        err_buf: *mut u8,
        err_cap: usize,
    ) -> i32;
    fn scancad_wpd_list_devices(out_json: *mut u8, out_cap: usize) -> i32;
}

/// Parses a minimal flat JSON array of objects (as emitted by the C11 FFI shims).
pub fn parse_flat_json_objects(json: &str) -> Vec<Vec<(String, String)>> {
    let mut objects = Vec::new();
    let mut rest = json.trim();
    if let Some(stripped) = rest.strip_prefix('[') {
        rest = stripped;
    }
    while let Some(start) = rest.find('{') {
        rest = &rest[start + 1..];
        let mut fields = Vec::new();
        let mut chars = rest.char_indices().peekable();
        let mut end_idx = rest.len();
        while let Some((i, ch)) = chars.next() {
            if ch == '}' {
                end_idx = i + 1;
                break;
            }
            if ch == '"' {
                let (key, next_i) = read_json_string(rest, i);
                while let Some(&(ci, _)) = chars.peek() {
                    if ci < next_i {
                        chars.next();
                    } else {
                        break;
                    }
                }
                while let Some(&(_, c)) = chars.peek() {
                    if c.is_ascii_whitespace() || c == ':' {
                        chars.next();
                    } else {
                        break;
                    }
                }
                if let Some(&(vi, vc)) = chars.peek() {
                    if vc == '"' {
                        chars.next();
                        let (val, v_end) = read_json_string(rest, vi);
                        while let Some(&(ci, _)) = chars.peek() {
                            if ci < v_end {
                                chars.next();
                            } else {
                                break;
                            }
                        }
                        fields.push((key, val));
                    } else {
                        let mut val = String::new();
                        while let Some(&(_, c)) = chars.peek() {
                            if c == ',' || c == '}' {
                                break;
                            }
                            if !c.is_ascii_whitespace() {
                                val.push(c);
                            }
                            chars.next();
                        }
                        fields.push((key, val));
                    }
                }
            }
        }
        objects.push(fields);
        rest = &rest[end_idx.min(rest.len())..];
    }
    objects
}

fn read_json_string(s: &str, quote_start: usize) -> (String, usize) {
    let mut out = String::new();
    let mut iter = s[quote_start + 1..].char_indices();
    while let Some((rel, ch)) = iter.next() {
        if ch == '\\' {
            if let Some((_, esc)) = iter.next() {
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => out.push(other),
                }
            }
        } else if ch == '"' {
            return (out, quote_start + 1 + rel + 1);
        } else {
            out.push(ch);
        }
    }
    (out, s.len())
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn field_str(fields: &[(String, String)], key: &str) -> String {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

/// Maps C11 Media Foundation error return codes into typed `CaptureError` values.
pub fn map_mf_error_code(code: i32, detail: &str) -> CaptureError {
    let msg = if detail.is_empty() {
        format!("Media Foundation error code {code}")
    } else {
        detail.to_string()
    };
    match code {
        -3 => CaptureError::Disconnected(msg),
        -4 => CaptureError::PermissionDenied(msg),
        -6 => CaptureError::FrameTooLarge {
            got_bytes: MAX_CAPTURE_FRAME_BYTES + 1,
            max_bytes: MAX_CAPTURE_FRAME_BYTES,
        },
        -7 => CaptureError::Timeout(msg),
        _ => CaptureError::Io(msg),
    }
}

/// Enumerates connected Windows UVC cameras via Media Foundation.
/// On non-Windows hosts returns `CaptureError::NotSupported`.
pub fn list_windows_uvc_cameras() -> Result<Vec<DeviceInfo>, CaptureError> {
    #[cfg(target_os = "windows")]
    {
        let mut buf = vec![0u8; 32 * 1024];
        let rc = unsafe { scancad_mf_list_cameras(buf.as_mut_ptr(), buf.len()) };
        if rc == -10 {
            return Err(CaptureError::PermissionDenied(
                "Windows denied video device enumeration.".to_string(),
            ));
        }
        if rc < 0 {
            return Err(map_mf_error_code(rc, "Media Foundation enumeration failed"));
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        let json = String::from_utf8_lossy(&buf[..end]);
        let mut out = Vec::new();
        for obj in parse_flat_json_objects(&json) {
            let idx = field_str(&obj, "index");
            let name = field_str(&obj, "name");
            let link = field_str(&obj, "symbolic_link");
            out.push(DeviceInfo {
                id: if link.is_empty() {
                    format!("mf:{idx}")
                } else {
                    format!("mf:{idx}:{link}")
                },
                display_name: if name.is_empty() {
                    format!("UVC Camera #{idx}")
                } else {
                    name
                },
                backend: "win32_media_foundation".to_string(),
                modes: vec![
                    CameraMode {
                        width: 1280,
                        height: 720,
                        pixel_format: "GRAY8".to_string(),
                        fps_num: 30,
                        fps_den: 1,
                    },
                    CameraMode {
                        width: 1920,
                        height: 1080,
                        pixel_format: "GRAY8".to_string(),
                        fps_num: 30,
                        fps_den: 1,
                    },
                ],
            });
        }
        Ok(out)
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(CaptureError::NotSupported(
            "Windows Media Foundation UVC backend is compiled only for Windows targets."
                .to_string(),
        ))
    }
}

/// Enumerates connected Android/MTP phones via Windows Portable Devices (WPD).
/// On non-Windows hosts returns `CaptureError::NotSupported`.
pub fn list_windows_mtp_devices() -> Result<Vec<MtpDeviceInfo>, CaptureError> {
    #[cfg(target_os = "windows")]
    {
        let mut buf = vec![0u8; 32 * 1024];
        let rc = unsafe { scancad_wpd_list_devices(buf.as_mut_ptr(), buf.len()) };
        if rc < 0 {
            return Err(CaptureError::Io(format!(
                "Windows Portable Devices enumeration failed (code {rc})."
            )));
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        let json = String::from_utf8_lossy(&buf[..end]);
        let mut out = Vec::new();
        for obj in parse_flat_json_objects(&json) {
            let name = field_str(&obj, "name");
            let mfg = field_str(&obj, "manufacturer");
            let desc = field_str(&obj, "description");
            let lower = format!("{name} {mfg} {desc}").to_ascii_lowercase();
            out.push(MtpDeviceInfo {
                id: field_str(&obj, "id"),
                friendly_name: name,
                manufacturer: mfg,
                description: desc,
                is_samsung_galaxy: lower.contains("samsung") || lower.contains("galaxy"),
                backend: "win32_wpd_mtp".to_string(),
            });
        }
        Ok(out)
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(CaptureError::NotSupported(
            "Windows Portable Devices (WPD/MTP) backend is compiled only for Windows targets."
                .to_string(),
        ))
    }
}

/// Native Windows Media Foundation camera backend implementing `scancad_capture::CaptureSource`.
pub struct WindowsMediaFoundationCamera {
    device_index: u32,
    device_id: String,
    active_mode: Option<CameraMode>,
    max_frame_bytes: usize,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    seq: u64,
}

impl WindowsMediaFoundationCamera {
    pub fn new(device_index: u32) -> Self {
        Self {
            device_index,
            device_id: format!("mf:{device_index}"),
            active_mode: None,
            max_frame_bytes: MAX_CAPTURE_FRAME_BYTES,
            seq: 0,
        }
    }

    fn capture_with_size(
        &mut self,
        pref_w: u32,
        pref_h: u32,
    ) -> Result<CaptureFrame, CaptureError> {
        #[cfg(target_os = "windows")]
        {
            let cap = self.max_frame_bytes.min(MAX_CAPTURE_FRAME_BYTES);
            let mut gray = vec![0u8; cap];
            let mut out_w: u32 = 0;
            let mut out_h: u32 = 0;
            let mut err_buf = [0u8; 256];
            let rc = unsafe {
                scancad_mf_capture_gray_frame(
                    self.device_index,
                    pref_w,
                    pref_h,
                    gray.as_mut_ptr(),
                    gray.len(),
                    &mut out_w,
                    &mut out_h,
                    err_buf.as_mut_ptr(),
                    err_buf.len(),
                )
            };
            if rc != 0 {
                let end = err_buf
                    .iter()
                    .position(|&b| b == 0)
                    .unwrap_or(err_buf.len());
                let detail = String::from_utf8_lossy(&err_buf[..end]).to_string();
                return Err(map_mf_error_code(rc, &detail));
            }
            let used = (out_w as usize)
                .checked_mul(out_h as usize)
                .ok_or_else(|| CaptureError::Io("Frame dimensions overflowed.".to_string()))?;
            if used > cap {
                return Err(CaptureError::FrameTooLarge {
                    got_bytes: used,
                    max_bytes: cap,
                });
            }
            gray.truncate(used);
            self.seq += 1;
            Ok(CaptureFrame {
                width: out_w,
                height: out_h,
                pixel_format: "GRAY8".to_string(),
                bytes: gray,
                source_id: self.device_id.clone(),
                timestamp_unix_ms: self.seq,
            })
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (pref_w, pref_h);
            Err(CaptureError::NotSupported(
                "Windows Media Foundation capture is compiled only for Windows targets."
                    .to_string(),
            ))
        }
    }
}

impl CaptureSource for WindowsMediaFoundationCamera {
    fn list_devices(&self) -> Result<Vec<DeviceInfo>, CaptureError> {
        list_windows_uvc_cameras()
    }

    fn open(&mut self, device_id: &str, mode: &CameraMode) -> Result<(), CaptureError> {
        self.device_id = device_id.to_string();
        if let Some(rest) = device_id.strip_prefix("mf:") {
            let idx_str = rest.split(':').next().unwrap_or("0");
            if let Ok(idx) = idx_str.parse::<u32>() {
                self.device_index = idx;
            }
        }
        self.active_mode = Some(mode.clone());
        Ok(())
    }

    fn capture_preview(&mut self) -> Result<CaptureFrame, CaptureError> {
        let (w, h) = self
            .active_mode
            .as_ref()
            .map(|m| (m.width.min(1280), m.height.min(720)))
            .unwrap_or((1280, 720));
        self.capture_with_size(w, h)
    }

    fn capture_still(&mut self) -> Result<CaptureFrame, CaptureError> {
        let (w, h) = self
            .active_mode
            .as_ref()
            .map(|m| (m.width, m.height))
            .unwrap_or((3840, 2160));
        self.capture_with_size(w, h)
    }

    fn close(&mut self) {
        self.active_mode = None;
    }

    fn is_connected(&self) -> bool {
        #[cfg(target_os = "windows")]
        {
            list_windows_uvc_cameras()
                .map(|devs| (self.device_index as usize) < devs.len())
                .unwrap_or(false)
        }
        #[cfg(not(target_os = "windows"))]
        {
            false
        }
    }

    fn set_max_frame_bytes(&mut self, max_bytes: usize) {
        self.max_frame_bytes = max_bytes.clamp(1, MAX_CAPTURE_FRAME_BYTES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flat_json_objects_with_escapes() {
        let raw =
            r#"[{"index":0,"name":"USB \"HD\" Webcam","symbolic_link":"\\\\?\\usb#vid_1234"}]"#;
        let parsed = parse_flat_json_objects(raw);
        assert_eq!(parsed.len(), 1);
        assert_eq!(field_str(&parsed[0], "index"), "0");
        assert_eq!(field_str(&parsed[0], "name"), "USB \"HD\" Webcam");
        assert_eq!(field_str(&parsed[0], "symbolic_link"), r"\\?\usb#vid_1234");
    }

    #[test]
    fn maps_mf_error_codes_and_non_windows_stub() {
        assert!(matches!(
            map_mf_error_code(-3, "unplugged"),
            CaptureError::Disconnected(_)
        ));
        assert!(matches!(
            map_mf_error_code(-4, "privacy off"),
            CaptureError::PermissionDenied(_)
        ));
        assert!(matches!(
            map_mf_error_code(-6, ""),
            CaptureError::FrameTooLarge { .. }
        ));
        assert!(matches!(
            map_mf_error_code(-7, "no sample"),
            CaptureError::Timeout(_)
        ));
        #[cfg(not(target_os = "windows"))]
        {
            assert!(matches!(
                list_windows_uvc_cameras(),
                Err(CaptureError::NotSupported(_))
            ));
            assert!(matches!(
                list_windows_mtp_devices(),
                Err(CaptureError::NotSupported(_))
            ));
        }
    }
}
