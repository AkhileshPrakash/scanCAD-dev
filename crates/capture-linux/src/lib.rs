//! Isolated Linux Video4Linux2 (V4L2) camera adapter for `scanCAD by Nexvora`.
//!
//! All `unsafe` C ioctl FFI calls are confined strictly to this crate so `scancad-capture`
//! and all core geometry/vision/DXF crates remain `#![forbid(unsafe_code)]`.

#[cfg(target_os = "linux")]
use std::ffi::CString;

use scancad_capture::{
    CameraMode, CaptureError, CaptureFrame, CaptureSource, DeviceInfo, MAX_CAPTURE_FRAME_BYTES,
};

#[cfg(target_os = "linux")]
extern "C" {
    fn scancad_v4l2_list_cameras(out_json: *mut u8, out_cap: usize) -> i32;
    fn scancad_v4l2_capture_gray_frame(
        dev_path: *const std::ffi::c_char,
        preferred_w: u32,
        preferred_h: u32,
        out_gray: *mut u8,
        out_cap: usize,
        out_w: *mut u32,
        out_h: *mut u32,
        err_buf: *mut u8,
        err_cap: usize,
    ) -> i32;
}

/// Validates that a V4L2 device node path is safe and well-formed (e.g. `/dev/video0`).
pub fn validate_v4l2_device_path(path: &str) -> Result<(), CaptureError> {
    if let Some(suffix) = path.strip_prefix("/dev/video") {
        if !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()) {
            return Ok(());
        }
    }
    Err(CaptureError::Io(format!(
        "Invalid V4L2 device path '{path}'. Expected '/dev/video<N>'."
    )))
}

/// Maps C11 V4L2 error return codes into typed `CaptureError` values.
pub fn map_v4l2_error_code(code: i32, detail: &str) -> CaptureError {
    let msg = if detail.is_empty() {
        format!("V4L2 error code {code}")
    } else {
        detail.to_string()
    };
    match code {
        -2 => CaptureError::NotFound(msg),
        -3 => CaptureError::Disconnected(msg),
        -4 => CaptureError::PermissionDenied(msg),
        -5 => CaptureError::DeviceBusy(msg),
        -6 => CaptureError::FrameTooLarge {
            got_bytes: MAX_CAPTURE_FRAME_BYTES + 1,
            max_bytes: MAX_CAPTURE_FRAME_BYTES,
        },
        -7 => CaptureError::Timeout(msg),
        -8 => CaptureError::NotSupported(msg),
        _ => CaptureError::Io(msg),
    }
}

/// Parses flat JSON array emitted by `scancad_v4l2_list_cameras`.
pub fn parse_v4l2_device_json(json: &str) -> Vec<DeviceInfo> {
    let mut out = Vec::new();
    let mut rest = json.trim();
    if let Some(s) = rest.strip_prefix('[') {
        rest = s;
    }
    while let Some(start) = rest.find('{') {
        let slice = &rest[start + 1..];
        let Some(end) = slice.find('}') else {
            break;
        };
        let obj = &slice[..end];
        let path = extract_json_str(obj, "path").unwrap_or_default();
        let name = extract_json_str(obj, "name").unwrap_or_else(|| path.clone());
        let bus = extract_json_str(obj, "bus").unwrap_or_default();
        if !path.is_empty() {
            let display_name = if bus.is_empty() {
                name
            } else {
                format!("{name} ({bus})")
            };
            out.push(DeviceInfo {
                id: format!("v4l2:{path}"),
                display_name,
                backend: "linux_v4l2".to_string(),
                modes: vec![
                    CameraMode {
                        width: 1280,
                        height: 720,
                        pixel_format: "YUYV".to_string(),
                        fps_num: 30,
                        fps_den: 1,
                    },
                    CameraMode {
                        width: 1920,
                        height: 1080,
                        pixel_format: "YUYV".to_string(),
                        fps_num: 30,
                        fps_den: 1,
                    },
                ],
            });
        }
        rest = &slice[end + 1..];
    }
    out
}

fn extract_json_str(obj: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let start = obj.find(&needle)? + needle.len();
    let tail = &obj[start..];
    let mut out = String::new();
    let mut chars = tail.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(esc) = chars.next() {
                out.push(esc);
            }
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

/// Enumerates connected Linux V4L2 video capture devices (`/dev/video0..31`).
pub fn list_linux_v4l2_cameras() -> Result<Vec<DeviceInfo>, CaptureError> {
    #[cfg(target_os = "linux")]
    {
        let mut buf = vec![0u8; 32 * 1024];
        let rc = unsafe { scancad_v4l2_list_cameras(buf.as_mut_ptr(), buf.len()) };
        if rc < 0 {
            return Err(map_v4l2_error_code(
                rc,
                if rc == -4 {
                    "Permission denied accessing /dev/video* (add user to 'video' group)."
                } else {
                    "V4L2 device enumeration failed."
                },
            ));
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        let json = String::from_utf8_lossy(&buf[..end]);
        Ok(parse_v4l2_device_json(&json))
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err(CaptureError::NotSupported(
            "Linux V4L2 backend is compiled only for Linux targets.".to_string(),
        ))
    }
}

/// Native Linux V4L2 camera backend implementing `scancad_capture::CaptureSource`.
pub struct LinuxV4l2Camera {
    device_path: String,
    active_mode: Option<CameraMode>,
    max_frame_bytes: usize,
    seq: u64,
}

impl LinuxV4l2Camera {
    pub fn new(device_path: impl Into<String>) -> Self {
        Self {
            device_path: device_path.into(),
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
        validate_v4l2_device_path(&self.device_path)?;
        #[cfg(target_os = "linux")]
        {
            let c_path = CString::new(self.device_path.as_str())
                .map_err(|_| CaptureError::Io("Invalid NUL byte in device path.".to_string()))?;
            let cap = self.max_frame_bytes.min(MAX_CAPTURE_FRAME_BYTES);
            let mut gray = vec![0u8; cap];
            let mut out_w: u32 = 0;
            let mut out_h: u32 = 0;
            let mut err_buf = [0u8; 256];
            let rc = unsafe {
                scancad_v4l2_capture_gray_frame(
                    c_path.as_ptr(),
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
                return Err(map_v4l2_error_code(rc, &detail));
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
                source_id: format!("v4l2:{}", self.device_path),
                timestamp_unix_ms: self.seq,
            })
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (pref_w, pref_h);
            Err(CaptureError::NotSupported(
                "Linux V4L2 capture is compiled only for Linux targets.".to_string(),
            ))
        }
    }
}

impl CaptureSource for LinuxV4l2Camera {
    fn list_devices(&self) -> Result<Vec<DeviceInfo>, CaptureError> {
        list_linux_v4l2_cameras()
    }

    fn open(&mut self, device_id: &str, mode: &CameraMode) -> Result<(), CaptureError> {
        let path = device_id.strip_prefix("v4l2:").unwrap_or(device_id);
        validate_v4l2_device_path(path)?;
        self.device_path = path.to_string();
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
            .unwrap_or((1920, 1080));
        self.capture_with_size(w, h)
    }

    fn close(&mut self) {
        self.active_mode = None;
    }

    fn is_connected(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            std::path::Path::new(&self.device_path).exists()
        }
        #[cfg(not(target_os = "linux"))]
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
    fn validates_device_paths_and_rejects_traversal() {
        assert!(validate_v4l2_device_path("/dev/video0").is_ok());
        assert!(validate_v4l2_device_path("/dev/video12").is_ok());
        assert!(validate_v4l2_device_path("/dev/video0/../sda").is_err());
        assert!(validate_v4l2_device_path("/etc/passwd").is_err());
        assert!(validate_v4l2_device_path("/dev/video").is_err());
    }

    #[test]
    fn maps_v4l2_error_codes() {
        assert!(matches!(
            map_v4l2_error_code(-2, "missing"),
            CaptureError::NotFound(_)
        ));
        assert!(matches!(
            map_v4l2_error_code(-3, "unplugged"),
            CaptureError::Disconnected(_)
        ));
        assert!(matches!(
            map_v4l2_error_code(-4, "EACCES"),
            CaptureError::PermissionDenied(_)
        ));
        assert!(matches!(
            map_v4l2_error_code(-5, "EBUSY"),
            CaptureError::DeviceBusy(_)
        ));
        assert!(matches!(
            map_v4l2_error_code(-6, ""),
            CaptureError::FrameTooLarge { .. }
        ));
        assert!(matches!(
            map_v4l2_error_code(-7, "timeout"),
            CaptureError::Timeout(_)
        ));
        assert!(matches!(
            map_v4l2_error_code(-8, "MJPG"),
            CaptureError::NotSupported(_)
        ));
    }

    #[test]
    fn parses_v4l2_json_list() {
        let raw = r#"[{"index":0,"path":"/dev/video0","name":"UVC \"HD\" Cam","bus":"usb-0000:00:14.0"}]"#;
        let devs = parse_v4l2_device_json(raw);
        assert_eq!(devs.len(), 1);
        assert_eq!(devs[0].id, "v4l2:/dev/video0");
        assert!(devs[0].display_name.contains("UVC \"HD\" Cam"));
        assert_eq!(devs[0].backend, "linux_v4l2");
    }

    #[test]
    fn non_existent_device_fails_gracefully_on_linux() {
        let mut cam = LinuxV4l2Camera::new("/dev/video99");
        let res = cam.capture_preview();
        assert!(res.is_err());
        let list_res = list_linux_v4l2_cameras();
        assert!(list_res.is_ok() || matches!(list_res, Err(CaptureError::PermissionDenied(_))));
    }
}
