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
    Cancelled,
    Io(String),
}

pub trait CaptureSource {
    fn list_devices(&self) -> Result<Vec<DeviceInfo>, CaptureError>;
    fn open(&mut self, device_id: &str, mode: &CameraMode) -> Result<(), CaptureError>;
    fn capture_still(&mut self) -> Result<CaptureFrame, CaptureError>;
    fn close(&mut self);
}

/// Deterministic mock source for headless automated unit/pipeline tests only.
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
            modes: vec![CameraMode {
                width: 4000,
                height: 3000,
                pixel_format: "RGB8".to_string(),
                fps_num: 1,
                fps_den: 1,
            }],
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
