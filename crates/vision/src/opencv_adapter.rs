//! Optional audited OpenCV 4.x vision adapter boundary (`opencv-vision` Cargo feature).
//! Pure-Rust segmentation and contour extraction always remain available offline without C++ linking.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenCvVisionCapabilities {
    pub enabled: bool,
    pub subpixel_contour_refine: bool,
    pub adaptive_threshold: bool,
    pub note: &'static str,
}

pub fn opencv_vision_capabilities() -> OpenCvVisionCapabilities {
    OpenCvVisionCapabilities {
        enabled: cfg!(feature = "opencv-vision"),
        subpixel_contour_refine: cfg!(feature = "opencv-vision"),
        adaptive_threshold: cfg!(feature = "opencv-vision"),
        note: if cfg!(feature = "opencv-vision") {
            "Feature enabled; link audited OpenCV 4.x crate version from UPSTREAM_LOCK.json on native runner."
        } else {
            "Disabled in default pure-Rust build; using deterministic pure-Rust segmentation & Moore tracing."
        },
    }
}
