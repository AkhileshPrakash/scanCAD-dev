//! Scalable mm CAD canvas with zoom/pan/rulers/snaps (scheduled P5-T03).
pub struct CanvasViewport {
    pub center_x_mm: f64,
    pub center_y_mm: f64,
    pub px_per_mm: f64,
}
