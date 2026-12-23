//! Contour hierarchy & overlap rejection adapters.
//! Full OpenCV `findContours` + subpixel refinement scheduled in P2-T04 (`opencv-vision` feature).

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContourRejectReason {
    TouchesBorder,
    OverlappingPieces,
    BelowAreaThreshold,
    OpenCvFeatureDisabled,
}
