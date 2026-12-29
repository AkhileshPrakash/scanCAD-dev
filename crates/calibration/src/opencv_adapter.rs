//! Optional audited OpenCV 4.x calibration adapter boundary (`opencv-calib` Cargo feature).
//! Enables ArUco dictionary marker detection, ChArUco corner refinement, and camera calibration
//! on native Ubuntu/Windows builds once `UPSTREAM_LOCK.json` locks audited crate versions.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenCvCalibCapabilities {
    pub enabled: bool,
    pub aruco_detection: bool,
    pub charuco_intrinsics: bool,
    pub note: &'static str,
}

pub fn opencv_calib_capabilities() -> OpenCvCalibCapabilities {
    OpenCvCalibCapabilities {
        enabled: cfg!(feature = "opencv-calib"),
        aruco_detection: cfg!(feature = "opencv-calib"),
        charuco_intrinsics: cfg!(feature = "opencv-calib"),
        note: if cfg!(feature = "opencv-calib") {
            "Feature enabled; link audited OpenCV 4.x bindings from UPSTREAM_LOCK.json on native runner."
        } else {
            "Disabled in default pure-Rust build; using manual/fiducial least-squares planar homography."
        },
    }
}
