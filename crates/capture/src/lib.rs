#![forbid(unsafe_code)]
//! Modular capture interface (`CaptureSource`) with zero GUI dependencies.
//!
//! File import (JPEG/PNG copied from Android M20 MTP, DSLR SD card, or local folders)
//! works independently of network, USB debugging, or camera drivers.

pub mod backend_linux;
pub mod backend_windows;
pub mod decode;
pub mod device;
pub mod exif;
pub mod file;
pub mod mtp;
pub mod session;
pub mod sha256;

pub use decode::{
    decode_image_file_to_grayscale, decode_image_to_grayscale, parse_pgm_grayscale,
    parse_png_exif_orientation, DecodedGrayscale, DecodedImageFormat, MAX_DECODE_DIMENSION_PX,
    MAX_DECODE_MEMORY_BYTES,
};
pub use device::{
    CameraMode, CaptureController, CaptureError, CaptureFrame, CaptureSource, DeviceInfo,
    MockCaptureSource, MAX_CAPTURE_FRAME_BYTES,
};
pub use exif::{
    normalize_exif_buffer, oriented_dimensions, parse_jpeg_exif_orientation,
    scan_image_import_folder,
};
pub use file::{inspect_image_header, ImageFormat, MAX_IMAGE_PIXELS};
pub use mtp::{
    import_folder_immutably, samsung_m20_mtp_guide, ImportedMediaRecord, MtpDeviceInfo,
    MtpImportOptions, MtpImportReport,
};
pub use session::{
    android_mtp_import_steps, next_reconnect_state, select_native_still_mode, select_preview_mode,
    BatchCaptureQueue, CaptureSessionConfig, CaptureTriggerMode, ConnectionState,
    PreviewResolution, StabilityGate,
};
pub use sha256::{sha256_bytes, sha256_hex};
