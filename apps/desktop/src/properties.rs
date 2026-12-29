//! Piece metadata, per-edge seam allowance confirmation table, textile feature ledger,
//! and raw-vs-edited contour comparison state.

use scancad_geometry::{compare_contours_mm, OverlayComparison};
use scancad_pattern_core::{EdgeZone, PatternPiece, SeamAllowanceEdge};

#[derive(Debug, Clone)]
pub struct PropertiesPanelState {
    pub show_proposed_features: bool,
    pub show_raw_vs_edited_summary: bool,
    pub draft_sa_edge_index: usize,
    pub draft_sa_zone: EdgeZone,
    pub draft_sa_mm_text: String,
    pub draft_sa_confirmed: bool,
    pub last_comparison: Option<OverlayComparison>,
}

impl Default for PropertiesPanelState {
    fn default() -> Self {
        Self {
            show_proposed_features: true,
            show_raw_vs_edited_summary: true,
            draft_sa_edge_index: 0,
            draft_sa_zone: EdgeZone::Side,
            draft_sa_mm_text: "10.0".to_string(),
            draft_sa_confirmed: false,
            last_comparison: None,
        }
    }
}

impl PropertiesPanelState {
    /// Builds an explicit per-edge seam allowance record (never auto-confirmed).
    pub fn build_sa_entry(&self) -> Result<SeamAllowanceEdge, String> {
        let trimmed = self.draft_sa_mm_text.trim();
        let allowance_mm = if trimmed.is_empty() {
            None
        } else {
            let val = trimmed
                .parse::<f64>()
                .map_err(|_| format!("Invalid seam allowance number '{trimmed}'"))?;
            if !val.is_finite() || val < 0.0 || val > 100.0 {
                return Err("Seam allowance must be between 0.0 and 100.0 mm.".to_string());
            }
            Some(val)
        };
        Ok(SeamAllowanceEdge {
            edge_index: self.draft_sa_edge_index,
            zone: self.draft_sa_zone,
            allowance_mm,
            confirmed: self.draft_sa_confirmed,
        })
    }

    /// Computes live raw-vs-edited deviation summary for the currently selected piece.
    pub fn refresh_comparison(&mut self, piece: &PatternPiece) {
        let edited = piece.cut_boundary.vertices();
        self.last_comparison = compare_contours_mm(&piece.raw_contour, &edited);
    }
}
