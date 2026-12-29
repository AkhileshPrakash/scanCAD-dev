use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::session::{
    next_reconnect_state, select_native_still_mode, select_preview_mode, ConnectionState,
    PreviewResolution,
};

/// Default upper bound on a single raw captured frame (64 MiB — safe on 8 GB Intel i3 laptops).
pub const MAX_CAPTURE_FRAME_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraMode {
    pub width: u32,
    pub height: u32,
    pub pixel_format: String,
    pub fps_num: u32,
    pub fps_den: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub id: String,
    pub display_name: String,
    pub backend: String,
    pub modes: Vec<CameraMode>,
}

#[derive(Debug, Clone)]
pub struct CaptureFrame {
    pub width: u32,
    pub height: u32,
    pub pixel_format: String,
    pub bytes: Vec<u8>,
    pub source_id: String,
    pub timestamp_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureError {
    NotSupported(String),
    DeviceBusy(String),
    PermissionDenied(String),
    NotFound(String),
    Disconnected(String),
    FrameTooLarge { got_bytes: usize, max_bytes: usize },
    CorruptImage(String),
    Timeout(String),
    Cancelled,
    Io(String),
}

pub trait CaptureSource {
    fn list_devices(&self) -> Result<Vec<DeviceInfo>, CaptureError>;
    fn open(&mut self, device_id: &str, mode: &CameraMode) -> Result<(), CaptureError>;
    fn capture_still(&mut self) -> Result<CaptureFrame, CaptureError>;
    fn close(&mut self);

    fn capture_preview(&mut self) -> Result<CaptureFrame, CaptureError> {
        self.capture_still()
    }

    fn is_connected(&self) -> bool {
        true
    }

    fn set_max_frame_bytes(&mut self, _max_bytes: usize) {}
}

pub struct CaptureController<S: CaptureSource> {
    source: S,
    device_id: Option<String>,
    modes: Vec<CameraMode>,
    active_mode: Option<CameraMode>,
    max_frame_bytes: usize,
    max_reconnect_attempts: u32,
    state: ConnectionState,
    cancel: Arc<AtomicBool>,
}

impl<S: CaptureSource> CaptureController<S> {
    pub fn new(source: S) -> Self {
        Self::with_limits(source, MAX_CAPTURE_FRAME_BYTES, 3)
    }

    pub fn with_limits(source: S, max_frame_bytes: usize, max_reconnect_attempts: u32) -> Self {
        let mut source = source;
        source.set_max_frame_bytes(max_frame_bytes);
        Self {
            source,
            device_id: None,
            modes: Vec::new(),
            active_mode: None,
            max_frame_bytes: max_frame_bytes.max(1),
            max_reconnect_attempts,
            state: ConnectionState::Disconnected,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel)
    }

    pub fn request_cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn reset_cancel(&self) {
        self.cancel.store(false, Ordering::SeqCst);
    }

    pub fn connection_state(&self) -> ConnectionState {
        self.state
    }

    pub fn active_mode(&self) -> Option<&CameraMode> {
        self.active_mode.as_ref()
    }

    pub fn source(&self) -> &S {
        &self.source
    }

    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }

    pub fn list_devices(&self) -> Result<Vec<DeviceInfo>, CaptureError> {
        if self.cancel.load(Ordering::SeqCst) {
            return Err(CaptureError::Cancelled);
        }
        self.source.list_devices()
    }

    pub fn connect_preview(
        &mut self,
        device_id: &str,
        tier: PreviewResolution,
        low_resource: bool,
    ) -> Result<CameraMode, CaptureError> {
        if self.cancel.load(Ordering::SeqCst) {
            return Err(CaptureError::Cancelled);
        }
        self.state = ConnectionState::Connecting;
        let devices = match self.source.list_devices() {
            Ok(d) => d,
            Err(e) => {
                self.state = ConnectionState::Failed;
                return Err(e);
            }
        };
        let dev = match devices.into_iter().find(|d| d.id == device_id) {
            Some(d) => d,
            None => {
                self.state = ConnectionState::Failed;
                return Err(CaptureError::NotFound(device_id.to_string()));
            }
        };
        let mode = match select_preview_mode(&dev.modes, tier, low_resource) {
            Some(m) => m.clone(),
            None => {
                self.state = ConnectionState::Failed;
                return Err(CaptureError::NotSupported(
                    "Camera reported zero supported modes.".to_string(),
                ));
            }
        };
        self.source.set_max_frame_bytes(self.max_frame_bytes);
        if let Err(e) = self.source.open(device_id, &mode) {
            self.state = ConnectionState::Disconnected;
            return Err(e);
        }
        self.device_id = Some(device_id.to_string());
        self.modes = dev.modes;
        self.active_mode = Some(mode.clone());
        self.state = ConnectionState::Connected;
        Ok(mode)
    }

    fn validate_frame(&self, frame: &CaptureFrame) -> Result<(), CaptureError> {
        if frame.bytes.len() > self.max_frame_bytes {
            return Err(CaptureError::FrameTooLarge {
                got_bytes: frame.bytes.len(),
                max_bytes: self.max_frame_bytes,
            });
        }
        if frame.width == 0 || frame.height == 0 {
            return Err(CaptureError::CorruptImage(
                "Captured frame has zero width or height.".to_string(),
            ));
        }
        Ok(())
    }

    pub fn grab_preview(&mut self) -> Result<CaptureFrame, CaptureError> {
        if self.cancel.load(Ordering::SeqCst) {
            return Err(CaptureError::Cancelled);
        }
        if self.state != ConnectionState::Connected {
            return Err(CaptureError::Disconnected(
                "Capture device is not connected.".to_string(),
            ));
        }
        let frame = match self.source.capture_preview() {
            Ok(f) => f,
            Err(e) => {
                if matches!(e, CaptureError::Disconnected(_)) {
                    let (next, _) = next_reconnect_state(self.state, self.max_reconnect_attempts);
                    self.state = next;
                }
                return Err(e);
            }
        };
        if self.cancel.load(Ordering::SeqCst) {
            return Err(CaptureError::Cancelled);
        }
        self.validate_frame(&frame)?;
        Ok(frame)
    }

    pub fn grab_native_still(&mut self) -> Result<CaptureFrame, CaptureError> {
        if self.cancel.load(Ordering::SeqCst) {
            return Err(CaptureError::Cancelled);
        }
        let Some(dev_id) = self.device_id.clone() else {
            return Err(CaptureError::Disconnected(
                "No active camera device.".to_string(),
            ));
        };
        let prev_mode = self.active_mode.clone();
        let still_mode = select_native_still_mode(&self.modes).cloned();
        let switched = match (&prev_mode, &still_mode) {
            (Some(p), Some(s)) if p != s => {
                self.source.close();
                self.source.set_max_frame_bytes(self.max_frame_bytes);
                if let Err(e) = self.source.open(&dev_id, s) {
                    self.state = ConnectionState::Disconnected;
                    return Err(e);
                }
                self.active_mode = Some(s.clone());
                true
            }
            _ => false,
        };
        let capture_res = self.source.capture_still();
        if switched {
            if let Some(p) = prev_mode {
                self.source.close();
                if self.source.open(&dev_id, &p).is_ok() {
                    self.active_mode = Some(p);
                }
            }
        }
        let frame = match capture_res {
            Ok(f) => f,
            Err(e) => {
                if matches!(e, CaptureError::Disconnected(_)) {
                    let (next, _) = next_reconnect_state(self.state, self.max_reconnect_attempts);
                    self.state = next;
                }
                return Err(e);
            }
        };
        if self.cancel.load(Ordering::SeqCst) {
            return Err(CaptureError::Cancelled);
        }
        self.validate_frame(&frame)?;
        Ok(frame)
    }

    pub fn try_reconnect(&mut self) -> Result<u64, CaptureError> {
        let Some(dev_id) = self.device_id.clone() else {
            self.state = ConnectionState::Failed;
            return Err(CaptureError::NotFound("No previous device ID.".to_string()));
        };
        let Some(mode) = self.active_mode.clone() else {
            self.state = ConnectionState::Failed;
            return Err(CaptureError::NotFound(
                "No previous camera mode.".to_string(),
            ));
        };
        let (next, delay_ms) = next_reconnect_state(self.state, self.max_reconnect_attempts);
        if next == ConnectionState::Failed {
            self.state = ConnectionState::Failed;
            return Err(CaptureError::Disconnected(
                "Reconnect attempts exhausted.".to_string(),
            ));
        }
        self.state = next;
        self.source.close();
        self.source.set_max_frame_bytes(self.max_frame_bytes);
        self.source.open(&dev_id, &mode)?;
        self.state = ConnectionState::Connected;
        Ok(delay_ms)
    }

    pub fn disconnect(&mut self) {
        self.source.close();
        self.active_mode = None;
        self.state = ConnectionState::Disconnected;
    }
}

#[derive(Debug, Default)]
pub struct MockCaptureSource {
    pub opened: bool,
    pub width: u32,
    pub height: u32,
}

impl CaptureSource for MockCaptureSource {
    fn list_devices(&self) -> Result<Vec<DeviceInfo>, CaptureError> {
        Ok(vec![DeviceInfo {
            id: "mock-0".to_string(),
            display_name: "Synthetic Mock Source (Tests Only)".to_string(),
            backend: "mock".to_string(),
            modes: vec![
                CameraMode {
                    width: 1280,
                    height: 720,
                    pixel_format: "MJPEG".to_string(),
                    fps_num: 30,
                    fps_den: 1,
                },
                CameraMode {
                    width: 4000,
                    height: 3000,
                    pixel_format: "RGB8".to_string(),
                    fps_num: 1,
                    fps_den: 1,
                },
            ],
        }])
    }

    fn open(&mut self, device_id: &str, mode: &CameraMode) -> Result<(), CaptureError> {
        if device_id != "mock-0" {
            return Err(CaptureError::NotFound(device_id.to_string()));
        }
        self.opened = true;
        self.width = mode.width;
        self.height = mode.height;
        Ok(())
    }

    fn capture_still(&mut self) -> Result<CaptureFrame, CaptureError> {
        if !self.opened {
            return Err(CaptureError::NotFound("Mock source not opened".to_string()));
        }
        Ok(CaptureFrame {
            width: self.width,
            height: self.height,
            pixel_format: "RGB8".to_string(),
            bytes: Vec::new(),
            source_id: "mock-0".to_string(),
            timestamp_unix_ms: 0,
        })
    }

    fn close(&mut self) {
        self.opened = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ScriptedMock {
        opened: bool,
        connected: bool,
        open_error: Option<CaptureError>,
        capture_error: Option<CaptureError>,
        payload_bytes: usize,
        width: u32,
        height: u32,
        max_seen: usize,
    }

    impl ScriptedMock {
        fn healthy(payload_bytes: usize) -> Self {
            Self {
                opened: false,
                connected: true,
                open_error: None,
                capture_error: None,
                payload_bytes,
                width: 1280,
                height: 720,
                max_seen: 0,
            }
        }
    }

    impl CaptureSource for ScriptedMock {
        fn list_devices(&self) -> Result<Vec<DeviceInfo>, CaptureError> {
            Ok(vec![DeviceInfo {
                id: "sim-uvc-0".to_string(),
                display_name: "Simulated UVC Camera (Test Double)".to_string(),
                backend: "mock-contract".to_string(),
                modes: vec![
                    CameraMode {
                        width: 640,
                        height: 480,
                        pixel_format: "YUY2".into(),
                        fps_num: 30,
                        fps_den: 1,
                    },
                    CameraMode {
                        width: 1280,
                        height: 720,
                        pixel_format: "MJPEG".into(),
                        fps_num: 30,
                        fps_den: 1,
                    },
                    CameraMode {
                        width: 3264,
                        height: 2448,
                        pixel_format: "MJPEG".into(),
                        fps_num: 15,
                        fps_den: 1,
                    },
                ],
            }])
        }

        fn open(&mut self, device_id: &str, mode: &CameraMode) -> Result<(), CaptureError> {
            if let Some(err) = self.open_error.clone() {
                return Err(err);
            }
            if device_id != "sim-uvc-0" {
                return Err(CaptureError::NotFound(device_id.to_string()));
            }
            self.opened = true;
            self.connected = true;
            self.width = mode.width;
            self.height = mode.height;
            Ok(())
        }

        fn capture_preview(&mut self) -> Result<CaptureFrame, CaptureError> {
            if let Some(err) = self.capture_error.clone() {
                return Err(err);
            }
            if !self.opened || !self.connected {
                return Err(CaptureError::Disconnected("unplugged".into()));
            }
            Ok(CaptureFrame {
                width: self.width,
                height: self.height,
                pixel_format: "MJPEG".into(),
                bytes: vec![0xAA; self.payload_bytes],
                source_id: "sim-uvc-0".into(),
                timestamp_unix_ms: 1,
            })
        }

        fn capture_still(&mut self) -> Result<CaptureFrame, CaptureError> {
            if let Some(err) = self.capture_error.clone() {
                return Err(err);
            }
            if !self.opened || !self.connected {
                return Err(CaptureError::Disconnected("unplugged".into()));
            }
            Ok(CaptureFrame {
                width: self.width,
                height: self.height,
                pixel_format: "MJPEG".into(),
                bytes: vec![0xBB; self.payload_bytes],
                source_id: "sim-uvc-0".into(),
                timestamp_unix_ms: 2,
            })
        }

        fn close(&mut self) {
            self.opened = false;
        }

        fn is_connected(&self) -> bool {
            self.connected
        }

        fn set_max_frame_bytes(&mut self, max_bytes: usize) {
            self.max_seen = max_bytes;
        }
    }

    #[test]
    fn controller_switches_preview_to_native_still_and_restores_preview() {
        let mut ctrl = CaptureController::with_limits(ScriptedMock::healthy(64), 4096, 2);
        let prev = ctrl
            .connect_preview("sim-uvc-0", PreviewResolution::P720, true)
            .expect("connect preview");
        assert_eq!((prev.width, prev.height), (1280, 720));
        assert_eq!(ctrl.source().max_seen, 4096);
        assert_eq!(ctrl.grab_preview().expect("preview").width, 1280);
        assert_eq!(ctrl.grab_native_still().expect("still").width, 3264);
        assert_eq!(ctrl.active_mode().expect("restored").width, 1280);
    }

    #[test]
    fn controller_rejects_oversized_frames_permission_denied_cancel_and_disconnect() {
        let mut big = CaptureController::with_limits(ScriptedMock::healthy(5000), 1024, 2);
        big.connect_preview("sim-uvc-0", PreviewResolution::P720, true)
            .expect("connect");
        assert!(matches!(
            big.grab_preview(),
            Err(CaptureError::FrameTooLarge {
                got_bytes: 5000,
                max_bytes: 1024
            })
        ));

        let mut denied_src = ScriptedMock::healthy(16);
        denied_src.open_error = Some(CaptureError::PermissionDenied(
            "camera privacy toggle off".into(),
        ));
        let mut denied = CaptureController::new(denied_src);
        assert!(matches!(
            denied.connect_preview("sim-uvc-0", PreviewResolution::P720, true),
            Err(CaptureError::PermissionDenied(_))
        ));

        let mut disc = CaptureController::with_limits(ScriptedMock::healthy(16), 1024, 2);
        disc.connect_preview("sim-uvc-0", PreviewResolution::P720, true)
            .expect("connect");
        disc.source_mut().capture_error = Some(CaptureError::Disconnected("USB unplugged".into()));
        assert!(matches!(
            disc.grab_preview(),
            Err(CaptureError::Disconnected(_))
        ));
        assert!(matches!(
            disc.connection_state(),
            ConnectionState::Reconnecting { attempt: 1, .. }
        ));
        disc.source_mut().capture_error = None;
        assert!(disc.try_reconnect().expect("reconnect") > 0);
        assert_eq!(disc.connection_state(), ConnectionState::Connected);

        disc.request_cancel();
        assert_eq!(disc.grab_preview().unwrap_err(), CaptureError::Cancelled);
        assert_eq!(
            disc.grab_native_still().unwrap_err(),
            CaptureError::Cancelled
        );
        disc.reset_cancel();
        assert!(disc.grab_preview().is_ok());

        let mut zero = CaptureController::with_limits(ScriptedMock::healthy(16), 1024, 1);
        zero.connect_preview("sim-uvc-0", PreviewResolution::P720, true)
            .expect("connect");
        zero.source_mut().width = 0;
        assert!(matches!(
            zero.grab_preview(),
            Err(CaptureError::CorruptImage(_))
        ));
    }
}
