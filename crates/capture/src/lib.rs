#![forbid(unsafe_code)]
//! Modular capture interface (`CaptureSource`) with zero GUI dependencies.
//!
//! File import (JPEG/PNG copied from Android M20 MTP, DSLR SD card, or local folders)
//! works independently of network, USB debugging, or camera drivers.

pub mod backend_linux;
pub mod backend_windows;
pub mod device;
pub mod file;

pub use device::{CameraMode, CaptureError, CaptureFrame, CaptureSource, DeviceInfo, MockCaptureSource};
pub use file::{MAX_IMAGE_PIXELS, ImageFormat, inspect_image_header};
