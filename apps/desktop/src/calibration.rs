//! Calibration wizard state: board presets, manual/fiducial corner correspondences,
//! held-out check residuals, and lens drift history log.

use scancad_calibration::{solve_homography_least_squares, CharucoBoardConfig, DriftLogEntry};
use scancad_pattern_core::{CaptureTransform, CheckDistance, PixelPoint, WorldPointMm};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationBoardPreset {
    A4Compact,
    A3Standard,
    TableLarge,
    Custom,
}

#[derive(Debug, Clone)]
pub struct CalibrationPanelState {
    pub show_residual_overlay: bool,
    pub preset: CalibrationBoardPreset,
    pub board_config: CharucoBoardConfig,
    pub corner_pairs: Vec<(PixelPoint, WorldPointMm)>,
    pub heldout_checks: Vec<CheckDistance>,
    pub last_transform: Option<CaptureTransform>,
    pub drift_log: Vec<DriftLogEntry>,
    pub status_message: String,
}

impl Default for CalibrationPanelState {
    fn default() -> Self {
        Self {
            show_residual_overlay: true,
            preset: CalibrationBoardPreset::A3Standard,
            board_config: CharucoBoardConfig::default(),
            corner_pairs: Vec::new(),
            heldout_checks: Vec::new(),
            last_transform: None,
            drift_log: Vec::new(),
            status_message: "Print calibration sheet at 100% scale and measure the 100.0 mm check bar before solving.".to_string(),
        }
    }
}

impl CalibrationPanelState {
    pub fn apply_preset(&mut self, preset: CalibrationBoardPreset) {
        self.preset = preset;
        match preset {
            CalibrationBoardPreset::A4Compact => {
                self.board_config.squares_x = 8;
                self.board_config.squares_y = 5;
                self.board_config.square_size_mm = 30.0;
                self.board_config.marker_size_mm = 22.0;
            }
            CalibrationBoardPreset::A3Standard => {
                self.board_config.squares_x = 10;
                self.board_config.squares_y = 7;
                self.board_config.square_size_mm = 35.0;
                self.board_config.marker_size_mm = 26.0;
            }
            CalibrationBoardPreset::TableLarge => {
                self.board_config.squares_x = 14;
                self.board_config.squares_y = 9;
                self.board_config.square_size_mm = 40.0;
                self.board_config.marker_size_mm = 30.0;
            }
            CalibrationBoardPreset::Custom => {}
        }
    }

    pub fn add_correspondence(&mut self, px: PixelPoint, world: WorldPointMm) {
        self.corner_pairs.push((px, world));
    }

    pub fn clear_correspondences(&mut self) {
        self.corner_pairs.clear();
        self.heldout_checks.clear();
        self.last_transform = None;
        self.status_message = "Cleared calibration correspondences.".to_string();
    }

    pub fn solve_now(&mut self, id: &str, source_id: Option<String>) -> CaptureTransform {
        let tr =
            solve_homography_least_squares(id, source_id, &self.corner_pairs, &self.heldout_checks);
        self.status_message = tr.reason.clone();
        self.last_transform = Some(tr.clone());
        tr
    }
}
