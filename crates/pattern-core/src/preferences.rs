//! UI preferences, workspace backgrounds, customizable shortcuts, and
//! WCAG contrast verification for geometry colors across all canvas themes.

use std::collections::BTreeMap;

use crate::units::DisplayUnit;

/// Application chrome theme (default Dark with Light toggle).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UiTheme {
    #[default]
    Dark,
    Light,
}

/// Independent CAD workspace canvas background (independent of UI chrome theme).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CanvasBackground {
    Black,
    #[default]
    Grey,
    White,
}

impl CanvasBackground {
    pub fn rgb(self) -> Rgb {
        match self {
            CanvasBackground::Black => Rgb::new(13, 15, 18), // #0D0F12
            CanvasBackground::Grey => Rgb::new(58, 63, 71),  // #3A3F47
            CanvasBackground::White => Rgb::new(245, 246, 248), // #F5F6F8
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CanvasBackground::Black => "Black",
            CanvasBackground::Grey => "Grey",
            CanvasBackground::White => "White",
        }
    }
}

/// Beginner guided stepper vs experienced dockable CAD workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OperatingMode {
    #[default]
    Guided,
    Advanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Relative luminance per WCAG 2.1 (sRGB linearized).
    pub fn relative_luminance(self) -> f64 {
        fn channel(c: u8) -> f64 {
            let s = f64::from(c) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }

    /// Contrast ratio in `[1.0, 21.0]`. Graphical CAD UI objects target `>= 3.0`.
    pub fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }
}

/// Accessible geometry overlay palette adapted per workspace background.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GeometryPalette {
    pub raw_contour: Rgb,
    pub cut_boundary: Rgb,
    pub sew_boundary: Rgb,
    pub seam_allowance: Rgb,
    pub confirmed_feature: Rgb,
    pub proposed_feature: Rgb,
    pub validation_error: Rgb,
    pub grain_and_fold: Rgb,
    pub ruler_text: Rgb,
}

impl GeometryPalette {
    /// Returns high-contrast semantic colors tuned specifically for `bg`.
    pub fn for_background(bg: CanvasBackground) -> Self {
        match bg {
            CanvasBackground::Black | CanvasBackground::Grey => Self {
                raw_contour: Rgb::new(190, 198, 210),
                cut_boundary: Rgb::new(56, 232, 180),
                sew_boundary: Rgb::new(110, 192, 255),
                seam_allowance: Rgb::new(145, 212, 255),
                confirmed_feature: Rgb::new(255, 214, 70),
                proposed_feature: Rgb::new(255, 168, 76),
                validation_error: Rgb::new(255, 118, 118),
                grain_and_fold: Rgb::new(230, 152, 255),
                ruler_text: Rgb::new(232, 236, 242),
            },
            CanvasBackground::White => Self {
                raw_contour: Rgb::new(72, 80, 94),
                cut_boundary: Rgb::new(9, 118, 86),
                sew_boundary: Rgb::new(18, 84, 156),
                seam_allowance: Rgb::new(34, 102, 178),
                confirmed_feature: Rgb::new(132, 86, 0),
                proposed_feature: Rgb::new(166, 68, 0),
                validation_error: Rgb::new(178, 28, 28),
                grain_and_fold: Rgb::new(118, 30, 152),
                ruler_text: Rgb::new(27, 31, 39),
            },
        }
    }

    pub fn named_colors(self) -> [(&'static str, Rgb); 9] {
        [
            ("raw_contour", self.raw_contour),
            ("cut_boundary", self.cut_boundary),
            ("sew_boundary", self.sew_boundary),
            ("seam_allowance", self.seam_allowance),
            ("confirmed_feature", self.confirmed_feature),
            ("proposed_feature", self.proposed_feature),
            ("validation_error", self.validation_error),
            ("grain_and_fold", self.grain_and_fold),
            ("ruler_text", self.ruler_text),
        ]
    }
}

/// Persisted dockable panel layout configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelLayout {
    pub left_panel_open: bool,
    pub right_panel_open: bool,
    pub bottom_status_open: bool,
    pub left_panel_width_px: f32,
    pub right_panel_width_px: f32,
    pub full_screen_canvas: bool,
    pub show_grid: bool,
    pub show_rulers: bool,
    pub show_raw_overlay: bool,
    pub photo_overlay_opacity: f32,
    pub snap_enabled: bool,
}

impl Default for PanelLayout {
    fn default() -> Self {
        Self {
            left_panel_open: true,
            right_panel_open: true,
            bottom_status_open: true,
            left_panel_width_px: 260.0,
            right_panel_width_px: 290.0,
            full_screen_canvas: false,
            show_grid: true,
            show_rulers: true,
            show_raw_overlay: true,
            photo_overlay_opacity: 0.35,
            snap_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShortcutAction {
    NewProject,
    OpenProject,
    SaveProject,
    ExportDialog,
    Undo,
    Redo,
    CaptureStill,
    FitAll,
    ToggleFullScreen,
    ToggleGrid,
    ToggleRulers,
    ToggleTheme,
    ToggleOperatingMode,
    SelectTool,
    TraceTool,
    NodeTool,
    MeasureTool,
}

impl ShortcutAction {
    pub fn key_name(self) -> &'static str {
        match self {
            Self::NewProject => "new_project",
            Self::OpenProject => "open_project",
            Self::SaveProject => "save_project",
            Self::ExportDialog => "export_dialog",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::CaptureStill => "capture_still",
            Self::FitAll => "fit_all",
            Self::ToggleFullScreen => "toggle_fullscreen",
            Self::ToggleGrid => "toggle_grid",
            Self::ToggleRulers => "toggle_rulers",
            Self::ToggleTheme => "toggle_theme",
            Self::ToggleOperatingMode => "toggle_mode",
            Self::SelectTool => "tool_select",
            Self::TraceTool => "tool_trace",
            Self::NodeTool => "tool_node",
            Self::MeasureTool => "tool_measure",
        }
    }
}

/// Customizable keyboard shortcut binding map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutMap {
    bindings: BTreeMap<ShortcutAction, String>,
}

impl Default for ShortcutMap {
    fn default() -> Self {
        let mut bindings = BTreeMap::new();
        bindings.insert(ShortcutAction::NewProject, "Ctrl+N".to_string());
        bindings.insert(ShortcutAction::OpenProject, "Ctrl+O".to_string());
        bindings.insert(ShortcutAction::SaveProject, "Ctrl+S".to_string());
        bindings.insert(ShortcutAction::ExportDialog, "Ctrl+E".to_string());
        bindings.insert(ShortcutAction::Undo, "Ctrl+Z".to_string());
        bindings.insert(ShortcutAction::Redo, "Ctrl+Y".to_string());
        bindings.insert(ShortcutAction::CaptureStill, "Space".to_string());
        bindings.insert(ShortcutAction::FitAll, "Ctrl+0".to_string());
        bindings.insert(ShortcutAction::ToggleFullScreen, "F11".to_string());
        bindings.insert(ShortcutAction::ToggleGrid, "G".to_string());
        bindings.insert(ShortcutAction::ToggleRulers, "R".to_string());
        bindings.insert(ShortcutAction::ToggleTheme, "Ctrl+Shift+T".to_string());
        bindings.insert(ShortcutAction::ToggleOperatingMode, "Ctrl+M".to_string());
        bindings.insert(ShortcutAction::SelectTool, "1".to_string());
        bindings.insert(ShortcutAction::TraceTool, "2".to_string());
        bindings.insert(ShortcutAction::NodeTool, "3".to_string());
        bindings.insert(ShortcutAction::MeasureTool, "4".to_string());
        Self { bindings }
    }
}

impl ShortcutMap {
    pub fn get(&self, action: ShortcutAction) -> Option<&str> {
        self.bindings.get(&action).map(String::as_str)
    }

    /// Rebinds `action` to `combo`, returning `Err` if another action already uses it.
    pub fn rebind(
        &mut self,
        action: ShortcutAction,
        combo: impl Into<String>,
    ) -> Result<(), String> {
        let combo = combo.into().trim().to_string();
        if combo.is_empty() {
            return Err("Shortcut binding cannot be empty.".to_string());
        }
        if let Some((other, _)) = self
            .bindings
            .iter()
            .find(|(k, v)| **k != action && v.eq_ignore_ascii_case(&combo))
        {
            return Err(format!(
                "Shortcut '{}' is already assigned to '{}'.",
                combo,
                other.key_name()
            ));
        }
        self.bindings.insert(action, combo);
        Ok(())
    }

    pub fn entries(&self) -> impl Iterator<Item = (&ShortcutAction, &String)> {
        self.bindings.iter()
    }
}

/// Complete operator session preferences persisted across restarts.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionPreferences {
    pub ui_theme: UiTheme,
    pub canvas_background: CanvasBackground,
    pub operating_mode: OperatingMode,
    pub display_unit: DisplayUnit,
    pub ui_font_scale: f32,
    pub high_contrast_geometry: bool,
    pub autosave_interval_secs: u64,
    pub backup_retention_count: usize,
    pub max_undo_depth: usize,
    pub max_inactive_tab_thumb_bytes: usize,
    pub default_storage_root: String,
    pub layout: PanelLayout,
    pub shortcuts: ShortcutMap,
}

impl Default for SessionPreferences {
    fn default() -> Self {
        Self {
            ui_theme: UiTheme::Dark,
            canvas_background: CanvasBackground::Grey,
            operating_mode: OperatingMode::Guided,
            display_unit: DisplayUnit::Mm,
            ui_font_scale: 1.0,
            high_contrast_geometry: false,
            autosave_interval_secs: 60,
            backup_retention_count: 10,
            max_undo_depth: 64,
            max_inactive_tab_thumb_bytes: 2 * 1024 * 1024, // 2 MiB cap per inactive tab
            default_storage_root: "scanCAD_projects".to_string(),
            layout: PanelLayout::default(),
            shortcuts: ShortcutMap::default(),
        }
    }
}

impl SessionPreferences {
    pub fn clamp_safe_bounds(&mut self) {
        self.ui_font_scale = self.ui_font_scale.clamp(0.9, 1.4);
        self.layout.left_panel_width_px = self.layout.left_panel_width_px.clamp(180.0, 480.0);
        self.layout.right_panel_width_px = self.layout.right_panel_width_px.clamp(220.0, 520.0);
        self.layout.photo_overlay_opacity = self.layout.photo_overlay_opacity.clamp(0.0, 1.0);
        self.autosave_interval_secs = self.autosave_interval_secs.clamp(10, 3600);
        self.backup_retention_count = self.backup_retention_count.clamp(1, 200);
        self.max_undo_depth = self.max_undo_depth.clamp(10, 200);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_palette_meets_wcag_graphical_contrast_on_all_backgrounds() {
        for bg in [
            CanvasBackground::Black,
            CanvasBackground::Grey,
            CanvasBackground::White,
        ] {
            let bg_rgb = bg.rgb();
            let palette = GeometryPalette::for_background(bg);
            for (name, fg) in palette.named_colors() {
                let ratio = fg.contrast_ratio(bg_rgb);
                assert!(
                    ratio >= 3.0,
                    "Contrast too low for {} ({}) on {} ({}): {:.2}",
                    name,
                    fg.hex(),
                    bg.label(),
                    bg_rgb.hex(),
                    ratio
                );
            }
            assert!(
                palette.ruler_text.contrast_ratio(bg_rgb) >= 4.5,
                "Ruler text must meet 4.5:1 text contrast on {}",
                bg.label()
            );
        }
    }

    #[test]
    fn shortcut_rebind_rejects_conflicts_and_empty() {
        let mut map = ShortcutMap::default();
        assert!(map.rebind(ShortcutAction::ToggleGrid, "   ").is_err());
        assert!(map.rebind(ShortcutAction::ToggleGrid, "Ctrl+S").is_err());
        assert!(map.rebind(ShortcutAction::ToggleGrid, "Shift+G").is_ok());
        assert_eq!(map.get(ShortcutAction::ToggleGrid), Some("Shift+G"));
    }

    #[test]
    fn preferences_clamp_safe_bounds() {
        let mut prefs = SessionPreferences {
            ui_font_scale: 9.0,
            autosave_interval_secs: 0,
            max_undo_depth: 5000,
            ..SessionPreferences::default()
        };
        prefs.clamp_safe_bounds();
        assert!((prefs.ui_font_scale - 1.4).abs() < 1e-6);
        assert_eq!(prefs.autosave_interval_secs, 10);
        assert_eq!(prefs.max_undo_depth, 200);
    }
}
