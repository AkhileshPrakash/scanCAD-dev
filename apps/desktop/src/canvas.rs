//! Scalable mm CAD canvas with cursor-anchored zoom, pan, rulers, non-destructive snap,
//! and accessible geometry palette bound to independent Black / Grey / White backgrounds.

use scancad_pattern_core::{CanvasBackground, DisplayUnit, GeometryPalette, WorldPointMm};

#[derive(Debug, Clone)]
pub struct CanvasViewport {
    pub center_x_mm: f64,
    pub center_y_mm: f64,
    pub px_per_mm: f64,
    pub viewport_w_px: f64,
    pub viewport_h_px: f64,
    pub background: CanvasBackground,
    pub display_unit: DisplayUnit,
    pub show_grid: bool,
    pub show_rulers: bool,
    pub snap_enabled: bool,
    pub snap_grid_mm: f64,
    pub photo_overlay_opacity: f32,
}

impl Default for CanvasViewport {
    fn default() -> Self {
        Self {
            center_x_mm: 50.0,
            center_y_mm: 100.0,
            px_per_mm: 2.0,
            viewport_w_px: 1000.0,
            viewport_h_px: 700.0,
            background: CanvasBackground::Grey,
            display_unit: DisplayUnit::Mm,
            show_grid: true,
            show_rulers: true,
            snap_enabled: false,
            snap_grid_mm: 1.0,
            photo_overlay_opacity: 0.35,
        }
    }
}

impl CanvasViewport {
    pub fn palette(&self) -> GeometryPalette {
        GeometryPalette::for_background(self.background)
    }

    pub fn world_to_screen(&self, p: WorldPointMm) -> (f64, f64) {
        let sx = (p.x - self.center_x_mm) * self.px_per_mm + self.viewport_w_px * 0.5;
        let sy = (self.center_y_mm - p.y) * self.px_per_mm + self.viewport_h_px * 0.5;
        (sx, sy)
    }

    pub fn screen_to_world(&self, sx: f64, sy: f64) -> WorldPointMm {
        let wx = (sx - self.viewport_w_px * 0.5) / self.px_per_mm + self.center_x_mm;
        let wy = self.center_y_mm - (sy - self.viewport_h_px * 0.5) / self.px_per_mm;
        WorldPointMm { x: wx, y: wy }
    }

    /// Zooms smoothly while keeping the world point under cursor `(sx, sy)` anchored.
    pub fn zoom_at_cursor(&mut self, sx: f64, sy: f64, factor: f64) {
        let before = self.screen_to_world(sx, sy);
        self.px_per_mm = (self.px_per_mm * factor).clamp(0.1, 40.0);
        let after = self.screen_to_world(sx, sy);
        self.center_x_mm += before.x - after.x;
        self.center_y_mm += before.y - after.y;
    }

    /// Applies visual grid snapping ONLY when operator explicitly enables snap while dragging.
    pub fn maybe_snap(&self, p: WorldPointMm) -> WorldPointMm {
        if !self.snap_enabled || self.snap_grid_mm <= 0.0 {
            return p;
        }
        let step = self.snap_grid_mm;
        WorldPointMm {
            x: (p.x / step).round() * step,
            y: (p.y / step).round() * step,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_at_cursor_keeps_world_point_anchored() {
        let mut vp = CanvasViewport::default();
        let before = vp.screen_to_world(720.0, 260.0);
        vp.zoom_at_cursor(720.0, 260.0, 2.0);
        let after = vp.screen_to_world(720.0, 260.0);
        assert!(before.distance_mm(after) < 1e-6);
    }
}
