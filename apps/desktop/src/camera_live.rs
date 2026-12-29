//! Background live camera streaming controller for **scanCAD by Nexvora**.
//!
//! Bridges `scancad-capture` (`CaptureSource` trait) and the platform-isolated
//! Linux V4L2 / Windows Media Foundation adapters onto a single background worker
//! thread with a bounded `sync_channel` so the GUI never blocks or buffers
//! unbounded frames on Intel i3 / 8 GB RAM laptops.
//!
//! Includes a deterministic [`MockCameraSource`] clearly labeled as `MOCK` for
//! automated verification and offline UI rehearsal when no physical webcam is attached.

use std::path::Path;
#[cfg(test)]
use std::sync::atomic::AtomicU64;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use scancad_capture::{
    CameraMode, CaptureError, CaptureFrame, CaptureSource, DeviceInfo, PreviewResolution,
    MAX_CAPTURE_FRAME_BYTES,
};
use scancad_project_store::write_atomic;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveCameraKind {
    LinuxV4l2,
    WindowsMediaFoundation,
    MockSynthetic,
}

impl LiveCameraKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::LinuxV4l2 => "Linux V4L2",
            Self::WindowsMediaFoundation => "Windows Media Foundation",
            Self::MockSynthetic => "MOCK (Synthetic Test Pattern)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LiveCameraTarget {
    pub id: String,
    pub display_name: String,
    pub kind: LiveCameraKind,
    pub modes: Vec<CameraMode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamStatus {
    Stopped,
    Connecting,
    Streaming,
    Reconnecting { attempt: u32 },
    Failed,
}

#[derive(Debug)]
pub enum LiveStreamEvent {
    Status {
        status: StreamStatus,
        message: String,
        diagnostics: Vec<String>,
    },
    PreviewFrame(CaptureFrame),
    CapturedStill(CaptureFrame),
}

/// Shared atomic counters used by tests to confirm open/reconnect/close lifecycle hygiene.
#[cfg(test)]
#[derive(Debug, Default)]
pub struct MockCameraCounters {
    pub open_calls: AtomicU64,
    pub close_calls: AtomicU64,
    pub preview_ok: AtomicU64,
    pub preview_err: AtomicU64,
    pub still_ok: AtomicU64,
}

/// Deterministic mock camera source clearly labeled `MOCK` (never confused with real hardware).
pub struct MockCameraSource {
    device_id: String,
    active_mode: Option<CameraMode>,
    max_frame_bytes: usize,
    seq: u64,
    connected: bool,
    injected_transient_failures: u32,
    fail_on_open: bool,
    #[cfg(test)]
    counters: Option<Arc<MockCameraCounters>>,
}

impl MockCameraSource {
    pub const DEVICE_ID: &'static str = "mock:synthetic-garment-cam";

    pub fn new() -> Self {
        Self {
            device_id: Self::DEVICE_ID.to_string(),
            active_mode: None,
            max_frame_bytes: MAX_CAPTURE_FRAME_BYTES,
            seq: 0,
            connected: true,
            injected_transient_failures: 0,
            fail_on_open: false,
            #[cfg(test)]
            counters: None,
        }
    }

    pub fn with_transient_failures(mut self, count: u32) -> Self {
        self.injected_transient_failures = count;
        self
    }

    #[cfg(test)]
    pub fn with_counters(mut self, counters: Arc<MockCameraCounters>) -> Self {
        self.counters = Some(counters);
        self
    }

    #[cfg(test)]
    pub fn with_fail_on_open(mut self, fail: bool) -> Self {
        self.fail_on_open = fail;
        self
    }

    fn default_modes() -> Vec<CameraMode> {
        vec![
            CameraMode {
                width: 640,
                height: 480,
                pixel_format: "GRAY8".to_string(),
                fps_num: 15,
                fps_den: 1,
            },
            CameraMode {
                width: 1280,
                height: 720,
                pixel_format: "GRAY8".to_string(),
                fps_num: 15,
                fps_den: 1,
            },
            CameraMode {
                width: 1920,
                height: 1080,
                pixel_format: "GRAY8".to_string(),
                fps_num: 10,
                fps_den: 1,
            },
        ]
    }

    fn render_synthetic_frame(&mut self, w: u32, h: u32) -> Result<CaptureFrame, CaptureError> {
        if self.injected_transient_failures > 0 {
            self.injected_transient_failures -= 1;
            return Err(CaptureError::Disconnected(
                "MOCK injected transient disconnect for recovery test.".to_string(),
            ));
        }
        let used = (w as usize)
            .checked_mul(h as usize)
            .ok_or_else(|| CaptureError::Io("Mock frame overflow".to_string()))?;
        if used > self.max_frame_bytes {
            return Err(CaptureError::FrameTooLarge {
                got_bytes: used,
                max_bytes: self.max_frame_bytes,
            });
        }
        self.seq = self.seq.wrapping_add(1);
        let mut bytes = vec![230u8; used]; // matte light paper background

        let wi = w as usize;
        let hi = h as usize;
        // Draw a high-contrast dark garment-like silhouette with corner fiducial squares
        let pad_x = wi / 8;
        let pad_y = hi / 8;
        let sq = (wi.min(hi) / 14).max(8);
        let corners = [
            (pad_x / 2, pad_y / 2),
            (wi - pad_x / 2 - sq, pad_y / 2),
            (wi - pad_x / 2 - sq, hi - pad_y / 2 - sq),
            (pad_x / 2, hi - pad_y / 2 - sq),
        ];
        for (cx, cy) in corners {
            for y in cy..(cy + sq).min(hi) {
                let row = y * wi;
                for x in cx..(cx + sq).min(wi) {
                    let inner = x > cx + 2 && x + 3 < cx + sq && y > cy + 2 && y + 3 < cy + sq;
                    bytes[row + x] = if inner && ((x + y) / 4) % 2 == 0 {
                        235
                    } else {
                        20
                    };
                }
            }
        }
        // Garment torso-like dark rectangle with shoulder notch
        let left = wi * 3 / 10;
        let right = wi * 7 / 10;
        let top = hi * 2 / 10;
        let bot = hi * 8 / 10;
        for y in top..bot {
            let row = y * wi;
            for x in left..right {
                // Simple curved neckline cutout at top-center
                let dx = x as isize - (wi / 2) as isize;
                let dy = y as isize - top as isize;
                let neck_r = (wi / 12) as isize;
                if dy < neck_r && (dx * dx + dy * dy) < neck_r * neck_r {
                    continue;
                }
                bytes[row + x] = 48;
            }
        }
        // Subtle moving scanline tick so operators can confirm live preview is running
        let tick_y = ((self.seq as usize * 7) % hi.max(1)).min(hi.saturating_sub(1));
        let row = tick_y * wi;
        for x in 0..wi.min(64) {
            bytes[row + x] = 160;
        }

        Ok(CaptureFrame {
            width: w,
            height: h,
            pixel_format: "GRAY8".to_string(),
            bytes,
            source_id: self.device_id.clone(),
            timestamp_unix_ms: self.seq,
        })
    }
}

impl Default for MockCameraSource {
    fn default() -> Self {
        Self::new()
    }
}

impl CaptureSource for MockCameraSource {
    fn list_devices(&self) -> Result<Vec<DeviceInfo>, CaptureError> {
        Ok(vec![DeviceInfo {
            id: Self::DEVICE_ID.to_string(),
            display_name: "MOCK Synthetic Garment Camera (No Hardware)".to_string(),
            backend: "mock_synthetic".to_string(),
            modes: Self::default_modes(),
        }])
    }

    fn open(&mut self, device_id: &str, mode: &CameraMode) -> Result<(), CaptureError> {
        #[cfg(test)]
        if let Some(c) = &self.counters {
            c.open_calls.fetch_add(1, Ordering::SeqCst);
        }
        if self.fail_on_open {
            self.connected = false;
            return Err(CaptureError::PermissionDenied(
                "MOCK injected open failure.".to_string(),
            ));
        }
        self.device_id = device_id.to_string();
        self.active_mode = Some(mode.clone());
        self.connected = true;
        Ok(())
    }

    fn capture_preview(&mut self) -> Result<CaptureFrame, CaptureError> {
        let (w, h) = self
            .active_mode
            .as_ref()
            .map(|m| (m.width.min(640), m.height.min(480)))
            .unwrap_or((640, 480));
        let res = self.render_synthetic_frame(w, h);
        #[cfg(test)]
        if let Some(c) = &self.counters {
            if res.is_ok() {
                c.preview_ok.fetch_add(1, Ordering::SeqCst);
            } else {
                c.preview_err.fetch_add(1, Ordering::SeqCst);
            }
        }
        res
    }

    fn capture_still(&mut self) -> Result<CaptureFrame, CaptureError> {
        let (w, h) = self
            .active_mode
            .as_ref()
            .map(|m| (m.width, m.height))
            .unwrap_or((1280, 720));
        let res = self.render_synthetic_frame(w, h);
        #[cfg(test)]
        if let Some(c) = &self.counters {
            if res.is_ok() {
                c.still_ok.fetch_add(1, Ordering::SeqCst);
            }
        }
        res
    }

    fn close(&mut self) {
        #[cfg(test)]
        if let Some(c) = &self.counters {
            c.close_calls.fetch_add(1, Ordering::SeqCst);
        }
        self.active_mode = None;
        self.connected = false;
    }

    fn is_connected(&self) -> bool {
        self.connected
    }

    fn set_max_frame_bytes(&mut self, max_bytes: usize) {
        self.max_frame_bytes = max_bytes.clamp(1, MAX_CAPTURE_FRAME_BYTES);
    }
}

pub fn preset_to_mode(preset: PreviewResolution) -> CameraMode {
    let (width, height) = match preset {
        PreviewResolution::P480 => (640, 480),
        PreviewResolution::P720 => (1280, 720),
        PreviewResolution::P1080 => (1920, 1080),
    };
    CameraMode {
        width,
        height,
        pixel_format: "GRAY8".to_string(),
        fps_num: 15,
        fps_den: 1,
    }
}

pub fn mock_camera_target() -> LiveCameraTarget {
    LiveCameraTarget {
        id: MockCameraSource::DEVICE_ID.to_string(),
        display_name: "MOCK Synthetic Garment Camera (No Hardware)".to_string(),
        kind: LiveCameraKind::MockSynthetic,
        modes: MockCameraSource::default_modes(),
    }
}

/// Discovers native cameras plus the always-available clearly labeled MOCK test source.
pub fn discover_live_cameras() -> (Vec<LiveCameraTarget>, Vec<String>) {
    let mut targets = Vec::new();
    let mut diags = Vec::new();

    #[cfg(target_os = "linux")]
    match scancad_capture_linux::list_linux_v4l2_cameras() {
        Ok(devs) => {
            if devs.is_empty() {
                diags.push(
                    "Linux V4L2: no /dev/video* cameras detected. Plug in a UVC webcam or select MOCK for rehearsal."
                        .to_string(),
                );
            }
            for d in devs {
                targets.push(LiveCameraTarget {
                    id: d.id,
                    display_name: d.display_name,
                    kind: LiveCameraKind::LinuxV4l2,
                    modes: d.modes,
                });
            }
        }
        Err(e) => {
            diags.push(format!("Linux V4L2 probe error: {e:?}"));
            diags.extend(diagnostics_for_error(&e));
        }
    }

    #[cfg(target_os = "windows")]
    match scancad_capture_windows::list_windows_uvc_cameras() {
        Ok(devs) => {
            if devs.is_empty() {
                diags.push(
                    "Windows Media Foundation: no UVC cameras detected. Check USB connection or Camera Privacy settings."
                        .to_string(),
                );
            }
            for d in devs {
                targets.push(LiveCameraTarget {
                    id: d.id,
                    display_name: d.display_name,
                    kind: LiveCameraKind::WindowsMediaFoundation,
                    modes: d.modes,
                });
            }
        }
        Err(e) => {
            diags.push(format!("Windows Media Foundation probe error: {e:?}"));
            diags.extend(diagnostics_for_error(&e));
        }
    }

    targets.push(mock_camera_target());
    (targets, diags)
}

pub fn diagnostics_for_error(err: &CaptureError) -> Vec<String> {
    match err {
        CaptureError::PermissionDenied(_) => vec![
            "Permission denied opening camera.".to_string(),
            "Linux: run `sudo usermod -aG video $USER` and log back in.".to_string(),
            "Windows: Settings -> Privacy & security -> Camera -> Allow desktop apps.".to_string(),
        ],
        CaptureError::DeviceBusy(_) => vec![
            "Camera is currently busy in another app (browser, Zoom, Cheese, Camera).".to_string(),
            "Close the other app or switch to a different camera device.".to_string(),
        ],
        CaptureError::NotFound(_) => vec![
            "Camera device node not found. Reconnect the USB cable and click Probe Devices."
                .to_string(),
        ],
        CaptureError::Disconnected(_) => vec![
            "Camera disconnected mid-stream. Automatic reconnect with backoff is active."
                .to_string(),
            "Check USB port power or avoid unpowered hubs.".to_string(),
        ],
        CaptureError::Timeout(_) => vec![
            "Timed out waiting for a frame. Try lowering preview resolution to 480p.".to_string(),
        ],
        CaptureError::NotSupported(msg) => vec![
            format!("Unsupported backend/format: {msg}"),
            "Use File Import, mounted MTP folder import, or a YUYV/GRAY8 UVC webcam.".to_string(),
        ],
        CaptureError::FrameTooLarge {
            got_bytes,
            max_bytes,
        } => vec![format!(
            "Frame size ({got_bytes} B) exceeded safety cap ({max_bytes} B). Select a lower resolution."
        )],
        CaptureError::CorruptImage(msg) => vec![format!(
            "Camera returned a corrupt or unreadable frame: {msg}. Try lowering resolution or reconnecting."
        )],
        CaptureError::Cancelled => vec!["Camera operation cancelled.".to_string()],
        CaptureError::Io(msg) => vec![format!("Camera I/O error: {msg}")],
    }
}

/// Persists a `CaptureFrame` atomically as binary PGM (`P5`) for immutable calibration/digitization.
pub fn write_capture_frame_pgm(frame: &CaptureFrame, out_path: &Path) -> Result<(), String> {
    let expected = (frame.width as usize)
        .checked_mul(frame.height as usize)
        .ok_or_else(|| "Frame dimensions overflowed.".to_string())?;
    if frame.bytes.len() < expected {
        return Err(format!(
            "Frame byte count ({}) shorter than {}x{} ({expected}).",
            frame.bytes.len(),
            frame.width,
            frame.height
        ));
    }
    let header = format!("P5\n{} {}\n255\n", frame.width, frame.height);
    let mut buf = Vec::with_capacity(header.len() + expected);
    buf.extend_from_slice(header.as_bytes());
    buf.extend_from_slice(&frame.bytes[..expected]);
    write_atomic(out_path, &buf)
        .map_err(|e| format!("Failed writing PGM {}: {e}", out_path.display()))
}

fn open_source(target: &LiveCameraTarget) -> Result<Box<dyn CaptureSource + Send>, CaptureError> {
    match target.kind {
        LiveCameraKind::MockSynthetic => Ok(Box::new(MockCameraSource::new())),
        LiveCameraKind::LinuxV4l2 => {
            #[cfg(target_os = "linux")]
            {
                let path = target.id.strip_prefix("v4l2:").unwrap_or(&target.id);
                Ok(Box::new(scancad_capture_linux::LinuxV4l2Camera::new(path)))
            }
            #[cfg(not(target_os = "linux"))]
            {
                Err(CaptureError::NotSupported(
                    "Linux V4L2 camera backend is only available on Linux.".to_string(),
                ))
            }
        }
        LiveCameraKind::WindowsMediaFoundation => {
            #[cfg(target_os = "windows")]
            {
                let idx = target
                    .id
                    .strip_prefix("mf:")
                    .and_then(|s| s.split(':').next())
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(0);
                Ok(Box::new(
                    scancad_capture_windows::WindowsMediaFoundationCamera::new(idx),
                ))
            }
            #[cfg(not(target_os = "windows"))]
            {
                Err(CaptureError::NotSupported(
                    "Windows Media Foundation camera backend is only available on Windows."
                        .to_string(),
                ))
            }
        }
    }
}

/// Non-blocking live stream controller backed by a bounded `sync_channel(2)`.
pub struct LiveStreamController {
    stop_flag: Option<Arc<AtomicBool>>,
    capture_flag: Option<Arc<AtomicBool>>,
    worker_exited: Option<Arc<AtomicBool>>,
    rx: Option<Receiver<LiveStreamEvent>>,
    worker: Option<JoinHandle<()>>,
    pub status: StreamStatus,
    pub active_target_label: String,
    pub frames_received: u64,
    pub last_message: String,
    pub last_diagnostics: Vec<String>,
    pub latest_preview: Option<CaptureFrame>,
    pub latest_capture: Option<CaptureFrame>,
}

impl Default for LiveStreamController {
    fn default() -> Self {
        Self {
            stop_flag: None,
            capture_flag: None,
            worker_exited: None,
            rx: None,
            worker: None,
            status: StreamStatus::Stopped,
            active_target_label: String::new(),
            frames_received: 0,
            last_message: "Live preview stopped.".to_string(),
            last_diagnostics: Vec::new(),
            latest_preview: None,
            latest_capture: None,
        }
    }
}

impl LiveStreamController {
    const DEFAULT_STOP_TIMEOUT: Duration = Duration::from_secs(5);

    pub fn start(&mut self, target: LiveCameraTarget, mode: CameraMode, low_resource: bool) {
        self.stop();
        let (tx, rx) = mpsc::sync_channel::<LiveStreamEvent>(2);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let capture_flag = Arc::new(AtomicBool::new(false));
        let worker_exited = Arc::new(AtomicBool::new(false));
        let stop_worker = Arc::clone(&stop_flag);
        let cap_worker = Arc::clone(&capture_flag);
        let exited_worker = Arc::clone(&worker_exited);

        let label = format!("{} [{}]", target.display_name, target.kind.label());
        self.active_target_label = label.clone();
        self.status = StreamStatus::Connecting;
        self.last_message = format!("Connecting to {label} at {}x{}...", mode.width, mode.height);
        self.last_diagnostics.clear();
        self.frames_received = 0;

        let worker = thread::spawn(move || {
            let _exit_guard = ExitFlagGuard(exited_worker);
            let src = match open_source(&target) {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.try_send(LiveStreamEvent::Status {
                        status: StreamStatus::Failed,
                        message: format!("Cannot open {}: {e:?}", target.display_name),
                        diagnostics: diagnostics_for_error(&e),
                    });
                    return;
                }
            };
            run_stream_loop(src, target, mode, low_resource, stop_worker, cap_worker, tx);
        });

        self.stop_flag = Some(stop_flag);
        self.capture_flag = Some(capture_flag);
        self.worker_exited = Some(worker_exited);
        self.rx = Some(rx);
        self.worker = Some(worker);
    }

    #[cfg(test)]
    pub fn start_custom_source(
        &mut self,
        source: Box<dyn CaptureSource + Send>,
        target: LiveCameraTarget,
        mode: CameraMode,
        low_resource: bool,
    ) {
        self.stop();
        let (tx, rx) = mpsc::sync_channel::<LiveStreamEvent>(2);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let capture_flag = Arc::new(AtomicBool::new(false));
        let worker_exited = Arc::new(AtomicBool::new(false));
        let stop_worker = Arc::clone(&stop_flag);
        let cap_worker = Arc::clone(&capture_flag);
        let exited_worker = Arc::clone(&worker_exited);
        self.active_target_label = target.display_name.clone();
        self.status = StreamStatus::Connecting;
        self.frames_received = 0;
        self.latest_preview = None;
        self.latest_capture = None;
        self.last_diagnostics.clear();
        let worker = thread::spawn(move || {
            let _exit_guard = ExitFlagGuard(exited_worker);
            run_stream_loop(
                source,
                target,
                mode,
                low_resource,
                stop_worker,
                cap_worker,
                tx,
            );
        });
        self.stop_flag = Some(stop_flag);
        self.capture_flag = Some(capture_flag);
        self.worker_exited = Some(worker_exited);
        self.rx = Some(rx);
        self.worker = Some(worker);
    }

    pub fn request_capture(&mut self) {
        if let Some(flag) = &self.capture_flag {
            flag.store(true, Ordering::SeqCst);
            self.last_message = "Still capture requested...".to_string();
        } else {
            self.last_message = "Start live preview before capturing a frame.".to_string();
        }
    }

    /// Signals cancellation, drops the receiver first to unblock any channel wait,
    /// and waits up to `timeout` for the worker thread to exit cleanly.
    pub fn stop_with_timeout(&mut self, timeout: Duration) -> Result<(), String> {
        if let Some(flag) = self.stop_flag.take() {
            flag.store(true, Ordering::SeqCst);
        }
        self.capture_flag = None;
        // Dropping rx before joining immediately disconnects the worker's SyncSender.
        self.rx = None;

        let exited_flag = self.worker_exited.take();
        let mut join_err = None;
        if let Some(worker) = self.worker.take() {
            let deadline = Instant::now() + timeout;
            if let Some(ref flag) = exited_flag {
                while !flag.load(Ordering::SeqCst) && Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(5));
                }
                if !flag.load(Ordering::SeqCst) {
                    let msg = format!(
                        "Camera worker did not terminate within {} ms.",
                        timeout.as_millis()
                    );
                    self.status = StreamStatus::Failed;
                    self.last_message = msg.clone();
                    self.last_diagnostics = vec![
                        "A camera driver or backend call stalled during shutdown.".to_string(),
                        "Disconnect/reconnect the USB camera or restart scanCAD.".to_string(),
                    ];
                    // Detach handle so Drop cannot deadlock indefinitely.
                    drop(worker);
                    return Err(msg);
                }
            }
            if worker.join().is_err() {
                join_err = Some("Camera worker thread panicked during shutdown.".to_string());
            }
        }

        if let Some(msg) = join_err {
            self.status = StreamStatus::Failed;
            self.last_message = msg.clone();
            return Err(msg);
        }
        if !matches!(self.status, StreamStatus::Failed) {
            self.status = StreamStatus::Stopped;
            self.last_message = "Live preview stopped.".to_string();
        }
        Ok(())
    }

    pub fn stop(&mut self) {
        let _ = self.stop_with_timeout(Self::DEFAULT_STOP_TIMEOUT);
    }

    pub fn has_worker(&self) -> bool {
        self.worker.is_some()
    }

    pub fn is_running(&self) -> bool {
        self.worker.is_some()
            && !matches!(self.status, StreamStatus::Stopped | StreamStatus::Failed)
    }

    /// Drains all queued events without blocking the UI thread.
    /// Returns `true` if a new preview frame arrived (caller should refresh GPU texture).
    pub fn poll(&mut self) -> bool {
        let Some(rx) = self.rx.as_ref() else {
            return false;
        };
        let mut preview_updated = false;
        loop {
            match rx.try_recv() {
                Ok(LiveStreamEvent::Status {
                    status,
                    message,
                    diagnostics,
                }) => {
                    self.status = status;
                    self.last_message = message;
                    self.last_diagnostics = diagnostics;
                }
                Ok(LiveStreamEvent::PreviewFrame(frame)) => {
                    self.frames_received += 1;
                    self.latest_preview = Some(frame);
                    preview_updated = true;
                }
                Ok(LiveStreamEvent::CapturedStill(frame)) => {
                    self.last_message = format!(
                        "Captured still {}×{} px from {}.",
                        frame.width, frame.height, frame.source_id
                    );
                    self.latest_capture = Some(frame);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if !matches!(self.status, StreamStatus::Failed) {
                        self.status = StreamStatus::Stopped;
                    }
                    self.rx = None;
                    break;
                }
            }
        }
        preview_updated
    }
}

impl Drop for LiveStreamController {
    fn drop(&mut self) {
        self.stop();
    }
}

struct ExitFlagGuard(Arc<AtomicBool>);

impl Drop for ExitFlagGuard {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

struct SourceCloseGuard(Box<dyn CaptureSource + Send>);

impl Drop for SourceCloseGuard {
    fn drop(&mut self) {
        self.0.close();
    }
}

fn sleep_interruptible(duration: Duration, stop_flag: &AtomicBool) {
    let deadline = Instant::now() + duration;
    while Instant::now() < deadline && !stop_flag.load(Ordering::SeqCst) {
        let remain = deadline.saturating_duration_since(Instant::now());
        thread::sleep(remain.min(Duration::from_millis(20)));
    }
}

fn run_stream_loop(
    source: Box<dyn CaptureSource + Send>,
    target: LiveCameraTarget,
    mode: CameraMode,
    low_resource: bool,
    stop_flag: Arc<AtomicBool>,
    capture_flag: Arc<AtomicBool>,
    tx: SyncSender<LiveStreamEvent>,
) {
    let frame_interval = if low_resource {
        Duration::from_millis(125) // ~8 FPS preview (lightweight for i3 / UHD 630)
    } else {
        Duration::from_millis(66) // ~15 FPS preview
    };
    let backoff_ms = [200u64, 500, 1000, 2000, 2000];
    const STILL_SEND_TIMEOUT: Duration = Duration::from_millis(500);

    // RAII guard ensures source.close() runs on every exit path, including open() errors and panics.
    let mut guard = SourceCloseGuard(source);

    if let Err(e) = guard.0.open(&target.id, &mode) {
        let _ = tx.try_send(LiveStreamEvent::Status {
            status: StreamStatus::Failed,
            message: format!("Failed to open {}: {e:?}", target.display_name),
            diagnostics: diagnostics_for_error(&e),
        });
        return;
    }

    let _ = tx.try_send(LiveStreamEvent::Status {
        status: StreamStatus::Streaming,
        message: format!(
            "Streaming {} [{}] at {}×{}.",
            target.display_name,
            target.kind.label(),
            mode.width,
            mode.height
        ),
        diagnostics: Vec::new(),
    });

    let mut consecutive_errors: u32 = 0;
    while !stop_flag.load(Ordering::SeqCst) {
        let tick_start = Instant::now();

        if capture_flag.swap(false, Ordering::SeqCst) {
            match guard.0.capture_still() {
                Ok(still) => {
                    // Never block unconditionally on a full bounded channel so stop()+join() cannot deadlock.
                    let send_deadline = Instant::now() + STILL_SEND_TIMEOUT;
                    let mut pending = Some(LiveStreamEvent::CapturedStill(still));
                    while let Some(ev) = pending.take() {
                        if stop_flag.load(Ordering::SeqCst) {
                            break;
                        }
                        match tx.try_send(ev) {
                            Ok(()) => break,
                            Err(mpsc::TrySendError::Full(returned)) => {
                                if Instant::now() >= send_deadline {
                                    // Drop stale still rather than pinning the worker if caller stopped polling.
                                    break;
                                }
                                pending = Some(returned);
                                thread::sleep(Duration::from_millis(10));
                            }
                            Err(mpsc::TrySendError::Disconnected(_)) => {
                                return;
                            }
                        }
                    }
                    consecutive_errors = 0;
                }
                Err(e) => {
                    consecutive_errors = consecutive_errors.saturating_add(1);
                    let _ = tx.try_send(LiveStreamEvent::Status {
                        status: StreamStatus::Reconnecting {
                            attempt: consecutive_errors,
                        },
                        message: format!("Still capture failed: {e:?}"),
                        diagnostics: diagnostics_for_error(&e),
                    });
                }
            }
        }

        if stop_flag.load(Ordering::SeqCst) {
            break;
        }

        match guard.0.capture_preview() {
            Ok(frame) => {
                if consecutive_errors > 0 {
                    consecutive_errors = 0;
                    let _ = tx.try_send(LiveStreamEvent::Status {
                        status: StreamStatus::Streaming,
                        message: format!("Reconnected to {}.", target.display_name),
                        diagnostics: Vec::new(),
                    });
                }
                // Bounded try_send drops stale previews instead of stalling the worker or leaking RAM.
                if let Err(mpsc::TrySendError::Disconnected(_)) =
                    tx.try_send(LiveStreamEvent::PreviewFrame(frame))
                {
                    break;
                }
            }
            Err(e) => {
                let recoverable = matches!(
                    e,
                    CaptureError::Disconnected(_)
                        | CaptureError::Timeout(_)
                        | CaptureError::DeviceBusy(_)
                        | CaptureError::Io(_)
                );
                if !recoverable || consecutive_errors as usize >= backoff_ms.len() {
                    let _ = tx.try_send(LiveStreamEvent::Status {
                        status: StreamStatus::Failed,
                        message: format!("Stream stopped after error: {e:?}"),
                        diagnostics: diagnostics_for_error(&e),
                    });
                    break;
                }
                let wait_ms = backoff_ms[consecutive_errors as usize];
                consecutive_errors += 1;
                let _ = tx.try_send(LiveStreamEvent::Status {
                    status: StreamStatus::Reconnecting {
                        attempt: consecutive_errors,
                    },
                    message: format!(
                        "Camera hiccup ({e:?}); retry {}/{} in {wait_ms} ms.",
                        consecutive_errors,
                        backoff_ms.len()
                    ),
                    diagnostics: diagnostics_for_error(&e),
                });
                sleep_interruptible(Duration::from_millis(wait_ms), &stop_flag);
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }
                let _ = guard.0.open(&target.id, &mode);
                continue;
            }
        }

        let elapsed = tick_start.elapsed();
        if elapsed < frame_interval {
            sleep_interruptible(frame_interval - elapsed, &stop_flag);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scancad_capture::decode_image_file_to_grayscale;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            let pid = std::process::id();
            let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::SeqCst);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!("scancad_{label}_{pid}_{seq}_{nanos}"));
            std::fs::create_dir_all(&dir).expect("create isolated test temp dir");
            Self(dir)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn mock_stream_starts_streams_captures_switches_and_stops_cleanly() {
        let mut ctrl = LiveStreamController::default();
        let target = mock_camera_target();
        ctrl.start(
            target.clone(),
            preset_to_mode(PreviewResolution::P480),
            true,
        );

        let deadline = Instant::now() + Duration::from_secs(3);
        while ctrl.frames_received < 2 && Instant::now() < deadline {
            ctrl.poll();
            thread::sleep(Duration::from_millis(20));
        }
        assert!(ctrl.frames_received >= 1, "expected live mock frames");
        assert!(ctrl.latest_preview.is_some());

        ctrl.request_capture();
        let cap_deadline = Instant::now() + Duration::from_secs(3);
        while ctrl.latest_capture.is_none() && Instant::now() < cap_deadline {
            ctrl.poll();
            thread::sleep(Duration::from_millis(20));
        }
        let still = ctrl.latest_capture.clone().expect("still captured");
        assert_eq!((still.width, still.height), (640, 480));

        // Switch resolution cleanly
        ctrl.start(target, preset_to_mode(PreviewResolution::P720), false);
        ctrl.request_capture();
        let sw_deadline = Instant::now() + Duration::from_secs(3);
        loop {
            ctrl.poll();
            if let Some(f) = &ctrl.latest_capture {
                if f.width == 1280 && f.height == 720 {
                    break;
                }
            }
            assert!(Instant::now() < sw_deadline, "switch capture timed out");
            thread::sleep(Duration::from_millis(20));
        }
        ctrl.stop_with_timeout(Duration::from_secs(2))
            .expect("worker stopped cleanly");
        assert!(!ctrl.is_running());
        assert!(!ctrl.has_worker());
    }

    #[test]
    fn stream_recovers_from_transient_disconnect_and_saves_pgm() {
        let t0 = Instant::now();
        let counters = Arc::new(MockCameraCounters::default());
        let flaky = Box::new(
            MockCameraSource::new()
                .with_transient_failures(2)
                .with_counters(Arc::clone(&counters)),
        );
        let mut ctrl = LiveStreamController::default();

        eprintln!("[checkpoint 1/7] starting flaky mock stream (2 injected disconnects)");
        ctrl.start_custom_source(
            flaky,
            mock_camera_target(),
            preset_to_mode(PreviewResolution::P480),
            true,
        );

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut saw_reconnecting = false;
        while ctrl.frames_received < 1 && Instant::now() < deadline {
            ctrl.poll();
            if matches!(ctrl.status, StreamStatus::Reconnecting { .. }) {
                saw_reconnecting = true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        eprintln!(
            "[checkpoint 2/7] after {:?}: frames={} opens={} err={} ok={} reconnecting={}",
            t0.elapsed(),
            ctrl.frames_received,
            counters.open_calls.load(Ordering::SeqCst),
            counters.preview_err.load(Ordering::SeqCst),
            counters.preview_ok.load(Ordering::SeqCst),
            saw_reconnecting
        );
        assert!(
            ctrl.frames_received >= 1,
            "expected stream recovery after 2 transient disconnects"
        );
        assert!(
            counters.open_calls.load(Ordering::SeqCst) >= 3,
            "expected initial open + 2 reconnect opens"
        );
        assert_eq!(counters.preview_err.load(Ordering::SeqCst), 2);
        assert!(counters.preview_ok.load(Ordering::SeqCst) >= 1);

        eprintln!("[checkpoint 3/7] requesting still capture after recovery");
        ctrl.request_capture();
        let cap_deadline = Instant::now() + Duration::from_secs(3);
        while ctrl.latest_capture.is_none() && Instant::now() < cap_deadline {
            ctrl.poll();
            thread::sleep(Duration::from_millis(20));
        }
        let still = ctrl
            .latest_capture
            .clone()
            .expect("still captured after recovery");
        assert!(counters.still_ok.load(Ordering::SeqCst) >= 1);

        eprintln!("[checkpoint 4/7] saving PGM atomically to isolated temp dir");
        let tmp_dir = TempDirGuard::new("cam_recovery");
        let tmp = tmp_dir.path().join("recovered_still.pgm");
        write_capture_frame_pgm(&still, &tmp).expect("save pgm");
        assert!(tmp.exists(), "saved PGM must exist");

        eprintln!("[checkpoint 5/7] decoding saved PGM roundtrip");
        let decoded = decode_image_file_to_grayscale(&tmp).expect("decode saved pgm");
        assert_eq!((decoded.width, decoded.height), (still.width, still.height));

        eprintln!("[checkpoint 6/7] requesting stop with bounded timeout");
        ctrl.stop_with_timeout(Duration::from_secs(2))
            .expect("worker must exit promptly");
        assert!(!ctrl.is_running());
        assert!(!ctrl.has_worker());

        eprintln!("[checkpoint 7/7] verifying resource cleanup (close_calls >= 1)");
        assert!(
            counters.close_calls.load(Ordering::SeqCst) >= 1,
            "expected source.close() to be called on shutdown"
        );
        eprintln!("[checkpoint DONE] total elapsed {:?}", t0.elapsed());
    }

    #[test]
    fn stop_interrupts_reconnect_backoff_promptly() {
        let counters = Arc::new(MockCameraCounters::default());
        let flaky = Box::new(
            MockCameraSource::new()
                .with_transient_failures(5)
                .with_counters(Arc::clone(&counters)),
        );
        let mut ctrl = LiveStreamController::default();
        ctrl.start_custom_source(
            flaky,
            mock_camera_target(),
            preset_to_mode(PreviewResolution::P480),
            true,
        );
        let deadline = Instant::now() + Duration::from_secs(2);
        while counters.preview_err.load(Ordering::SeqCst) < 2 && Instant::now() < deadline {
            ctrl.poll();
            thread::sleep(Duration::from_millis(15));
        }
        let opens_before_stop = counters.open_calls.load(Ordering::SeqCst);
        let stop_start = Instant::now();
        ctrl.stop_with_timeout(Duration::from_secs(1))
            .expect("stop must interrupt backoff promptly");
        assert!(
            stop_start.elapsed() < Duration::from_millis(500),
            "expected fast interruptible stop, took {:?}",
            stop_start.elapsed()
        );
        assert_eq!(
            counters.open_calls.load(Ordering::SeqCst),
            opens_before_stop,
            "must not call open() again after stop_flag is set"
        );
        assert_eq!(counters.close_calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn still_capture_with_unpolled_full_channel_does_not_deadlock() {
        let counters = Arc::new(MockCameraCounters::default());
        let src = Box::new(MockCameraSource::new().with_counters(Arc::clone(&counters)));
        let mut ctrl = LiveStreamController::default();
        ctrl.start_custom_source(
            src,
            mock_camera_target(),
            preset_to_mode(PreviewResolution::P480),
            false,
        );
        // Deliberately DO NOT call ctrl.poll() so sync_channel(2) fills completely.
        ctrl.request_capture();
        thread::sleep(Duration::from_millis(300));
        ctrl.stop_with_timeout(Duration::from_secs(2))
            .expect("stop must never deadlock on full bounded channel");
        assert!(!ctrl.has_worker());
        assert_eq!(counters.close_calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn mock_source_releases_resources_on_open_error() {
        let counters = Arc::new(MockCameraCounters::default());
        let src = Box::new(
            MockCameraSource::new()
                .with_fail_on_open(true)
                .with_counters(Arc::clone(&counters)),
        );
        let mut ctrl = LiveStreamController::default();
        ctrl.start_custom_source(
            src,
            mock_camera_target(),
            preset_to_mode(PreviewResolution::P480),
            true,
        );
        let deadline = Instant::now() + Duration::from_secs(2);
        while !matches!(ctrl.status, StreamStatus::Failed) && Instant::now() < deadline {
            ctrl.poll();
            thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(ctrl.status, StreamStatus::Failed);
        ctrl.stop_with_timeout(Duration::from_secs(1))
            .expect("clean shutdown after open failure");
        assert_eq!(counters.close_calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn diagnostics_explain_permission_and_busy_errors() {
        let perm = diagnostics_for_error(&CaptureError::PermissionDenied("EACCES".into()));
        assert!(perm.iter().any(|s| s.contains("video")));
        assert!(perm.iter().any(|s| s.contains("Privacy")));
        let busy = diagnostics_for_error(&CaptureError::DeviceBusy("EBUSY".into()));
        assert!(busy.iter().any(|s| s.to_lowercase().contains("busy")));
    }
}
