//! Feature-gated native `eframe`/`egui` application shell (`gui-eframe` Cargo feature).
//! Targets `eframe = 0.38.1` / `egui = 0.38.1` (`glow` OpenGL + `x11` + `wayland`, MIT OR Apache-2.0).
//!
//! Renders all 10 approved `scanCAD by Nexvora` screens with:
//! - Dark default / Light toggle & independent Black/Grey/White WCAG-verified CAD canvas
//! - Guided 5-step stepper and Advanced 3-pane resizable layout + `F11` full-screen toggle
//! - Lazy multi-project tabs with inactive image-buffer RAM eviction
//! - Interactive 1:1 mm CAD canvas: cursor-anchored zoom, pan, fit-to-view, mm grid, rulers,
//!   100.0 mm scale bar, tessellated cubic Bézier contours, holes, notches, drills, grainlines,
//!   fold/dart candidates, raw overlay, and 2-point distance measurement tool
//! - Real backend wiring for image/EXIF/SHA-256 inspection, ChArUco & fiducial SVG generation,
//!   homography calibration, pure-Rust digitization pipeline, multi-format atomic export,
//!   QC loss report, backup/recovery, and preferences persistence.

#[cfg(feature = "gui-eframe")]
pub mod gui {
    use std::path::{Path, PathBuf};

    use eframe::egui::{self, Align2, Color32, FontId, Key, Pos2, Sense, Stroke, StrokeKind, Vec2};
    use scancad_apparel_dxf::{
        audit_dxf_ascii, build_loss_report, export_draft_dxf, export_project_csv,
        export_project_pdf, export_project_png, export_project_svg, export_separate_pieces_dxf,
        format_qc_report_json, format_qc_report_md, tessellate_contour_path, DxfDialect,
        PdfPageMode, DEFAULT_CHORD_TOLERANCE_MM,
    };
    use scancad_calibration::{
        check_measurement_drift, detect_aruco_markers_in_gray, detect_charuco_corners_in_gray,
        estimate_intrinsics_from_planar_correspondences, generate_genuine_charuco_board_svg,
        solve_homography_from_four_fiducials, CalibrationProfile, FiducialBoardConfig,
        ARUCO_DICT_NAME, DEFAULT_MAX_HAMMING,
    };
    use scancad_capture::{
        decode_image_file_to_grayscale, inspect_image_header, parse_jpeg_exif_orientation,
        scan_image_import_folder, sha256_hex, PreviewResolution,
    };
    use scancad_geometry::{
        bounding_box, contour_path_length_mm, duplicate_piece, format_length_display,
        mirror_piece_horizontal, rotate_piece, simplify_polyline_mm, unfold_half_pattern,
    };
    use scancad_pattern_core::{
        classify_export_label, validate_project, BoundaryRole, CanvasBackground, ContourPath,
        DisplayUnit, DrillPoint, EdgeZone, EditCommand, EvidenceSource, FeatureStatus,
        GeometryPalette, GrainLine, Notch, NotchKind, OperatingMode, PatternPiece, PieceSide,
        PixelPoint, Project, Rgb, SeamAllowanceEdge, Segment, Severity, UiTheme, WorldPointMm,
        DISPLAY_LOCKUP, LICENSE_SPDX, PACKAGE_NAME, PUBLISHER,
    };
    use scancad_pipeline::{
        autosave_project_with_backup, build_synthetic_demo_project, check_project_crash_markers,
        digitize_grayscale_buffer, digitize_image_file, load_preferences_file,
        run_batch_sequential, save_preferences_file, BatchJobPlan, CancelToken, DigitizeOptions,
        Polarity, RoiRectPx,
    };
    use scancad_project_store::{
        export_folder_archive, scan_library, write_atomic, LibraryEntry, ProjectDirs,
    };

    use crate::calibration::{CalibrationBoardPreset, CalibrationPanelState};
    use crate::camera::{CameraPanelState, CaptureSourceChoice};
    use crate::camera_live::{
        discover_live_cameras, mock_camera_target, preset_to_mode, write_capture_frame_pgm,
        LiveCameraTarget, LiveStreamController, StreamStatus,
    };
    use crate::canvas::CanvasViewport;
    use crate::export::{ExportDialogState, ExportPdfChoice};
    use crate::grading::{unit_suffix, GradingWorkspaceState};
    use crate::mobile_receiver::MobileReceiverState;
    use crate::properties::PropertiesPanelState;
    use crate::workspace::{GuidedStep, ScreenView, WorkspaceState};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CanvasTool {
        Select,
        Pan,
        Measure,
        TraceContour,
        Freehand,
        EditVertex,
        EditBezier,
        PlaceNotch,
        PlaceDrill,
        PlaceGrain,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum BezierHandleKind {
        C1,
        C2,
    }

    pub struct ScanCadApp {
        pub workspace: WorkspaceState,
        pub camera: CameraPanelState,
        pub calibration: CalibrationPanelState,
        pub properties: PropertiesPanelState,
        pub export_dialog: ExportDialogState,
        pub canvas: CanvasViewport,
        pub active_tool: CanvasTool,
        pub measure_start: Option<WorldPointMm>,
        pub measure_end: Option<WorldPointMm>,
        pub cursor_world_mm: Option<WorldPointMm>,
        pub trace_points: Vec<WorldPointMm>,
        pub freehand_points: Vec<WorldPointMm>,
        pub selected_seg_idx: Option<usize>,
        pub dragging_vertex_idx: Option<usize>,
        pub dragging_handle: Option<(usize, BezierHandleKind)>,
        pub grain_start_pending: Option<WorldPointMm>,
        pub status_bar_message: String,

        // Editable UI path & form inputs (local filesystem only — zero network/cloud)
        pub library_root_input: String,
        pub library_entries: Vec<LibraryEntry>,
        pub image_file_input: String,
        pub image_inspect_output: Vec<String>,
        pub charuco_output_path: String,
        pub fiducial_output_path: String,
        pub manual_px_x: String,
        pub manual_px_y: String,
        pub manual_wx_mm: String,
        pub manual_wy_mm: String,
        pub digitize_options: DigitizeOptions,
        pub digitize_pgm_input: String,
        pub roi_enabled: bool,
        pub roi_x: String,
        pub roi_y: String,
        pub roi_w: String,
        pub roi_h: String,
        pub fiducial_auto_enabled: bool,
        pub fiducial_board_w_mm: String,
        pub fiducial_board_h_mm: String,
        pub last_digitize_summary: String,
        pub last_digitize_checks: Vec<String>,
        pub batch_in_dir: String,
        pub batch_out_dir: String,
        pub batch_log: Vec<String>,
        pub export_output_dir: String,
        pub export_log: Vec<String>,
        pub project_folder_input: String,
        pub recovery_log: Vec<String>,
        pub config_dir_input: String,
        pub export_qc_json: bool,
        pub export_qc_md: bool,
        pub export_separate_dxf: bool,
        pub export_scancad_zip: bool,

        // Stage 19: Live camera streaming state (non-blocking bounded channel)
        pub live_stream: LiveStreamController,
        pub available_cameras: Vec<LiveCameraTarget>,
        pub selected_camera_idx: usize,
        pub live_preview_texture: Option<egui::TextureHandle>,
        pub live_capture_output_path: String,

        // Stage 20: Genuine OpenCV DICT_4X4_50 ArUco / ChArUco / Profile / Drift state
        pub calib_image_input: String,
        pub calib_profile_path: String,
        pub active_calib_profile: Option<CalibrationProfile>,
        pub drift_expected_mm: String,
        pub drift_measured_mm: String,
        pub drift_tolerance_mm: String,
        pub drift_result_text: String,

        // Stage 21: Explicit Garment Size Grading Workspace state
        pub grading: GradingWorkspaceState,

        // Android Companion (0.2.0-alpha.0): Opt-in local receiver & offline package import
        pub mobile_receiver: MobileReceiverState,
    }

    impl Default for ScanCadApp {
        fn default() -> Self {
            Self {
                workspace: WorkspaceState::default(),
                camera: CameraPanelState::default(),
                calibration: CalibrationPanelState::default(),
                properties: PropertiesPanelState::default(),
                export_dialog: ExportDialogState::default(),
                canvas: CanvasViewport::default(),
                active_tool: CanvasTool::Select,
                measure_start: None,
                measure_end: None,
                cursor_world_mm: None,
                trace_points: Vec::new(),
                freehand_points: Vec::new(),
                selected_seg_idx: None,
                dragging_vertex_idx: None,
                dragging_handle: None,
                grain_start_pending: None,
                status_bar_message: format!("{DISPLAY_LOCKUP} — Offline Native CAD Workspace"),
                library_root_input: ".".to_string(),
                library_entries: Vec::new(),
                image_file_input: String::new(),
                image_inspect_output: Vec::new(),
                charuco_output_path: "scancad_charuco_board.svg".to_string(),
                fiducial_output_path: "scancad_fiducial_600x400.svg".to_string(),
                manual_px_x: "0".to_string(),
                manual_px_y: "0".to_string(),
                manual_wx_mm: "0".to_string(),
                manual_wy_mm: "0".to_string(),
                digitize_options: DigitizeOptions::default(),
                digitize_pgm_input: String::new(),
                roi_enabled: false,
                roi_x: "0".to_string(),
                roi_y: "0".to_string(),
                roi_w: "100".to_string(),
                roi_h: "100".to_string(),
                fiducial_auto_enabled: false,
                fiducial_board_w_mm: "360".to_string(),
                fiducial_board_h_mm: "240".to_string(),
                last_digitize_summary: String::new(),
                last_digitize_checks: Vec::new(),
                batch_in_dir: ".".to_string(),
                batch_out_dir: "scancad_batch_out".to_string(),
                batch_log: Vec::new(),
                export_output_dir: "scancad_exports".to_string(),
                export_log: Vec::new(),
                project_folder_input: "scancad_project".to_string(),
                recovery_log: Vec::new(),
                config_dir_input: ".".to_string(),
                export_qc_json: true,
                export_qc_md: true,
                export_separate_dxf: false,
                export_scancad_zip: false,
                live_stream: LiveStreamController::default(),
                available_cameras: vec![mock_camera_target()],
                selected_camera_idx: 0,
                live_preview_texture: None,
                live_capture_output_path: "scancad_live_capture.pgm".to_string(),
                calib_image_input: String::new(),
                calib_profile_path: "scancad_camera_profile.json".to_string(),
                active_calib_profile: None,
                drift_expected_mm: "100.0".to_string(),
                drift_measured_mm: "100.0".to_string(),
                drift_tolerance_mm: "1.0".to_string(),
                drift_result_text: String::new(),
                grading: GradingWorkspaceState::default(),
                mobile_receiver: MobileReceiverState::default(),
            }
        }
    }

    fn c32(c: Rgb) -> Color32 {
        Color32::from_rgb(c.r, c.g, c.b)
    }

    fn nice_grid_step_mm(px_per_mm: f64) -> f64 {
        let candidates = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0];
        for step in candidates {
            if step * px_per_mm >= 48.0 {
                return step;
            }
        }
        500.0
    }

    impl ScanCadApp {
        fn apply_theme(&self, ctx: &egui::Context) {
            let visuals = match self.workspace.preferences.ui_theme {
                UiTheme::Dark => egui::Visuals::dark(),
                UiTheme::Light => egui::Visuals::light(),
            };
            ctx.set_visuals(visuals);
            ctx.set_zoom_factor(self.workspace.preferences.ui_font_scale.clamp(0.9, 1.4));
        }

        fn handle_shortcuts(&mut self, ctx: &egui::Context) {
            if ctx.input(|i| i.key_pressed(Key::F11)) {
                self.workspace.preferences.layout.full_screen_canvas =
                    !self.workspace.preferences.layout.full_screen_canvas;
            }
            if !ctx.egui_wants_keyboard_input()
                && ctx.input(|i| i.key_pressed(Key::F) && !i.modifiers.any())
                && self.workspace.active_screen == ScreenView::CadWorkspace
            {
                self.fit_canvas_to_active_project();
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Z)) {
                self.perform_undo_redo(i_shift(ctx));
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::Y)) {
                self.perform_undo_redo(true);
            }
        }

        fn perform_undo_redo(&mut self, redo: bool) {
            if let Some(tab) = self.workspace.active_tab_mut() {
                if redo {
                    if tab.history.redo(&mut tab.project) {
                        tab.dirty = true;
                        self.status_bar_message = "Redo applied.".to_string();
                    }
                } else if tab.history.undo(&mut tab.project) {
                    tab.dirty = true;
                    self.status_bar_message = "Undo applied.".to_string();
                }
            }
        }

        fn fit_canvas_to_active_project(&mut self) {
            let Some(tab) = self.workspace.active_tab() else {
                return;
            };
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for piece in &tab.project.pieces {
                for pt in tessellate_contour_path(&piece.cut_boundary, DEFAULT_CHORD_TOLERANCE_MM) {
                    min_x = min_x.min(pt.x);
                    min_y = min_y.min(pt.y);
                    max_x = max_x.max(pt.x);
                    max_y = max_y.max(pt.y);
                }
            }
            if min_x.is_finite() && max_x.is_finite() {
                let w = (max_x - min_x).max(10.0);
                let h = (max_y - min_y).max(10.0);
                self.canvas.center_x_mm = (min_x + max_x) * 0.5;
                self.canvas.center_y_mm = (min_y + max_y) * 0.5;
                let zx = (self.canvas.viewport_w_px - 100.0).max(50.0) / w;
                let zy = (self.canvas.viewport_h_px - 100.0).max(50.0) / h;
                self.canvas.px_per_mm = zx.min(zy).clamp(0.1, 40.0);
                self.status_bar_message =
                    format!("Fit to view ({:.2} px/mm).", self.canvas.px_per_mm);
            }
        }

        fn render_top_bar(&mut self, ui: &mut egui::Ui) {
            egui::Panel::top("scancad_top_bar").show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(DISPLAY_LOCKUP);
                    ui.separator();

                    let nav = [
                        (ScreenView::HomeLibrary, "Home"),
                        (ScreenView::CameraImport, "Camera / Import"),
                        (ScreenView::CalibrationWizard, "Calibrate"),
                        (ScreenView::DigitizeSegment, "Digitize"),
                        (ScreenView::CadWorkspace, "CAD Canvas"),
                        (ScreenView::GradingWorkspace, "Grading"),
                        (ScreenView::MeasurementsCompare, "Compare"),
                        (ScreenView::ExportQcGate, "Export"),
                        (ScreenView::RecoveryDiagnostics, "Recovery"),
                        (ScreenView::SettingsShortcuts, "Settings"),
                        (ScreenView::MobileCapture, "Mobile Capture"),
                        (ScreenView::About, "About"),
                    ];
                    for (screen, label) in nav {
                        let selected = self.workspace.active_screen == screen;
                        if ui.selectable_label(selected, label).clicked() {
                            self.workspace.active_screen = screen;
                            if screen == ScreenView::CadWorkspace {
                                self.fit_canvas_to_active_project();
                            }
                        }
                    }

                    ui.separator();
                    let mode_label = match self.workspace.preferences.operating_mode {
                        OperatingMode::Guided => "Guided",
                        OperatingMode::Advanced => "Advanced",
                    };
                    if ui.button(format!("Mode: {mode_label}")).clicked() {
                        self.workspace.preferences.operating_mode =
                            match self.workspace.preferences.operating_mode {
                                OperatingMode::Guided => OperatingMode::Advanced,
                                OperatingMode::Advanced => OperatingMode::Guided,
                            };
                    }
                    let theme_label = match self.workspace.preferences.ui_theme {
                        UiTheme::Dark => "Dark",
                        UiTheme::Light => "Light",
                    };
                    if ui.button(format!("Theme: {theme_label}")).clicked() {
                        self.workspace.preferences.ui_theme =
                            match self.workspace.preferences.ui_theme {
                                UiTheme::Dark => UiTheme::Light,
                                UiTheme::Light => UiTheme::Dark,
                            };
                    }
                    if ui.button("F11 Full").clicked() {
                        self.workspace.preferences.layout.full_screen_canvas =
                            !self.workspace.preferences.layout.full_screen_canvas;
                    }
                });

                if !self.workspace.tabs.is_empty() {
                    ui.separator();
                    ui.horizontal(|ui| {
                        let active_idx = self.workspace.active_tab_index;
                        let mut switch_to = None;
                        let mut close_idx = None;
                        for (idx, tab) in self.workspace.tabs.iter().enumerate() {
                            let title = if tab.dirty {
                                format!("{} *", tab.project.title)
                            } else {
                                tab.project.title.clone()
                            };
                            if ui
                                .selectable_label(active_idx == Some(idx), title)
                                .clicked()
                            {
                                switch_to = Some(idx);
                            }
                            if ui.small_button("×").on_hover_text("Close tab").clicked() {
                                close_idx = Some(idx);
                            }
                        }
                        if let Some(i) = switch_to {
                            self.workspace.switch_tab(i);
                            self.fit_canvas_to_active_project();
                        }
                        if let Some(ci) = close_idx {
                            self.workspace.tabs.remove(ci);
                            if self.workspace.tabs.is_empty() {
                                self.workspace.active_tab_index = None;
                                self.workspace.active_piece_id = None;
                            } else {
                                let next = ci.min(self.workspace.tabs.len() - 1);
                                self.workspace.switch_tab(next);
                            }
                        }
                    });
                }
            });
        }

        fn render_left_panel(&mut self, ui: &mut egui::Ui) {
            egui::Panel::left("scancad_left_tools")
                .resizable(true)
                .default_size(self.workspace.preferences.layout.left_panel_width_px)
                .show(ui, |ui| {
                    ui.strong("Pieces & Transforms");
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Undo").clicked() {
                            self.perform_undo_redo(false);
                        }
                        if ui.button("Redo").clicked() {
                            self.perform_undo_redo(true);
                        }
                    });
                    ui.separator();

                    let mut select_piece: Option<String> = None;
                    let mut op_rotate: Option<String> = None;
                    let mut op_mirror: Option<String> = None;
                    let mut op_dup: Option<String> = None;

                    if let Some(tab) = self.workspace.active_tab() {
                        if tab.project.pieces.is_empty() {
                            ui.label("No pieces in active project.");
                        }
                        for p in &tab.project.pieces {
                            let is_sel = self.workspace.active_piece_id.as_deref() == Some(&p.id);
                            if ui
                                .selectable_label(
                                    is_sel,
                                    format!("{} (qty {}, {})", p.name, p.quantity, p.size),
                                )
                                .clicked()
                            {
                                select_piece = Some(p.id.clone());
                            }
                            if is_sel {
                                ui.horizontal(|ui| {
                                    if ui.small_button("Rot 90°").clicked() {
                                        op_rotate = Some(p.id.clone());
                                    }
                                    if ui.small_button("Mirror").clicked() {
                                        op_mirror = Some(p.id.clone());
                                    }
                                    if ui.small_button("Duplicate").clicked() {
                                        op_dup = Some(p.id.clone());
                                    }
                                });
                            }
                        }
                    } else {
                        ui.label("No active project.");
                    }

                    if let Some(pid) = select_piece {
                        self.workspace.active_piece_id = Some(pid.clone());
                        if let Some(tab) = self.workspace.active_tab_mut() {
                            tab.active_piece_id = Some(pid);
                        }
                    }
                    if let Some(pid) = op_rotate {
                        self.transform_active_piece(&pid, "rotate");
                    }
                    if let Some(pid) = op_mirror {
                        self.transform_active_piece(&pid, "mirror");
                    }
                    if let Some(pid) = op_dup {
                        self.transform_active_piece(&pid, "duplicate");
                    }
                });
        }

        fn transform_active_piece(&mut self, piece_id: &str, op: &str) {
            let Some(tab) = self.workspace.active_tab_mut() else {
                return;
            };
            let cmd = match op {
                "rotate" => tab
                    .project
                    .pieces
                    .iter()
                    .find(|p| p.id == piece_id)
                    .map(|p| {
                        let verts = p.cut_boundary.vertices();
                        let pivot = bounding_box(&verts)
                            .map(|(minx, miny, maxx, maxy)| WorldPointMm {
                                x: (minx + maxx) * 0.5,
                                y: (miny + maxy) * 0.5,
                            })
                            .unwrap_or(WorldPointMm { x: 0.0, y: 0.0 });
                        let after = rotate_piece(p, pivot, 90.0);
                        EditCommand::ReplacePiece {
                            before: Box::new(p.clone()),
                            after: Box::new(after),
                        }
                    }),
                "mirror" => tab
                    .project
                    .pieces
                    .iter()
                    .find(|p| p.id == piece_id)
                    .map(|p| EditCommand::ReplacePiece {
                        before: Box::new(p.clone()),
                        after: Box::new(mirror_piece_horizontal(p)),
                    }),
                "duplicate" => tab
                    .project
                    .pieces
                    .iter()
                    .find(|p| p.id == piece_id)
                    .map(|src| {
                        let n = tab.project.pieces.len() + 1;
                        let copy = duplicate_piece(
                            src,
                            format!("{}_copy_{n}", src.id),
                            format!("{}_COPY", src.name),
                            25.0,
                            0.0,
                        );
                        EditCommand::AddPiece {
                            piece: Box::new(copy),
                        }
                    }),
                _ => None,
            };
            if let Some(c) = cmd {
                if tab.history.execute(c, &mut tab.project) {
                    tab.dirty = true;
                    self.status_bar_message =
                        format!("Applied '{op}' (re-review required; undo available).");
                }
            }
        }

        fn render_right_panel(&mut self, ui: &mut egui::Ui) {
            egui::Panel::right("scancad_right_props")
                .resizable(true)
                .default_size(self.workspace.preferences.layout.right_panel_width_px)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.strong("Properties & Feature Review");
                        ui.checkbox(
                            &mut self.properties.show_proposed_features,
                            "Show Proposed Features",
                        );
                        ui.separator();

                        let active_pid = self.workspace.active_piece_id.clone();
                        let unit = self.workspace.preferences.display_unit;
                        let mut touched = false;
                        let mut msg: Option<String> = None;

                        if let Some(tab) = self.workspace.active_tab_mut() {
                            let piece_idx = active_pid
                                .as_deref()
                                .and_then(|id| tab.project.pieces.iter().position(|p| p.id == id))
                                .or_else(|| (!tab.project.pieces.is_empty()).then_some(0));
                            if let Some(piece) = piece_idx.map(|i| &mut tab.project.pieces[i]) {
                                ui.horizontal(|ui| {
                                    ui.label("Name:");
                                    if ui.text_edit_singleline(&mut piece.name).changed() {
                                        touched = true;
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Size:");
                                    if ui.text_edit_singleline(&mut piece.size).changed() {
                                        touched = true;
                                    }
                                    ui.label("Qty:");
                                    let mut qty_i = piece.quantity as i32;
                                    if ui
                                        .add(egui::DragValue::new(&mut qty_i).range(1..=99))
                                        .changed()
                                    {
                                        piece.quantity = qty_i as u32;
                                        touched = true;
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Side:");
                                    ui.selectable_value(
                                        &mut piece.side,
                                        PieceSide::Unspecified,
                                        "?",
                                    );
                                    ui.selectable_value(&mut piece.side, PieceSide::Left, "L");
                                    ui.selectable_value(&mut piece.side, PieceSide::Right, "R");
                                    ui.selectable_value(&mut piece.side, PieceSide::Pair, "Pair");
                                });

                                let perim = contour_path_length_mm(&piece.cut_boundary, 32);
                                ui.label(format!(
                                    "Perimeter: {}",
                                    format_length_display(perim, unit)
                                ));
                                ui.label(format!(
                                    "Holes: {} | Notches: {} | Drills: {}",
                                    piece.holes.len(),
                                    piece.notches.len(),
                                    piece.drill_points.len()
                                ));

                                ui.separator();
                                ui.strong("Piece Review State");
                                ui.horizontal(|ui| {
                                    if ui
                                        .selectable_label(
                                            piece.review_state == FeatureStatus::Confirmed,
                                            "Confirm Piece",
                                        )
                                        .clicked()
                                    {
                                        piece.review_state = FeatureStatus::Confirmed;
                                        touched = true;
                                        msg = Some(format!("Confirmed piece '{}'.", piece.name));
                                    }
                                    if ui
                                        .selectable_label(
                                            piece.review_state == FeatureStatus::Rejected,
                                            "Reject",
                                        )
                                        .clicked()
                                    {
                                        piece.review_state = FeatureStatus::Rejected;
                                        touched = true;
                                    }
                                });

                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.strong("Notches");
                                    if ui.small_button("+ Add V-Notch").clicked() {
                                        let pts: &[WorldPointMm] = if piece.raw_contour.len() >= 3 {
                                            piece.raw_contour.as_slice()
                                        } else {
                                            &[]
                                        };
                                        let (anchor, edge_idx, normal) = if pts.len() >= 2 {
                                            let ei =
                                                self.properties.draft_sa_edge_index % pts.len();
                                            let a = pts[ei];
                                            let b = pts[(ei + 1) % pts.len()];
                                            let dx = b.x - a.x;
                                            let dy = b.y - a.y;
                                            let len = dx.hypot(dy).max(1e-6);
                                            (
                                                WorldPointMm {
                                                    x: 0.5 * (a.x + b.x),
                                                    y: 0.5 * (a.y + b.y),
                                                },
                                                ei,
                                                (-dy / len, dx / len),
                                            )
                                        } else {
                                            (WorldPointMm { x: 0.0, y: 0.0 }, 0, (0.0, 1.0))
                                        };
                                        let next_n = piece.notches.len() + 1;
                                        piece.notches.push(Notch {
                                            id: format!("n{next_n}"),
                                            kind: NotchKind::V,
                                            edge_index: edge_idx,
                                            arc_length_mm: 0.0,
                                            depth_mm: 5.0,
                                            width_mm: 6.0,
                                            anchor,
                                            inward_normal: normal,
                                            source: EvidenceSource::Manual,
                                            status: FeatureStatus::Confirmed,
                                        });
                                        touched = true;
                                        msg = Some(format!(
                                            "Added manual V-notch n{next_n} on edge {edge_idx}."
                                        ));
                                    }
                                });
                                let mut remove_notch_idx: Option<usize> = None;
                                for (ni, notch) in piece.notches.iter_mut().enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.label(format!(
                                            "{} ({:?}, {:.1}mm)",
                                            notch.id, notch.kind, notch.depth_mm
                                        ));
                                        if ui.small_button("✓").clicked() {
                                            notch.status = FeatureStatus::Confirmed;
                                            touched = true;
                                        }
                                        if ui.small_button("✗").clicked() {
                                            notch.status = FeatureStatus::Rejected;
                                            touched = true;
                                        }
                                        if ui.small_button("Del").clicked() {
                                            remove_notch_idx = Some(ni);
                                        }
                                    });
                                }
                                if let Some(ri) = remove_notch_idx {
                                    piece.notches.remove(ri);
                                    touched = true;
                                    msg = Some("Removed notch.".to_string());
                                }

                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.strong("Drill Points");
                                    if ui.small_button("+ Add Drill (4mm)").clicked() {
                                        let pos = if let Some((mnx, mny, mxx, mxy)) =
                                            bounding_box(&piece.raw_contour)
                                        {
                                            WorldPointMm {
                                                x: 0.5 * (mnx + mxx),
                                                y: 0.5 * (mny + mxy),
                                            }
                                        } else {
                                            WorldPointMm { x: 0.0, y: 0.0 }
                                        };
                                        let next_d = piece.drill_points.len() + 1;
                                        piece.drill_points.push(DrillPoint {
                                            id: format!("d{next_d}"),
                                            label: format!("D{next_d}"),
                                            position: pos,
                                            diameter_mm: 4.0,
                                            source: EvidenceSource::Manual,
                                            status: FeatureStatus::Confirmed,
                                        });
                                        touched = true;
                                        msg = Some(format!("Added manual drill d{next_d}."));
                                    }
                                });
                                let mut remove_drill_idx: Option<usize> = None;
                                for (di, drill) in piece.drill_points.iter_mut().enumerate() {
                                    ui.horizontal(|ui| {
                                        ui.label(format!(
                                            "{} (Ø{:.1}mm {:?})",
                                            drill.label, drill.diameter_mm, drill.status
                                        ));
                                        if ui.small_button("✓").clicked() {
                                            drill.status = FeatureStatus::Confirmed;
                                            touched = true;
                                        }
                                        if ui.small_button("✗").clicked() {
                                            drill.status = FeatureStatus::Rejected;
                                            touched = true;
                                        }
                                        if ui.small_button("Del").clicked() {
                                            remove_drill_idx = Some(di);
                                        }
                                    });
                                }
                                if let Some(ri) = remove_drill_idx {
                                    piece.drill_points.remove(ri);
                                    touched = true;
                                    msg = Some("Removed drill point.".to_string());
                                }

                                if let Some(g) = &mut piece.grain_line {
                                    ui.separator();
                                    ui.strong("Grainline");
                                    ui.horizontal(|ui| {
                                        ui.label(format!("{:?}", g.status));
                                        if ui.small_button("Confirm").clicked() {
                                            g.status = FeatureStatus::Confirmed;
                                            touched = true;
                                        }
                                        if ui.small_button("Reject").clicked() {
                                            g.status = FeatureStatus::Rejected;
                                            touched = true;
                                        }
                                    });
                                }

                                ui.separator();
                                ui.strong("Explicit Per-Edge Seam Allowance");
                                ui.label("Never inferred from photo — enter manually:");
                                ui.horizontal(|ui| {
                                    ui.label("Edge #:");
                                    let mut ei = self.properties.draft_sa_edge_index as i32;
                                    if ui
                                        .add(egui::DragValue::new(&mut ei).range(0..=64))
                                        .changed()
                                    {
                                        self.properties.draft_sa_edge_index = ei as usize;
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("mm:");
                                    ui.text_edit_singleline(&mut self.properties.draft_sa_mm_text);
                                });
                                ui.horizontal(|ui| {
                                    ui.selectable_value(
                                        &mut self.properties.draft_sa_zone,
                                        EdgeZone::Side,
                                        "Side",
                                    );
                                    ui.selectable_value(
                                        &mut self.properties.draft_sa_zone,
                                        EdgeZone::Hem,
                                        "Hem",
                                    );
                                    ui.selectable_value(
                                        &mut self.properties.draft_sa_zone,
                                        EdgeZone::Neckline,
                                        "Neck",
                                    );
                                });
                                ui.checkbox(
                                    &mut self.properties.draft_sa_confirmed,
                                    "Operator confirmed",
                                );
                                if ui.button("Apply Edge SA").clicked() {
                                    match self.properties.build_sa_entry() {
                                        Ok(entry) => {
                                            upsert_sa_edge(&mut piece.edge_seam_allowances, entry);
                                            touched = true;
                                            msg = Some(
                                                "Saved explicit per-edge seam allowance."
                                                    .to_string(),
                                            );
                                        }
                                        Err(e) => {
                                            msg = Some(format!("SA error: {e}"));
                                        }
                                    }
                                }
                                if !piece.edge_seam_allowances.is_empty() {
                                    let mut remove_sa_idx: Option<usize> = None;
                                    for (si, sa) in piece.edge_seam_allowances.iter().enumerate() {
                                        ui.horizontal(|ui| {
                                            ui.label(format!(
                                                "Edge {} ({:?}): {:?} mm [{}]",
                                                sa.edge_index,
                                                sa.zone,
                                                sa.allowance_mm,
                                                if sa.confirmed {
                                                    "CONFIRMED"
                                                } else {
                                                    "UNCONFIRMED"
                                                }
                                            ));
                                            if ui.small_button("Del").clicked() {
                                                remove_sa_idx = Some(si);
                                            }
                                        });
                                    }
                                    if let Some(ri) = remove_sa_idx {
                                        piece.edge_seam_allowances.remove(ri);
                                        touched = true;
                                        msg = Some("Removed edge seam allowance.".to_string());
                                    }
                                }
                            } else {
                                ui.label("Open or create a project to edit piece properties.");
                            }
                            if touched {
                                tab.project.revision += 1;
                                tab.dirty = true;
                            }
                        }
                        if let Some(m) = msg {
                            self.status_bar_message = m;
                        }
                    });
                });
        }

        fn render_central(&mut self, ui: &mut egui::Ui) {
            match self.workspace.active_screen {
                ScreenView::HomeLibrary => self.render_home(ui),
                ScreenView::CameraImport => self.render_camera(ui),
                ScreenView::CalibrationWizard => self.render_calibration(ui),
                ScreenView::DigitizeSegment => self.render_digitize(ui),
                ScreenView::CadWorkspace => self.render_cad_canvas(ui),
                ScreenView::GradingWorkspace => self.render_grading(ui),
                ScreenView::MeasurementsCompare => self.render_compare(ui),
                ScreenView::ExportQcGate => self.render_export(ui),
                ScreenView::RecoveryDiagnostics => self.render_recovery(ui),
                ScreenView::SettingsShortcuts => self.render_settings(ui),
                ScreenView::MobileCapture => self.render_mobile_capture(ui),
                ScreenView::About => self.render_about(ui),
            }
        }

        fn render_home(&mut self, ui: &mut egui::Ui) {
            ui.heading("Projects & Local Library");
            ui.horizontal(|ui| {
                ui.label("Search:");
                ui.text_edit_singleline(&mut self.workspace.library_search_query);
                if ui.button("New Synthetic Demo Tab").clicked() {
                    let p = build_synthetic_demo_project();
                    self.workspace
                        .open_tab(format!("tab_{}", self.workspace.tabs.len() + 1), p);
                    self.workspace.active_screen = ScreenView::CadWorkspace;
                    self.fit_canvas_to_active_project();
                    self.status_bar_message =
                        "Opened synthetic 100x200 mm demo project.".to_string();
                }
                if ui.button("New Blank Project").clicked() {
                    let n = self.workspace.tabs.len() + 1;
                    let p = Project::new(format!("proj_{n}"), format!("Untitled Pattern {n}"));
                    self.workspace.open_tab(format!("tab_{n}"), p);
                    self.status_bar_message = format!("Created blank project #{n}.");
                }
            });
            ui.horizontal(|ui| {
                ui.label("Library folder:");
                ui.text_edit_singleline(&mut self.library_root_input);
                if ui.button("Scan Folder").clicked() {
                    self.library_entries = scan_library(Path::new(&self.library_root_input));
                    self.status_bar_message = format!(
                        "Scanned '{}': found {} project(s).",
                        self.library_root_input,
                        self.library_entries.len()
                    );
                }
            });
            ui.separator();
            ui.strong("Open Tabs:");
            if self.workspace.tabs.is_empty() {
                ui.label(
                    "No projects open. Start with a Synthetic Demo Tab or scan a local folder.",
                );
            } else {
                for tab in &self.workspace.tabs {
                    ui.label(format!(
                        "• {} (pieces: {}, rev: {}, state: {:?})",
                        tab.project.title,
                        tab.project.pieces.len(),
                        tab.project.revision,
                        tab.project.workflow_state
                    ));
                }
            }
            if !self.library_entries.is_empty() {
                ui.separator();
                ui.strong("Scanned Library Entries:");
                let q = self.workspace.library_search_query.to_lowercase();
                let mut open_folder: Option<PathBuf> = None;
                for entry in &self.library_entries {
                    let line = format!(
                        "{} | state={} | pieces={} | recovery={}",
                        entry.title,
                        entry.workflow_state,
                        entry.piece_count,
                        entry.has_recovery_marker
                    );
                    if q.is_empty() || line.to_lowercase().contains(&q) {
                        ui.horizontal(|ui| {
                            if ui.small_button("Open").clicked() {
                                open_folder = Some(entry.folder.clone());
                            }
                            ui.label(line);
                        });
                    }
                }
                if let Some(folder) = open_folder {
                    let dirs = ProjectDirs::from_root(&folder);
                    match dirs.load_project_json() {
                        Ok(proj) => {
                            let title = proj.title.clone();
                            self.workspace
                                .open_tab(format!("tab_{}", self.workspace.tabs.len() + 1), proj);
                            self.workspace.active_screen = ScreenView::CadWorkspace;
                            self.fit_canvas_to_active_project();
                            self.status_bar_message =
                                format!("Opened '{}' from '{}'.", title, folder.display());
                        }
                        Err(e) => {
                            self.status_bar_message =
                                format!("Failed to load '{}': {e}", folder.display());
                        }
                    }
                }
            }
        }

        fn render_camera(&mut self, ui: &mut egui::Ui) {
            ui.heading("Camera & Phone Import");
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut self.camera.source_choice,
                    CaptureSourceChoice::FileImport,
                    "File Import",
                );
                ui.selectable_value(
                    &mut self.camera.source_choice,
                    CaptureSourceChoice::MtpFolderImport,
                    "Samsung M20 MTP Folder",
                );
                ui.selectable_value(
                    &mut self.camera.source_choice,
                    CaptureSourceChoice::UvcCamera,
                    "UVC Camera",
                );
            });
            ui.horizontal(|ui| {
                ui.label("Preview Resolution:");
                ui.selectable_value(
                    &mut self.camera.preview_preset,
                    PreviewResolution::P480,
                    "480p",
                );
                ui.selectable_value(
                    &mut self.camera.preview_preset,
                    PreviewResolution::P720,
                    "720p",
                );
                ui.selectable_value(
                    &mut self.camera.preview_preset,
                    PreviewResolution::P1080,
                    "1080p",
                );
            });
            ui.checkbox(
                &mut self.camera.low_resource_mode,
                "Low-resource preview mode (i3 / 8 GB friendly)",
            );
            ui.checkbox(
                &mut self.camera.manual_override_unverified,
                "Allow manual override (tags capture UNVERIFIED)",
            );
            ui.separator();
            ui.strong("Inspect Local Image (header, EXIF 1–8, SHA-256):");
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.image_file_input);
                if ui.button("Send to Digitize").clicked() && !self.image_file_input.is_empty() {
                    self.digitize_pgm_input = self.image_file_input.clone();
                    self.workspace.active_screen = ScreenView::DigitizeSegment;
                }
                if ui.button("Inspect File").clicked() {
                    self.image_inspect_output.clear();
                    let p = Path::new(&self.image_file_input);
                    match std::fs::read(p) {
                        Ok(bytes) => {
                            let hash = sha256_hex(&bytes);
                            match inspect_image_header(&bytes) {
                                Ok(hdr) => {
                                    let orient = parse_jpeg_exif_orientation(&bytes);
                                    self.image_inspect_output.push(format!(
                                        "Format: {:?} | {}×{} px | {} bytes",
                                        hdr.format,
                                        hdr.width_px,
                                        hdr.height_px,
                                        bytes.len()
                                    ));
                                    self.image_inspect_output
                                        .push(format!("EXIF Orientation: {orient}"));
                                    self.image_inspect_output.push(format!("SHA-256: {hash}"));
                                    self.status_bar_message =
                                        "Image inspected (immutable read).".to_string();
                                }
                                Err(e) => {
                                    self.image_inspect_output.push(format!("Header error: {e}"));
                                }
                            }
                        }
                        Err(e) => {
                            self.image_inspect_output.push(format!("Read error: {e}"));
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Batch folder:");
                ui.text_edit_singleline(&mut self.camera.import_folder_path);
                if ui.button("Scan Image Folder").clicked() {
                    self.image_inspect_output.clear();
                    let res = scan_image_import_folder(Path::new(&self.camera.import_folder_path));
                    for path in &res {
                        match std::fs::read(path) {
                            Ok(bytes) => match inspect_image_header(&bytes) {
                                Ok(hdr) => {
                                    let orient = parse_jpeg_exif_orientation(&bytes);
                                    self.image_inspect_output.push(format!(
                                        "{} | {:?} {}×{} | orient={orient} | {} bytes",
                                        path.display(),
                                        hdr.format,
                                        hdr.width_px,
                                        hdr.height_px,
                                        bytes.len()
                                    ));
                                }
                                Err(e) => {
                                    self.image_inspect_output
                                        .push(format!("{} | INVALID: {e}", path.display()));
                                }
                            },
                            Err(e) => {
                                self.image_inspect_output
                                    .push(format!("{} | READ ERR: {e}", path.display()));
                            }
                        }
                    }
                    self.status_bar_message =
                        format!("Scanned {} image file(s).", self.image_inspect_output.len());
                }
            });
            for line in &self.image_inspect_output {
                ui.label(line);
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Probe UVC / MTP Devices").clicked() {
                    self.camera.detected_uvc_devices.clear();
                    self.camera.detected_mtp_devices.clear();
                    #[cfg(target_os = "windows")]
                    {
                        match scancad_capture_windows::list_windows_uvc_cameras() {
                            Ok(devs) => {
                                for d in devs {
                                    self.camera
                                        .detected_uvc_devices
                                        .push(format!("{} ({})", d.display_name, d.id));
                                }
                            }
                            Err(e) => {
                                self.camera
                                    .detected_uvc_devices
                                    .push(format!("UVC probe error: {e:?}"));
                            }
                        }
                        match scancad_capture_windows::list_windows_mtp_devices() {
                            Ok(devs) => {
                                for d in devs {
                                    self.camera.detected_mtp_devices.push(format!(
                                        "{} — {} ({})",
                                        d.friendly_name, d.manufacturer, d.description
                                    ));
                                }
                            }
                            Err(e) => {
                                self.camera
                                    .detected_mtp_devices
                                    .push(format!("WPD/MTP probe error: {e:?}"));
                            }
                        }
                        self.camera.status_message = format!(
                            "Probed Windows devices: {} UVC, {} WPD/MTP.",
                            self.camera.detected_uvc_devices.len(),
                            self.camera.detected_mtp_devices.len()
                        );
                    }
                    #[cfg(target_os = "linux")]
                    {
                        match scancad_capture_linux::list_linux_v4l2_cameras() {
                            Ok(devs) => {
                                for d in devs {
                                    self.camera
                                        .detected_uvc_devices
                                        .push(format!("{} ({})", d.display_name, d.id));
                                }
                                self.camera.status_message = format!(
                                    "Probed Linux V4L2 devices: {} camera(s). Phone MTP uses mounted folder import.",
                                    self.camera.detected_uvc_devices.len()
                                );
                            }
                            Err(e) => {
                                self.camera
                                    .detected_uvc_devices
                                    .push(format!("V4L2 probe error: {e:?}"));
                                self.camera.status_message = format!("V4L2 probe error: {e:?}");
                            }
                        }
                    }
                    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
                    {
                        self.camera.status_message =
                            "Use File Import or mounted MTP folder copy on this OS.".to_string();
                    }
                }
                ui.label("Dest:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.camera.mtp_dest_dir).desired_width(180.0),
                );
                if ui.button("Import MTP Folder").clicked() {
                    let cancel = std::sync::atomic::AtomicBool::new(false);
                    let opts = scancad_capture::MtpImportOptions::default();
                    match scancad_capture::import_folder_immutably(
                        Path::new(&self.camera.import_folder_path),
                        Path::new(&self.camera.mtp_dest_dir),
                        &opts,
                        &cancel,
                    ) {
                        Ok(report) => {
                            self.camera.status_message = format!(
                                "MTP import: imported={}, duplicates={}, rejected={}, cancelled={}.",
                                report.imported.len(),
                                report.skipped_duplicates.len(),
                                report.rejected.len(),
                                report.cancelled
                            );
                        }
                        Err(e) => {
                            self.camera.status_message = format!("MTP import error: {e}");
                        }
                    }
                }
            });
            for line in &self.camera.detected_uvc_devices {
                ui.label(format!("  [UVC] {line}"));
            }
            for line in &self.camera.detected_mtp_devices {
                ui.label(format!("  [MTP] {line}"));
            }
            // Stage 19: Live camera preview & streaming (bounded background worker)
            if self.live_stream.poll() {
                if let Some(frame) = &self.live_stream.latest_preview {
                    let w = frame.width as usize;
                    let h = frame.height as usize;
                    if frame.bytes.len() >= w * h && w > 0 && h > 0 {
                        let color_img = egui::ColorImage::from_gray([w, h], &frame.bytes[..w * h]);
                        match &mut self.live_preview_texture {
                            Some(tex) => tex.set(color_img, egui::TextureOptions::LINEAR),
                            None => {
                                self.live_preview_texture = Some(ui.ctx().load_texture(
                                    "scancad_live_cam_preview",
                                    color_img,
                                    egui::TextureOptions::LINEAR,
                                ));
                            }
                        }
                    }
                }
            }
            if self.live_stream.is_running() {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(66));
            }
            ui.separator();
            ui.strong("Live Camera Preview & Capture (V4L2 / Media Foundation / MOCK):");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Discover Cameras").clicked() {
                    let (cams, diags) = discover_live_cameras();
                    self.available_cameras = cams;
                    self.selected_camera_idx = 0;
                    self.live_stream.last_diagnostics = diags;
                    self.camera.status_message = format!(
                        "Found {} selectable source(s) (includes clearly labeled MOCK test source).",
                        self.available_cameras.len()
                    );
                }
                if !self.available_cameras.is_empty() {
                    let idx = self
                        .selected_camera_idx
                        .min(self.available_cameras.len() - 1);
                    let cur_label = format!(
                        "{} [{}]",
                        self.available_cameras[idx].display_name,
                        self.available_cameras[idx].kind.label()
                    );
                    egui::ComboBox::from_id_salt("live_cam_selector")
                        .selected_text(cur_label)
                        .show_ui(ui, |ui| {
                            for (i, cam) in self.available_cameras.iter().enumerate() {
                                let label =
                                    format!("{} [{}]", cam.display_name, cam.kind.label());
                                ui.selectable_value(&mut self.selected_camera_idx, i, label);
                            }
                        });
                }
                if ui.button("Start Stream").clicked() {
                    if let Some(target) =
                        self.available_cameras.get(self.selected_camera_idx).cloned()
                    {
                        let mode = preset_to_mode(self.camera.preview_preset);
                        self.live_stream
                            .start(target, mode, self.camera.low_resource_mode);
                    }
                }
                if ui.button("Stop Stream").clicked() {
                    self.live_stream.stop();
                }
                if ui.button("Capture Frame").clicked() {
                    self.live_stream.request_capture();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Capture output (PGM):");
                ui.add(
                    egui::TextEdit::singleline(&mut self.live_capture_output_path)
                        .desired_width(220.0),
                );
                if ui.button("Capture → Calibrate").clicked() {
                    if let Some(frame) = self
                        .live_stream
                        .latest_capture
                        .as_ref()
                        .or(self.live_stream.latest_preview.as_ref())
                    {
                        let p = PathBuf::from(&self.live_capture_output_path);
                        match write_capture_frame_pgm(frame, &p) {
                            Ok(()) => {
                                self.calib_image_input = self.live_capture_output_path.clone();
                                self.workspace.active_screen = ScreenView::CalibrationWizard;
                                self.calibration.status_message = format!(
                                    "Loaded captured frame '{}' ({}×{}). Click Auto-Detect ArUco / ChArUco.",
                                    self.calib_image_input, frame.width, frame.height
                                );
                            }
                            Err(e) => self.live_stream.last_message = e,
                        }
                    } else {
                        self.live_stream.last_message =
                            "No frame available yet — start streaming or capture a frame."
                                .to_string();
                    }
                }
                if ui.button("Capture → Digitize").clicked() {
                    if let Some(frame) = self
                        .live_stream
                        .latest_capture
                        .as_ref()
                        .or(self.live_stream.latest_preview.as_ref())
                    {
                        let p = PathBuf::from(&self.live_capture_output_path);
                        match write_capture_frame_pgm(frame, &p) {
                            Ok(()) => {
                                self.digitize_pgm_input = self.live_capture_output_path.clone();
                                self.workspace.active_screen = ScreenView::DigitizeSegment;
                                self.status_bar_message = format!(
                                    "Sent captured frame '{}' to Digitize.",
                                    self.digitize_pgm_input
                                );
                            }
                            Err(e) => self.live_stream.last_message = e,
                        }
                    } else {
                        self.live_stream.last_message =
                            "No frame available yet — start streaming or capture a frame."
                                .to_string();
                    }
                }
            });
            let stream_badge = match self.live_stream.status {
                StreamStatus::Stopped => "STOPPED".to_string(),
                StreamStatus::Connecting => "CONNECTING...".to_string(),
                StreamStatus::Streaming => {
                    format!("STREAMING ({} frames)", self.live_stream.frames_received)
                }
                StreamStatus::Reconnecting { attempt } => format!("RECONNECTING (#{attempt})"),
                StreamStatus::Failed => "FAILED".to_string(),
            };
            ui.label(format!(
                "Stream Status: {stream_badge} — {}",
                self.live_stream.last_message
            ));
            for d in &self.live_stream.last_diagnostics {
                ui.label(format!("  ⚠ {d}"));
            }
            if let Some(tex) = &self.live_preview_texture {
                let sz = tex.resolution_vec2();
                let max_w = ui.available_width().min(480.0);
                let scale = (max_w / sz.x.max(1.0)).min(260.0 / sz.y.max(1.0));
                ui.image((tex.id(), sz * scale));
            }
            ui.separator();
            ui.label(&self.camera.status_message);
            ui.colored_label(
                Color32::from_rgb(245, 190, 90),
                "Note: Samsung Galaxy M20 USB MTP imports saved photos from a mounted phone folder — it is NOT live phone camera streaming.",
            );
            ui.strong("Android USB MTP Checklist (Samsung Galaxy M20 — no ADB/developer mode):");
            for step in self.camera.mtp_checklist {
                ui.label(format!("  • {step}"));
            }
        }

        fn render_calibration(&mut self, ui: &mut egui::Ui) {
            ui.heading("Calibration Wizard");
            ui.horizontal(|ui| {
                if ui.button("A4 Compact").clicked() {
                    self.calibration
                        .apply_preset(CalibrationBoardPreset::A4Compact);
                }
                if ui.button("A3 Standard").clicked() {
                    self.calibration
                        .apply_preset(CalibrationBoardPreset::A3Standard);
                }
                if ui.button("Table Large").clicked() {
                    self.calibration
                        .apply_preset(CalibrationBoardPreset::TableLarge);
                }
            });
            ui.label(format!(
                "ChArUco: {}×{} squares, {:.1} mm square, {:.1} mm marker (includes 100.0 mm check bar)",
                self.calibration.board_config.squares_x,
                self.calibration.board_config.squares_y,
                self.calibration.board_config.square_size_mm,
                self.calibration.board_config.marker_size_mm
            ));
            ui.horizontal(|ui| {
                ui.label("ChArUco SVG (OpenCV DICT_4X4_50):");
                ui.text_edit_singleline(&mut self.charuco_output_path);
                if ui.button("Write ChArUco SVG").clicked() {
                    let svg = generate_genuine_charuco_board_svg(&self.calibration.board_config);
                    match write_atomic(Path::new(&self.charuco_output_path), svg.as_bytes()) {
                        Ok(()) => {
                            self.calibration.status_message = format!(
                                "Wrote genuine OpenCV {ARUCO_DICT_NAME} ChArUco SVG to '{}'. Print at 100% scale.",
                                self.charuco_output_path
                            );
                        }
                        Err(e) => {
                            self.calibration.status_message = format!("Write error: {e}");
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Fiducial SVG:");
                ui.text_edit_singleline(&mut self.fiducial_output_path);
                if ui.button("Write 600×400 Fiducial SVG").clicked() {
                    let svg = scancad_calibration::generate_fiducial_board_svg(
                        &FiducialBoardConfig::provisional_table_default(),
                    );
                    match write_atomic(Path::new(&self.fiducial_output_path), svg.as_bytes()) {
                        Ok(()) => {
                            self.calibration.status_message = format!(
                                "Wrote fiducial board SVG to '{}'.",
                                self.fiducial_output_path
                            );
                        }
                        Err(e) => {
                            self.calibration.status_message = format!("Write error: {e}");
                        }
                    }
                }
            });
            ui.separator();
            ui.strong("Auto-Detect OpenCV DICT_4X4_50 ArUco / ChArUco & Lens Profile:");
            ui.horizontal_wrapped(|ui| {
                ui.label("Board image:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.calib_image_input).desired_width(220.0),
                );
                if ui.button("Auto-Detect ArUco / ChArUco").clicked() {
                    match decode_image_file_to_grayscale(Path::new(&self.calib_image_input)) {
                        Ok(img) => {
                            let w = img.width as usize;
                            let h = img.height as usize;
                            let markers = detect_aruco_markers_in_gray(
                                &img.gray,
                                w,
                                h,
                                DEFAULT_MAX_HAMMING,
                            );
                            let corners = detect_charuco_corners_in_gray(
                                &img.gray,
                                w,
                                h,
                                &self.calibration.board_config,
                            );
                            if !corners.is_empty() {
                                self.calibration.corner_pairs =
                                    corners.iter().map(|c| (c.pixel, c.world_mm)).collect();
                                self.calibration.status_message = format!(
                                    "Detected {} {ARUCO_DICT_NAME} marker(s) and {} inner ChArUco saddle corner(s). Ready to solve homography or estimate intrinsics.",
                                    markers.len(),
                                    corners.len()
                                );
                            } else {
                                self.calibration.status_message = format!(
                                    "Detected {} {ARUCO_DICT_NAME} marker(s), 0 ChArUco inner corners. Use manual 4-point correspondences as fallback if lighting/focus is weak.",
                                    markers.len()
                                );
                            }
                        }
                        Err(e) => {
                            self.calibration.status_message =
                                format!("Image decode failed: {e}");
                        }
                    }
                }
                if ui.button("Estimate Intrinsics (k1/k2/p1/p2)").clicked() {
                    if let Some(model) = estimate_intrinsics_from_planar_correspondences(
                        &self.calibration.corner_pairs,
                        1920,
                        1080,
                    ) {
                        let profile = CalibrationProfile {
                            profile_id: "active-cam-profile".to_string(),
                            camera_name: "Desktop Camera".to_string(),
                            image_width_px: model.image_width_px,
                            image_height_px: model.image_height_px,
                            intrinsics: model.clone(),
                            expected_check_span_mm: 100.0,
                            drift_tolerance_mm: 1.0,
                            dictionary: ARUCO_DICT_NAME.to_string(),
                            status: scancad_pattern_core::CalibrationStatus::Provisional,
                            updated_utc: "2026-12-28".to_string(),
                        };
                        self.digitize_options.lens_model = Some(model.clone());
                        self.calibration.status_message = format!(
                            "Estimated intrinsics: k1={:.4}, k2={:.4}, p1={:.5}, p2={:.5} (reproj {:.2} px). Attached to Digitize pipeline.",
                            model.k1, model.k2, model.p1, model.p2, model.mean_reprojection_err_px
                        );
                        self.active_calib_profile = Some(profile);
                    } else {
                        self.calibration.status_message =
                            "Need at least 8 correspondences to estimate lens distortion intrinsics."
                                .to_string();
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Profile JSON:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.calib_profile_path).desired_width(220.0),
                );
                if ui.button("Save Profile").clicked() {
                    if let Some(p) = &self.active_calib_profile {
                        match p.save_to_file(Path::new(&self.calib_profile_path)) {
                            Ok(()) => {
                                self.calibration.status_message = format!(
                                    "Saved calibration profile to '{}'.",
                                    self.calib_profile_path
                                );
                            }
                            Err(e) => self.calibration.status_message = e,
                        }
                    } else {
                        self.calibration.status_message =
                            "No active profile yet — estimate intrinsics first.".to_string();
                    }
                }
                if ui.button("Load Profile").clicked() {
                    match CalibrationProfile::load_from_file(Path::new(&self.calib_profile_path)) {
                        Ok(p) => {
                            self.digitize_options.lens_model = Some(p.intrinsics.clone());
                            self.calibration.status_message = format!(
                                "Loaded profile '{}' ({}×{}, k1={:.4}) and attached to Digitize.",
                                p.profile_id, p.image_width_px, p.image_height_px, p.intrinsics.k1
                            );
                            self.active_calib_profile = Some(p);
                        }
                        Err(e) => self.calibration.status_message = e,
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Drift Check — expected mm:");
                ui.add(egui::TextEdit::singleline(&mut self.drift_expected_mm).desired_width(60.0));
                ui.label("measured mm:");
                ui.add(egui::TextEdit::singleline(&mut self.drift_measured_mm).desired_width(60.0));
                ui.label("tol mm:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.drift_tolerance_mm).desired_width(50.0),
                );
                if ui.button("Check Drift").clicked() {
                    if let (Ok(exp), Ok(meas), Ok(tol)) = (
                        self.drift_expected_mm.parse::<f64>(),
                        self.drift_measured_mm.parse::<f64>(),
                        self.drift_tolerance_mm.parse::<f64>(),
                    ) {
                        let (ok, err_mm, msg) = check_measurement_drift(exp, meas, tol);
                        self.drift_result_text = format!(
                            "{} | Δ={err_mm:.3} mm — {msg}",
                            if ok { "PASS" } else { "DRIFT ALERT" }
                        );
                    }
                }
                if !self.drift_result_text.is_empty() {
                    ui.label(&self.drift_result_text);
                }
            });
            ui.separator();
            ui.strong("Manual 4+ Point Planar Homography Correspondences:");
            ui.horizontal(|ui| {
                ui.label("px X:");
                ui.add(egui::TextEdit::singleline(&mut self.manual_px_x).desired_width(60.0));
                ui.label("px Y:");
                ui.add(egui::TextEdit::singleline(&mut self.manual_px_y).desired_width(60.0));
                ui.label("mm X:");
                ui.add(egui::TextEdit::singleline(&mut self.manual_wx_mm).desired_width(60.0));
                ui.label("mm Y:");
                ui.add(egui::TextEdit::singleline(&mut self.manual_wy_mm).desired_width(60.0));
                if ui.button("Add Pair").clicked() {
                    if let (Ok(px), Ok(py), Ok(wx), Ok(wy)) = (
                        self.manual_px_x.parse::<f64>(),
                        self.manual_px_y.parse::<f64>(),
                        self.manual_wx_mm.parse::<f64>(),
                        self.manual_wy_mm.parse::<f64>(),
                    ) {
                        self.calibration.add_correspondence(
                            PixelPoint { x: px, y: py },
                            WorldPointMm { x: wx, y: wy },
                        );
                    }
                }
                if ui.button("Clear").clicked() {
                    self.calibration.clear_correspondences();
                }
                if ui.button("Solve Homography").clicked() {
                    self.calibration.solve_now("gui_homog_1", None);
                }
            });
            ui.label(format!(
                "Correspondences entered: {}",
                self.calibration.corner_pairs.len()
            ));
            let mut remove_idx: Option<usize> = None;
            for (idx, (px, w)) in self.calibration.corner_pairs.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "  #{idx}: px ({:.1}, {:.1}) → mm ({:.2}, {:.2})",
                        px.x, px.y, w.x, w.y
                    ));
                    if ui.small_button("×").on_hover_text("Remove pair").clicked() {
                        remove_idx = Some(idx);
                    }
                });
            }
            if let Some(idx) = remove_idx {
                self.calibration.corner_pairs.remove(idx);
                self.calibration.last_transform = None;
                self.calibration.status_message =
                    format!("Removed correspondence #{idx}; re-solve homography.");
            }
            if let Some(tr) = &self.calibration.last_transform {
                ui.separator();
                let fit_txt = tr
                    .max_fit_residual_mm
                    .map(|v| format!("{v:.3} mm"))
                    .unwrap_or_else(|| "n/a".to_string());
                let scale_txt = tr
                    .sampling_mm_per_px
                    .map(|v| format!("{v:.4} mm/px"))
                    .unwrap_or_else(|| "n/a".to_string());
                ui.strong(format!(
                    "Last Solve: {:?} | scale: {scale_txt} | max fit residual: {fit_txt} | held-out checks: {}",
                    tr.status,
                    tr.check_residuals.len()
                ));
            }
            ui.label(&self.calibration.status_message);
        }

        fn render_digitize(&mut self, ui: &mut egui::Ui) {
            ui.heading("Digitize & Automatic Segmentation");
            ui.label("Pure-Rust CPU pipeline: flat-field illumination norm → Otsu threshold → 4-connected labeling → hole detection → Proposed textile features.");
            ui.checkbox(
                &mut self.digitize_options.apply_illumination_norm,
                "Apply flat-field illumination normalization",
            );
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut self.digitize_options.auto_polarity,
                    "Auto polarity (border median)",
                );
                if !self.digitize_options.auto_polarity {
                    ui.selectable_value(
                        &mut self.digitize_options.polarity,
                        Polarity::DarkOnLight,
                        "Dark on Light",
                    );
                    ui.selectable_value(
                        &mut self.digitize_options.polarity,
                        Polarity::LightOnDark,
                        "Light on Dark",
                    );
                }
            });
            ui.add(
                egui::Slider::new(&mut self.digitize_options.fallback_mm_per_px, 0.1..=5.0)
                    .text("Fallback mm/px (uncalibrated only)"),
            );
            ui.add(
                egui::Slider::new(&mut self.digitize_options.corner_angle_deg, 15.0..=120.0)
                    .text("Protected corner angle (°)"),
            );
            ui.add(
                egui::Slider::new(
                    &mut self.digitize_options.curve_fit_tolerance_mm,
                    0.05..=2.0,
                )
                .text("Curve fit tolerance (mm)"),
            );
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.roi_enabled, "ROI crop (px):");
                if self.roi_enabled {
                    ui.label("x");
                    ui.add(egui::TextEdit::singleline(&mut self.roi_x).desired_width(48.0));
                    ui.label("y");
                    ui.add(egui::TextEdit::singleline(&mut self.roi_y).desired_width(48.0));
                    ui.label("w");
                    ui.add(egui::TextEdit::singleline(&mut self.roi_w).desired_width(48.0));
                    ui.label("h");
                    ui.add(egui::TextEdit::singleline(&mut self.roi_h).desired_width(48.0));
                }
            });
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut self.fiducial_auto_enabled,
                    "Auto 4-fiducial board calibration (mm):",
                );
                if self.fiducial_auto_enabled {
                    ui.label("W");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.fiducial_board_w_mm)
                            .desired_width(56.0),
                    );
                    ui.label("H");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.fiducial_board_h_mm)
                            .desired_width(56.0),
                    );
                }
            });
            ui.separator();
            ui.strong(
                "Digitize Local Photograph (JPEG / PNG / PGM P5/P2 — bounded RAM, EXIF 1–8):",
            );
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.digitize_pgm_input);
                if ui.button("Load & Digitize Photo").clicked() {
                    self.last_digitize_checks.clear();
                    let p = Path::new(&self.digitize_pgm_input);
                    let label = p
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "Digitized Photo".to_string());
                    let roi = match parse_roi_inputs(
                        self.roi_enabled,
                        &self.roi_x,
                        &self.roi_y,
                        &self.roi_w,
                        &self.roi_h,
                    ) {
                        Ok(r) => r,
                        Err(e) => {
                            self.last_digitize_summary = format!("Invalid ROI: {e}");
                            return;
                        }
                    };
                    let mut opts = self.digitize_options.clone();
                    opts.roi = roi;
                    let active_transform = if self.fiducial_auto_enabled {
                        let (bw, bh) = match parse_board_mm_inputs(
                            &self.fiducial_board_w_mm,
                            &self.fiducial_board_h_mm,
                        ) {
                            Ok(dims) => dims,
                            Err(e) => {
                                self.last_digitize_summary =
                                    format!("Invalid fiducial board size: {e}");
                                return;
                            }
                        };
                        let decoded = match decode_image_file_to_grayscale(p) {
                            Ok(d) => d,
                            Err(e) => {
                                self.last_digitize_summary =
                                    format!("Photo decode error (fiducials): {e}");
                                return;
                            }
                        };
                        match solve_homography_from_four_fiducials(
                            "gui_auto_fid_1",
                            Some("src_1".into()),
                            &decoded.gray,
                            decoded.width as usize,
                            decoded.height as usize,
                            bw,
                            bh,
                            70,
                            12,
                            4000,
                            &[],
                        ) {
                            Ok(tr) => Some(tr),
                            Err(e) => {
                                self.last_digitize_summary =
                                    format!("Auto 4-fiducial calibration failed: {e}");
                                return;
                            }
                        }
                    } else {
                        self.calibration.last_transform.clone()
                    };
                    match digitize_image_file(
                        format!("dig_{}", self.workspace.tabs.len() + 1),
                        &label,
                        p,
                        active_transform,
                        &opts,
                    ) {
                        Ok(res) => {
                            let max_dev = res
                                .curve_fit_reports
                                .iter()
                                .map(|r| r.max_error_mm)
                                .fold(0.0_f64, f64::max);
                            let max_rms = res
                                .curve_fit_reports
                                .iter()
                                .map(|r| r.rms_error_mm)
                                .fold(0.0_f64, f64::max);
                            let notches: usize = res.project.pieces.iter().map(|pc| pc.notches.len()).sum();
                            let holes: usize = res.project.pieces.iter().map(|pc| pc.holes.len()).sum();
                            let grains: usize = res
                                .project
                                .pieces
                                .iter()
                                .filter(|pc| pc.grain_line.is_some())
                                .count();
                            let src_info = res
                                .project
                                .sources
                                .first()
                                .map(|s| {
                                    let sha_short = &s.sha256_hex[..s.sha256_hex.len().min(12)];
                                    format!(
                                        "{} {}×{}→{}×{} EXIF {} sha256:{}",
                                        s.mime_type,
                                        s.original_width_px,
                                        s.original_height_px,
                                        s.normalized_width_px,
                                        s.normalized_height_px,
                                        s.exif_orientation,
                                        sha_short
                                    )
                                })
                                .unwrap_or_else(|| "no source".to_string());
                            self.last_digitize_summary = format!(
                                "{src_info} | Pieces: {} (holes={holes}, notches={notches}, grains={grains}) | pol={:?} thr={} | noise_rej={} | q_pass={} | fit_max={max_dev:.3}mm rms={max_rms:.3}mm",
                                res.project.pieces.len(),
                                res.polarity_used,
                                res.threshold_used,
                                res.rejected_noise_count,
                                res.quality_report.overall_pass,
                            );
                            for item in &res.quality_report.items {
                                self.last_digitize_checks.push(format!(
                                    "[{:?}] {}: {} ({})",
                                    item.status, item.label, item.metric, item.advice
                                ));
                            }
                            self.workspace.open_tab(
                                format!("dig_tab_{}", self.workspace.tabs.len() + 1),
                                res.project,
                            );
                            self.workspace.active_screen = ScreenView::CadWorkspace;
                            self.fit_canvas_to_active_project();
                            self.status_bar_message = self.last_digitize_summary.clone();
                        }
                        Err(e) => {
                            self.last_digitize_summary = format!("Photo digitization error: {e}");
                        }
                    }
                }
            });
            ui.separator();
            if ui
                .button("Run Synthetic Sample Panel Digitization → Open in CAD Tab")
                .clicked()
            {
                self.last_digitize_checks.clear();
                let w = 120usize;
                let h = 90usize;
                let mut gray = vec![235u8; w * h];
                for y in 14..76 {
                    for x in 18..102 {
                        let in_hole = (54..66).contains(&x) && (38..50).contains(&y);
                        let in_notch = (56..64).contains(&x)
                            && y < 18
                            && (x as i32 - 60).abs() <= (y as i32 - 14);
                        if !in_hole && !in_notch {
                            gray[y * w + x] = 32;
                        }
                    }
                }
                match digitize_grayscale_buffer(
                    format!("dig_{}", self.workspace.tabs.len() + 1),
                    "Digitized Sample Panel (Synthetic)",
                    &gray,
                    w,
                    h,
                    None,
                    &self.digitize_options,
                ) {
                    Ok(res) => {
                        let max_dev = res
                            .curve_fit_reports
                            .iter()
                            .map(|r| r.max_error_mm)
                            .fold(0.0_f64, f64::max);
                        self.last_digitize_summary = format!(
                            "Pieces: {} | threshold: {} | noise rejected: {} | quality_pass: {} | fiducials: {} | max curve dev: {:.3} mm",
                            res.project.pieces.len(),
                            res.threshold_used,
                            res.rejected_noise_count,
                            res.quality_report.overall_pass,
                            res.detected_fiducials_px,
                            max_dev
                        );
                        for item in &res.quality_report.items {
                            self.last_digitize_checks.push(format!(
                                "[{:?}] {}: {} ({})",
                                item.status, item.label, item.metric, item.advice
                            ));
                        }
                        self.workspace.open_tab(
                            format!("dig_tab_{}", self.workspace.tabs.len() + 1),
                            res.project,
                        );
                        self.workspace.active_screen = ScreenView::CadWorkspace;
                        self.fit_canvas_to_active_project();
                        self.status_bar_message = self.last_digitize_summary.clone();
                    }
                    Err(e) => {
                        self.last_digitize_summary = format!("Digitization error: {e}");
                    }
                }
            }
            if !self.last_digitize_summary.is_empty() {
                ui.separator();
                ui.label(&self.last_digitize_summary);
                for line in &self.last_digitize_checks {
                    ui.label(format!("  • {line}"));
                }
            }
            ui.separator();
            ui.heading("Batch Folder Digitization (Sequential, Low-RAM)");
            ui.horizontal(|ui| {
                ui.label("Input dir:");
                ui.add(egui::TextEdit::singleline(&mut self.batch_in_dir).desired_width(180.0));
                ui.label("Output dir:");
                ui.add(egui::TextEdit::singleline(&mut self.batch_out_dir).desired_width(180.0));
                if ui.button("Run Batch").clicked() {
                    self.batch_log.clear();
                    let entries = scan_image_import_folder(Path::new(&self.batch_in_dir));
                    let mut plan = BatchJobPlan::default();
                    for (idx, ent) in entries.iter().enumerate() {
                        plan.push(
                            format!("batch_{idx}"),
                            ent.file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default(),
                            ent.clone(),
                        );
                    }
                    let cancel = CancelToken::new();
                    let opts = self.digitize_options.clone();
                    let out_root = PathBuf::from(&self.batch_out_dir);
                    let _ = std::fs::create_dir_all(&out_root);
                    let done = run_batch_sequential(&mut plan, &cancel, |item| {
                        let res = digitize_image_file(
                            &item.id,
                            &item.label,
                            &item.source_path,
                            None,
                            &opts,
                        )?;
                        let stem = item
                            .source_path
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| item.id.clone());
                        let dst = out_root.join(format!("{stem}.json"));
                        let json = scancad_project_store::serialize_project_full(&res.project);
                        write_atomic(&dst, json.as_bytes()).map_err(|e| e.to_string())?;
                        Ok(())
                    });
                    self.batch_log.push(format!(
                        "Batch complete: {done}/{} succeeded, {} failed.",
                        plan.items.len(),
                        plan.failed_count()
                    ));
                    for item in &plan.items {
                        self.batch_log
                            .push(format!("  [{}] {:?}", item.label, item.status));
                    }
                    self.status_bar_message = self
                        .batch_log
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "Batch finished.".to_string());
                }
            });
            for line in &self.batch_log {
                ui.label(line);
            }
        }

        fn render_cad_canvas(&mut self, ui: &mut egui::Ui) {
            let bg = self.workspace.preferences.canvas_background;
            let pal = GeometryPalette::for_background(bg);
            let unit = self.workspace.preferences.display_unit;
            self.canvas.background = bg;
            self.canvas.display_unit = unit;

            ui.horizontal_wrapped(|ui| {
                ui.label("Tool:");
                ui.selectable_value(&mut self.active_tool, CanvasTool::Select, "Select");
                ui.selectable_value(&mut self.active_tool, CanvasTool::Pan, "Pan");
                ui.selectable_value(&mut self.active_tool, CanvasTool::Measure, "Measure");
                ui.selectable_value(&mut self.active_tool, CanvasTool::TraceContour, "Trace");
                ui.selectable_value(&mut self.active_tool, CanvasTool::Freehand, "Freehand");
                ui.selectable_value(&mut self.active_tool, CanvasTool::EditVertex, "Vertex");
                ui.selectable_value(&mut self.active_tool, CanvasTool::EditBezier, "Bezier");
                ui.selectable_value(&mut self.active_tool, CanvasTool::PlaceNotch, "Notch");
                ui.selectable_value(&mut self.active_tool, CanvasTool::PlaceDrill, "Drill");
                ui.selectable_value(&mut self.active_tool, CanvasTool::PlaceGrain, "Grain");
                if ui.button("Undo").clicked() {
                    if let Some(tab) = self.workspace.active_tab_mut() {
                        if tab.history.undo(&mut tab.project) {
                            tab.dirty = true;
                            self.status_bar_message = "Undid last edit.".to_string();
                        }
                    }
                }
                if ui.button("Redo").clicked() {
                    if let Some(tab) = self.workspace.active_tab_mut() {
                        if tab.history.redo(&mut tab.project) {
                            tab.dirty = true;
                            self.status_bar_message = "Redid edit.".to_string();
                        }
                    }
                }
                if self.active_tool == CanvasTool::TraceContour && self.trace_points.len() >= 3 {
                    if ui.button("Close Piece").clicked() {
                        let pts = std::mem::take(&mut self.trace_points);
                        let piece_num = self
                            .workspace
                            .active_tab()
                            .map(|t| t.project.pieces.len() + 1)
                            .unwrap_or(1);
                        let new_piece = PatternPiece {
                            id: format!("manual_{piece_num}"),
                            source_id: None,
                            transform_id: None,
                            name: format!("TRACED_{piece_num}"),
                            style_code: String::new(),
                            size: String::new(),
                            quantity: 1,
                            material: String::new(),
                            side: PieceSide::Unspecified,
                            on_fold: false,
                            fold_edge_index: None,
                            boundary_role: BoundaryRole::Unknown,
                            raw_contour: pts.clone(),
                            cut_boundary: ContourPath::from_polyline(&pts, true),
                            sew_boundary: None,
                            edge_seam_allowances: Vec::new(),
                            holes: Vec::new(),
                            internal_lines: Vec::new(),
                            notches: Vec::new(),
                            drill_points: Vec::new(),
                            grain_line: None,
                            evidence: EvidenceSource::Manual,
                            provenance_note: "Manually click-traced on CAD canvas.".to_string(),
                            operator_notes: String::new(),
                            review_state: FeatureStatus::Proposed,
                        };
                        let pid = new_piece.id.clone();
                        if let Some(tab) = self.workspace.active_tab_mut() {
                            let _ = tab.history.execute(
                                EditCommand::AddPiece {
                                    piece: Box::new(new_piece),
                                },
                                &mut tab.project,
                            );
                            tab.active_piece_id = Some(pid.clone());
                            tab.dirty = true;
                        }
                        self.workspace.active_piece_id = Some(pid);
                        self.status_bar_message =
                            "Created manually traced pattern piece.".to_string();
                    }
                    if ui.button("Clear Trace").clicked() {
                        self.trace_points.clear();
                    }
                }
                if self.active_tool == CanvasTool::EditVertex {
                    if ui.button("+ Midpoint").clicked() {
                        if let (Some(pid), Some(seg_idx)) = (
                            self.workspace.active_piece_id.clone(),
                            self.selected_seg_idx,
                        ) {
                            if let Some(tab) = self.workspace.active_tab_mut() {
                                if let Some(orig) = tab.project.pieces.iter().find(|p| p.id == pid)
                                {
                                    let mut updated = orig.clone();
                                    if seg_idx < updated.cut_boundary.segments.len() {
                                        let seg = updated.cut_boundary.segments[seg_idx].clone();
                                        let (p0, p1) = match seg {
                                            Segment::Line { start, end, .. } => (start, end),
                                            Segment::Cubic { start, end, .. } => (start, end),
                                        };
                                        let mid = WorldPointMm {
                                            x: 0.5 * (p0.x + p1.x),
                                            y: 0.5 * (p0.y + p1.y),
                                        };
                                        updated.cut_boundary.segments[seg_idx] = Segment::Line {
                                            id: format!("seg_{seg_idx}_a"),
                                            start: p0,
                                            end: mid,
                                        };
                                        updated.cut_boundary.segments.insert(
                                            seg_idx + 1,
                                            Segment::Line {
                                                id: format!("seg_{seg_idx}_b"),
                                                start: mid,
                                                end: p1,
                                            },
                                        );
                                        updated.review_state = FeatureStatus::Proposed;
                                        let _ = tab.history.execute(
                                            EditCommand::ReplacePiece {
                                                before: Box::new(orig.clone()),
                                                after: Box::new(updated),
                                            },
                                            &mut tab.project,
                                        );
                                        tab.dirty = true;
                                        self.status_bar_message = format!(
                                            "Inserted midpoint vertex on segment {seg_idx}."
                                        );
                                    }
                                }
                            }
                        }
                    }
                    if ui.button("− Vertex").clicked() {
                        if let (Some(pid), Some(seg_idx)) = (
                            self.workspace.active_piece_id.clone(),
                            self.selected_seg_idx,
                        ) {
                            if let Some(tab) = self.workspace.active_tab_mut() {
                                if let Some(orig) = tab.project.pieces.iter().find(|p| p.id == pid)
                                {
                                    if orig.cut_boundary.segments.len() > 3
                                        && seg_idx < orig.cut_boundary.segments.len()
                                    {
                                        let mut updated = orig.clone();
                                        let n = updated.cut_boundary.segments.len();
                                        let next_i = (seg_idx + 1) % n;
                                        let start = match &updated.cut_boundary.segments[seg_idx] {
                                            Segment::Line { start, .. }
                                            | Segment::Cubic { start, .. } => *start,
                                        };
                                        let end = match &updated.cut_boundary.segments[next_i] {
                                            Segment::Line { end, .. } => *end,
                                            Segment::Cubic { end, .. } => *end,
                                        };
                                        updated.cut_boundary.segments[seg_idx] = Segment::Line {
                                            id: format!("seg_{seg_idx}_j"),
                                            start,
                                            end,
                                        };
                                        updated.cut_boundary.segments.remove(next_i);
                                        updated.review_state = FeatureStatus::Proposed;
                                        let _ = tab.history.execute(
                                            EditCommand::ReplacePiece {
                                                before: Box::new(orig.clone()),
                                                after: Box::new(updated),
                                            },
                                            &mut tab.project,
                                        );
                                        tab.dirty = true;
                                        self.selected_seg_idx = None;
                                        self.status_bar_message =
                                            "Deleted vertex and rejoined adjacent edges."
                                                .to_string();
                                    }
                                }
                            }
                        }
                    }
                }
                if self.active_tool == CanvasTool::EditBezier && ui.button("Line ↔ Curve").clicked()
                {
                    if let (Some(pid), Some(seg_idx)) = (
                        self.workspace.active_piece_id.clone(),
                        self.selected_seg_idx,
                    ) {
                        if let Some(tab) = self.workspace.active_tab_mut() {
                            if let Some(orig) = tab.project.pieces.iter().find(|p| p.id == pid) {
                                let mut updated = orig.clone();
                                if let Some(seg) = updated.cut_boundary.segments.get_mut(seg_idx) {
                                    *seg = match seg.clone() {
                                        Segment::Line {
                                            id,
                                            start: p0,
                                            end: p1,
                                        } => Segment::Cubic {
                                            id,
                                            start: p0,
                                            c1: WorldPointMm {
                                                x: p0.x + (p1.x - p0.x) * 0.33,
                                                y: p0.y + (p1.y - p0.y) * 0.33,
                                            },
                                            c2: WorldPointMm {
                                                x: p0.x + (p1.x - p0.x) * 0.67,
                                                y: p0.y + (p1.y - p0.y) * 0.67,
                                            },
                                            end: p1,
                                        },
                                        Segment::Cubic {
                                            id,
                                            start: p0,
                                            end: p3,
                                            ..
                                        } => Segment::Line {
                                            id,
                                            start: p0,
                                            end: p3,
                                        },
                                    };
                                    updated.review_state = FeatureStatus::Proposed;
                                    let _ = tab.history.execute(
                                        EditCommand::ReplacePiece {
                                            before: Box::new(orig.clone()),
                                            after: Box::new(updated),
                                        },
                                        &mut tab.project,
                                    );
                                    tab.dirty = true;
                                    self.status_bar_message = format!(
                                        "Toggled segment {seg_idx} between Line and Cubic Bézier."
                                    );
                                }
                            }
                        }
                    }
                }
                if ui.button("Unfold").clicked() {
                    if let Some(pid) = self.workspace.active_piece_id.clone() {
                        if let Some(tab) = self.workspace.active_tab_mut() {
                            if let Some(orig) = tab.project.pieces.iter().find(|p| p.id == pid) {
                                let fold_edge = orig.fold_edge_index.unwrap_or(0);
                                match unfold_half_pattern(orig, fold_edge, true) {
                                    Ok(unfolded) => {
                                        let _ = tab.history.execute(
                                            EditCommand::ReplacePiece {
                                                before: Box::new(orig.clone()),
                                                after: Box::new(unfolded),
                                            },
                                            &mut tab.project,
                                        );
                                        tab.dirty = true;
                                        self.status_bar_message = format!(
                                            "Unfolded half pattern across edge {fold_edge}."
                                        );
                                    }
                                    Err(e) => {
                                        self.status_bar_message = format!("Unfold failed: {e}");
                                    }
                                }
                            }
                        }
                    }
                }
                if ui.button("Fit (F)").clicked() {
                    self.fit_canvas_to_active_project();
                }
                if ui.button("+").clicked() {
                    self.canvas.zoom_at_cursor(
                        self.canvas.viewport_w_px * 0.5,
                        self.canvas.viewport_h_px * 0.5,
                        1.25,
                    );
                }
                if ui.button("−").clicked() {
                    self.canvas.zoom_at_cursor(
                        self.canvas.viewport_w_px * 0.5,
                        self.canvas.viewport_h_px * 0.5,
                        0.8,
                    );
                }
                ui.separator();
                ui.label("BG:");
                ui.selectable_value(
                    &mut self.workspace.preferences.canvas_background,
                    CanvasBackground::Black,
                    "Black",
                );
                ui.selectable_value(
                    &mut self.workspace.preferences.canvas_background,
                    CanvasBackground::Grey,
                    "Grey",
                );
                ui.selectable_value(
                    &mut self.workspace.preferences.canvas_background,
                    CanvasBackground::White,
                    "White",
                );
                ui.separator();
                ui.checkbox(&mut self.workspace.preferences.layout.show_grid, "Grid");
                ui.checkbox(&mut self.workspace.preferences.layout.show_rulers, "Rulers");
                ui.checkbox(
                    &mut self.workspace.preferences.layout.show_raw_overlay,
                    "Raw",
                );
                ui.checkbox(&mut self.workspace.preferences.layout.snap_enabled, "Snap");
            });

            if self.workspace.preferences.operating_mode == OperatingMode::Guided {
                ui.horizontal(|ui| {
                    ui.label("Guided Step:");
                    for (st, lbl) in [
                        (GuidedStep::Capture, "1. Capture"),
                        (GuidedStep::Calibrate, "2. Calibrate"),
                        (GuidedStep::Detect, "3. Detect"),
                        (GuidedStep::Edit, "4. Edit"),
                        (GuidedStep::Export, "5. Export"),
                    ] {
                        ui.selectable_value(&mut self.workspace.guided_step, st, lbl);
                    }
                });
            }

            let avail = ui.available_size();
            let (rect, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
            self.canvas.viewport_w_px = rect.width() as f64;
            self.canvas.viewport_h_px = rect.height() as f64;

            // Zoom with mouse wheel
            if resp.hovered() {
                let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll_y.abs() > 0.1 {
                    let factor = if scroll_y > 0.0 { 1.12 } else { 0.89 };
                    if let Some(pos) = resp.hover_pos() {
                        let lx = (pos.x - rect.min.x) as f64;
                        let ly = (pos.y - rect.min.y) as f64;
                        self.canvas.zoom_at_cursor(lx, ly, factor);
                    }
                }
            }

            // Track cursor world mm
            if let Some(pos) = resp.hover_pos() {
                let lx = (pos.x - rect.min.x) as f64;
                let ly = (pos.y - rect.min.y) as f64;
                self.cursor_world_mm = Some(self.canvas.screen_to_world(lx, ly));
            } else {
                self.cursor_world_mm = None;
            }

            // Pan handling (Pan tool OR middle mouse drag)
            let is_panning = (self.active_tool == CanvasTool::Pan && resp.dragged())
                || resp.dragged_by(egui::PointerButton::Middle);
            if is_panning {
                let delta = resp.drag_delta();
                self.canvas.center_x_mm -= (delta.x as f64) / self.canvas.px_per_mm;
                self.canvas.center_y_mm += (delta.y as f64) / self.canvas.px_per_mm;
            }

            // Select tool click-to-select piece by world-mm bounding box (smallest area wins)
            if self.active_tool == CanvasTool::Select && resp.clicked() {
                if let Some(wpt) = self.cursor_world_mm {
                    let hit = self.workspace.active_tab().and_then(|tab| {
                        tab.project
                            .pieces
                            .iter()
                            .filter_map(|p| {
                                let pts = tessellate_contour_path(
                                    &p.cut_boundary,
                                    DEFAULT_CHORD_TOLERANCE_MM,
                                );
                                let (minx, miny, maxx, maxy) = bounding_box(&pts)?;
                                if wpt.x >= minx && wpt.x <= maxx && wpt.y >= miny && wpt.y <= maxy
                                {
                                    Some((
                                        p.id.clone(),
                                        p.name.clone(),
                                        (maxx - minx) * (maxy - miny),
                                    ))
                                } else {
                                    None
                                }
                            })
                            .min_by(|a, b| a.2.total_cmp(&b.2))
                    });
                    if let Some((pid, pname, _)) = hit {
                        self.workspace.active_piece_id = Some(pid.clone());
                        if let Some(tab) = self.workspace.active_tab_mut() {
                            tab.active_piece_id = Some(pid);
                        }
                        self.status_bar_message = format!("Selected piece '{pname}'.");
                    } else {
                        self.workspace.active_piece_id = None;
                        if let Some(tab) = self.workspace.active_tab_mut() {
                            tab.active_piece_id = None;
                        }
                    }
                }
            }

            // 2-point Measure tool click
            if self.active_tool == CanvasTool::Measure && resp.clicked() {
                if let Some(wpt) = self.cursor_world_mm {
                    let snapped = self.canvas.maybe_snap(wpt);
                    if self.measure_start.is_none() || self.measure_end.is_some() {
                        self.measure_start = Some(snapped);
                        self.measure_end = None;
                    } else {
                        self.measure_end = Some(snapped);
                        if let Some(a) = self.measure_start {
                            let d = a.distance_mm(snapped);
                            self.status_bar_message =
                                format!("Measured distance: {}", format_length_display(d, unit));
                        }
                    }
                }
            }

            // Click-to-trace manual contour tool
            if self.active_tool == CanvasTool::TraceContour && resp.clicked() {
                if let Some(wpt) = self.cursor_world_mm {
                    let snapped = self.canvas.maybe_snap(wpt);
                    self.trace_points.push(snapped);
                    self.status_bar_message = format!(
                        "Trace vertex #{}: ({:.1}, {:.1}) mm — click 'Close Piece' when >= 3 points.",
                        self.trace_points.len(),
                        snapped.x,
                        snapped.y
                    );
                }
            }

            // Freehand drawing tool (drag -> simplify -> create piece)
            if self.active_tool == CanvasTool::Freehand {
                if resp.drag_started() {
                    self.freehand_points.clear();
                }
                if resp.dragged() {
                    if let Some(wpt) = self.cursor_world_mm {
                        let add = self
                            .freehand_points
                            .last()
                            .map(|last| last.distance_mm(wpt) >= 2.0)
                            .unwrap_or(true);
                        if add {
                            self.freehand_points.push(wpt);
                        }
                    }
                }
                if resp.drag_stopped() && self.freehand_points.len() >= 4 {
                    let raw = std::mem::take(&mut self.freehand_points);
                    let simplified = simplify_polyline_mm(&raw, 1.5);
                    if simplified.len() >= 3 {
                        let piece_num = self
                            .workspace
                            .active_tab()
                            .map(|t| t.project.pieces.len() + 1)
                            .unwrap_or(1);
                        let piece = PatternPiece {
                            id: format!("freehand_{piece_num}"),
                            source_id: None,
                            transform_id: None,
                            name: format!("SKETCH_{piece_num}"),
                            style_code: String::new(),
                            size: String::new(),
                            quantity: 1,
                            material: String::new(),
                            side: PieceSide::Unspecified,
                            on_fold: false,
                            fold_edge_index: None,
                            boundary_role: BoundaryRole::Unknown,
                            raw_contour: raw,
                            cut_boundary: ContourPath::from_polyline(&simplified, true),
                            sew_boundary: None,
                            edge_seam_allowances: Vec::new(),
                            holes: Vec::new(),
                            internal_lines: Vec::new(),
                            notches: Vec::new(),
                            drill_points: Vec::new(),
                            grain_line: None,
                            evidence: EvidenceSource::Manual,
                            provenance_note: "Freehand sketched on CAD canvas (RDP 1.5 mm)."
                                .to_string(),
                            operator_notes: String::new(),
                            review_state: FeatureStatus::Proposed,
                        };
                        let pid = piece.id.clone();
                        if let Some(tab) = self.workspace.active_tab_mut() {
                            let _ = tab.history.execute(
                                EditCommand::AddPiece {
                                    piece: Box::new(piece),
                                },
                                &mut tab.project,
                            );
                            tab.active_piece_id = Some(pid.clone());
                            tab.dirty = true;
                        }
                        self.workspace.active_piece_id = Some(pid);
                        self.status_bar_message = format!(
                            "Created freehand piece ({} simplified vertices).",
                            simplified.len()
                        );
                    }
                }
            }

            // Vertex dragging & selection (EditVertex)
            let pick_tol_mm = 10.0 / self.canvas.px_per_mm.max(0.05);
            if self.active_tool == CanvasTool::EditVertex {
                if resp.drag_started() || resp.clicked() {
                    if let (Some(wpt), Some(pid)) =
                        (self.cursor_world_mm, self.workspace.active_piece_id.clone())
                    {
                        if let Some(tab) = self.workspace.active_tab() {
                            if let Some(piece) = tab.project.pieces.iter().find(|p| p.id == pid) {
                                let nearest = piece
                                    .cut_boundary
                                    .segments
                                    .iter()
                                    .enumerate()
                                    .map(|(i, s)| {
                                        let p0 = match s {
                                            Segment::Line { start, .. }
                                            | Segment::Cubic { start, .. } => *start,
                                        };
                                        (i, p0.distance_mm(wpt))
                                    })
                                    .min_by(|a, b| a.1.total_cmp(&b.1));
                                if let Some((idx, d)) = nearest {
                                    if d <= pick_tol_mm {
                                        self.selected_seg_idx = Some(idx);
                                        if resp.drag_started() {
                                            self.dragging_vertex_idx = Some(idx);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if resp.dragged() {
                    if let (Some(wpt), Some(pid), Some(vidx)) = (
                        self.cursor_world_mm,
                        self.workspace.active_piece_id.clone(),
                        self.dragging_vertex_idx,
                    ) {
                        let snapped = self.canvas.maybe_snap(wpt);
                        if let Some(tab) = self.workspace.active_tab_mut() {
                            if let Some(piece) = tab.project.pieces.iter_mut().find(|p| p.id == pid)
                            {
                                let n = piece.cut_boundary.segments.len();
                                if vidx < n {
                                    let prev_idx = (vidx + n - 1) % n;
                                    match &mut piece.cut_boundary.segments[vidx] {
                                        Segment::Line { start, .. }
                                        | Segment::Cubic { start, .. } => *start = snapped,
                                    }
                                    match &mut piece.cut_boundary.segments[prev_idx] {
                                        Segment::Line { end, .. } => *end = snapped,
                                        Segment::Cubic { end, .. } => *end = snapped,
                                    }
                                    piece.review_state = FeatureStatus::Proposed;
                                    tab.dirty = true;
                                }
                            }
                        }
                    }
                }
                if resp.drag_stopped() {
                    self.dragging_vertex_idx = None;
                }
            }

            // Bezier handle dragging (EditBezier)
            if self.active_tool == CanvasTool::EditBezier {
                if resp.drag_started() || resp.clicked() {
                    if let (Some(wpt), Some(pid)) =
                        (self.cursor_world_mm, self.workspace.active_piece_id.clone())
                    {
                        if let Some(tab) = self.workspace.active_tab() {
                            if let Some(piece) = tab.project.pieces.iter().find(|p| p.id == pid) {
                                let mut best: Option<(usize, BezierHandleKind, f64)> = None;
                                for (i, s) in piece.cut_boundary.segments.iter().enumerate() {
                                    if let Segment::Cubic { c1, c2, .. } = s {
                                        let d1 = c1.distance_mm(wpt);
                                        if best.map(|b| d1 < b.2).unwrap_or(true) {
                                            best = Some((i, BezierHandleKind::C1, d1));
                                        }
                                        let d2 = c2.distance_mm(wpt);
                                        if best.map(|b| d2 < b.2).unwrap_or(true) {
                                            best = Some((i, BezierHandleKind::C2, d2));
                                        }
                                    }
                                }
                                if let Some((idx, kind, d)) = best {
                                    if d <= pick_tol_mm {
                                        self.selected_seg_idx = Some(idx);
                                        if resp.drag_started() {
                                            self.dragging_handle = Some((idx, kind));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if resp.dragged() {
                    if let (Some(wpt), Some(pid), Some((sidx, kind))) = (
                        self.cursor_world_mm,
                        self.workspace.active_piece_id.clone(),
                        self.dragging_handle,
                    ) {
                        if let Some(tab) = self.workspace.active_tab_mut() {
                            if let Some(piece) = tab.project.pieces.iter_mut().find(|p| p.id == pid)
                            {
                                if let Some(Segment::Cubic { c1, c2, .. }) =
                                    piece.cut_boundary.segments.get_mut(sidx)
                                {
                                    match kind {
                                        BezierHandleKind::C1 => *c1 = wpt,
                                        BezierHandleKind::C2 => *c2 = wpt,
                                    }
                                    piece.review_state = FeatureStatus::Proposed;
                                    tab.dirty = true;
                                }
                            }
                        }
                    }
                }
                if resp.drag_stopped() {
                    self.dragging_handle = None;
                }
            }

            // Place V-notch on active piece
            if self.active_tool == CanvasTool::PlaceNotch && resp.clicked() {
                if let (Some(wpt), Some(pid)) =
                    (self.cursor_world_mm, self.workspace.active_piece_id.clone())
                {
                    if let Some(tab) = self.workspace.active_tab_mut() {
                        if let Some(orig) = tab.project.pieces.iter().find(|p| p.id == pid) {
                            let mut updated = orig.clone();
                            let n_id = format!("{}_n{}", updated.id, updated.notches.len() + 1);
                            updated.notches.push(Notch {
                                id: n_id,
                                kind: NotchKind::V,
                                edge_index: self.selected_seg_idx.unwrap_or(0),
                                arc_length_mm: 0.0,
                                depth_mm: 5.0,
                                width_mm: 5.0,
                                anchor: self.canvas.maybe_snap(wpt),
                                inward_normal: (0.0, -1.0),
                                source: EvidenceSource::Manual,
                                status: FeatureStatus::Confirmed,
                            });
                            updated.review_state = FeatureStatus::Proposed;
                            let _ = tab.history.execute(
                                EditCommand::ReplacePiece {
                                    before: Box::new(orig.clone()),
                                    after: Box::new(updated),
                                },
                                &mut tab.project,
                            );
                            tab.dirty = true;
                            self.status_bar_message = "Placed V-notch on active piece.".to_string();
                        }
                    }
                }
            }

            // Place drill hole on active piece
            if self.active_tool == CanvasTool::PlaceDrill && resp.clicked() {
                if let (Some(wpt), Some(pid)) =
                    (self.cursor_world_mm, self.workspace.active_piece_id.clone())
                {
                    if let Some(tab) = self.workspace.active_tab_mut() {
                        if let Some(orig) = tab.project.pieces.iter().find(|p| p.id == pid) {
                            let mut updated = orig.clone();
                            let d_idx = updated.drill_points.len() + 1;
                            updated.drill_points.push(DrillPoint {
                                id: format!("{}_d{}", updated.id, d_idx),
                                label: format!("Drill {d_idx}"),
                                position: self.canvas.maybe_snap(wpt),
                                diameter_mm: 4.0,
                                source: EvidenceSource::Manual,
                                status: FeatureStatus::Confirmed,
                            });
                            updated.review_state = FeatureStatus::Proposed;
                            let _ = tab.history.execute(
                                EditCommand::ReplacePiece {
                                    before: Box::new(orig.clone()),
                                    after: Box::new(updated),
                                },
                                &mut tab.project,
                            );
                            tab.dirty = true;
                            self.status_bar_message =
                                "Placed 4 mm drill hole on active piece.".to_string();
                        }
                    }
                }
            }

            // 2-click Grainline placement on active piece
            if self.active_tool == CanvasTool::PlaceGrain && resp.clicked() {
                if let (Some(wpt), Some(pid)) =
                    (self.cursor_world_mm, self.workspace.active_piece_id.clone())
                {
                    let snapped = self.canvas.maybe_snap(wpt);
                    if let Some(start) = self.grain_start_pending.take() {
                        if let Some(tab) = self.workspace.active_tab_mut() {
                            if let Some(orig) = tab.project.pieces.iter().find(|p| p.id == pid) {
                                let mut updated = orig.clone();
                                updated.grain_line = Some(GrainLine {
                                    id: format!("{}_grain", updated.id),
                                    start,
                                    end: snapped,
                                    directed: true,
                                    source: EvidenceSource::Manual,
                                    status: FeatureStatus::Confirmed,
                                });
                                updated.review_state = FeatureStatus::Proposed;
                                let _ = tab.history.execute(
                                    EditCommand::ReplacePiece {
                                        before: Box::new(orig.clone()),
                                        after: Box::new(updated),
                                    },
                                    &mut tab.project,
                                );
                                tab.dirty = true;
                                self.status_bar_message =
                                    "Updated directed grainline on active piece.".to_string();
                            }
                        }
                    } else {
                        self.grain_start_pending = Some(snapped);
                        self.status_bar_message =
                            "Grainline start set — click end point.".to_string();
                    }
                }
            }

            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 0.0, c32(bg.rgb()));

            let to_screen = |wx: f64, wy: f64| -> Pos2 {
                let (sx, sy) = self.canvas.world_to_screen(WorldPointMm { x: wx, y: wy });
                Pos2::new(rect.min.x + sx as f32, rect.min.y + sy as f32)
            };

            // Grid
            if self.workspace.preferences.layout.show_grid {
                let step = nice_grid_step_mm(self.canvas.px_per_mm);
                let tl = self.canvas.screen_to_world(0.0, 0.0);
                let br = self
                    .canvas
                    .screen_to_world(rect.width() as f64, rect.height() as f64);
                let grid_col = c32(pal.raw_contour).gamma_multiply(0.35);
                let x0 = (tl.x.min(br.x) / step).floor() * step;
                let x1 = tl.x.max(br.x);
                let mut gx = x0;
                while gx <= x1 {
                    let p0 = to_screen(gx, tl.y.min(br.y));
                    let p1 = to_screen(gx, tl.y.max(br.y));
                    painter.line_segment([p0, p1], Stroke::new(1.0, grid_col));
                    gx += step;
                }
                let y0 = (tl.y.min(br.y) / step).floor() * step;
                let y1 = tl.y.max(br.y);
                let mut gy = y0;
                while gy <= y1 {
                    let p0 = to_screen(tl.x.min(br.x), gy);
                    let p1 = to_screen(tl.x.max(br.x), gy);
                    painter.line_segment([p0, p1], Stroke::new(1.0, grid_col));
                    gy += step;
                }
            }

            // Render active project geometry
            if let Some(tab) = self.workspace.active_tab() {
                for piece in &tab.project.pieces {
                    let is_sel = self.workspace.active_piece_id.as_deref() == Some(&piece.id);
                    if self.workspace.preferences.layout.show_raw_overlay
                        && piece.raw_contour.len() >= 2
                    {
                        let rcol = c32(pal.raw_contour);
                        for i in 0..piece.raw_contour.len() {
                            let a = piece.raw_contour[i];
                            let b = piece.raw_contour[(i + 1) % piece.raw_contour.len()];
                            painter.line_segment(
                                [to_screen(a.x, a.y), to_screen(b.x, b.y)],
                                Stroke::new(1.0, rcol),
                            );
                        }
                    }

                    // Cut boundary (tessellated cubic Béziers)
                    let cut_pts =
                        tessellate_contour_path(&piece.cut_boundary, DEFAULT_CHORD_TOLERANCE_MM);
                    let cut_col = if is_sel {
                        c32(pal.confirmed_feature)
                    } else {
                        c32(pal.cut_boundary)
                    };
                    let cut_stroke = Stroke::new(if is_sel { 2.4 } else { 1.8 }, cut_col);
                    draw_poly(
                        &painter,
                        &cut_pts,
                        piece.cut_boundary.closed,
                        &to_screen,
                        cut_stroke,
                    );

                    // Sew boundary
                    if let Some(sew) = &piece.sew_boundary {
                        let sew_pts = tessellate_contour_path(sew, DEFAULT_CHORD_TOLERANCE_MM);
                        draw_poly(
                            &painter,
                            &sew_pts,
                            sew.closed,
                            &to_screen,
                            Stroke::new(1.3, c32(pal.sew_boundary)),
                        );
                    }

                    // Holes
                    for hole in &piece.holes {
                        let hp = tessellate_contour_path(hole, DEFAULT_CHORD_TOLERANCE_MM);
                        draw_poly(
                            &painter,
                            &hp,
                            hole.closed,
                            &to_screen,
                            Stroke::new(1.4, c32(pal.sew_boundary)),
                        );
                    }

                    // Notches
                    for notch in &piece.notches {
                        if notch.status == FeatureStatus::Rejected {
                            continue;
                        }
                        if notch.status == FeatureStatus::Proposed
                            && !self.properties.show_proposed_features
                        {
                            continue;
                        }
                        let col = if notch.status == FeatureStatus::Confirmed {
                            c32(pal.confirmed_feature)
                        } else {
                            c32(pal.proposed_feature)
                        };
                        let (nx, ny) = notch.inward_normal;
                        let (tx, ty) = (-ny, nx);
                        let tip_w = (
                            notch.anchor.x + nx * notch.depth_mm,
                            notch.anchor.y + ny * notch.depth_mm,
                        );
                        let p0 = to_screen(notch.anchor.x, notch.anchor.y);
                        match notch.kind {
                            NotchKind::V if notch.width_mm > 0.0 => {
                                let hw = notch.width_mm * 0.5;
                                let w1 =
                                    to_screen(notch.anchor.x - tx * hw, notch.anchor.y - ty * hw);
                                let tip = to_screen(tip_w.0, tip_w.1);
                                let w2 =
                                    to_screen(notch.anchor.x + tx * hw, notch.anchor.y + ty * hw);
                                painter.line_segment([w1, tip], Stroke::new(2.0, col));
                                painter.line_segment([tip, w2], Stroke::new(2.0, col));
                            }
                            NotchKind::U if notch.width_mm > 0.0 => {
                                let hw = notch.width_mm * 0.5;
                                let w1 =
                                    to_screen(notch.anchor.x - tx * hw, notch.anchor.y - ty * hw);
                                let w2 = to_screen(tip_w.0 - tx * hw, tip_w.1 - ty * hw);
                                let w3 = to_screen(tip_w.0 + tx * hw, tip_w.1 + ty * hw);
                                let w4 =
                                    to_screen(notch.anchor.x + tx * hw, notch.anchor.y + ty * hw);
                                painter.line_segment([w1, w2], Stroke::new(2.0, col));
                                painter.line_segment([w2, w3], Stroke::new(2.0, col));
                                painter.line_segment([w3, w4], Stroke::new(2.0, col));
                            }
                            _ => {
                                let p1 = to_screen(tip_w.0, tip_w.1);
                                painter.line_segment([p0, p1], Stroke::new(2.0, col));
                            }
                        }
                        painter.circle_stroke(p0, 3.0, Stroke::new(1.1, col));
                    }

                    // Drill holes
                    for drill in &piece.drill_points {
                        if drill.status == FeatureStatus::Rejected {
                            continue;
                        }
                        let col = if drill.status == FeatureStatus::Confirmed {
                            c32(pal.confirmed_feature)
                        } else {
                            c32(pal.proposed_feature)
                        };
                        let c = to_screen(drill.position.x, drill.position.y);
                        let r_px =
                            (drill.diameter_mm * 0.5 * self.canvas.px_per_mm).max(3.5) as f32;
                        painter.circle_stroke(c, r_px, Stroke::new(1.5, col));
                    }

                    // Internal lines (folds, darts, reference marks)
                    for iline in &piece.internal_lines {
                        if iline.status == FeatureStatus::Rejected {
                            continue;
                        }
                        if iline.status == FeatureStatus::Proposed
                            && !self.properties.show_proposed_features
                        {
                            continue;
                        }
                        let col = if iline.status == FeatureStatus::Confirmed {
                            c32(pal.grain_and_fold)
                        } else {
                            c32(pal.proposed_feature)
                        };
                        let ip = tessellate_contour_path(&iline.path, DEFAULT_CHORD_TOLERANCE_MM);
                        draw_poly(
                            &painter,
                            &ip,
                            iline.path.closed,
                            &to_screen,
                            Stroke::new(1.3, col),
                        );
                    }

                    // Grainline
                    if let Some(g) = &piece.grain_line {
                        let visible = g.status != FeatureStatus::Rejected
                            && (g.status != FeatureStatus::Proposed
                                || self.properties.show_proposed_features);
                        if visible {
                            let col = if g.status == FeatureStatus::Confirmed {
                                c32(pal.confirmed_feature)
                            } else {
                                c32(pal.proposed_feature)
                            };
                            let p0 = to_screen(g.start.x, g.start.y);
                            let p1 = to_screen(g.end.x, g.end.y);
                            painter.line_segment([p0, p1], Stroke::new(1.6, col));
                            painter.circle_filled(p0, 2.5, col);
                            painter.circle_filled(p1, 2.5, col);
                            if g.directed {
                                let dx = g.end.x - g.start.x;
                                let dy = g.end.y - g.start.y;
                                let len = dx.hypot(dy);
                                if len > 1e-3 {
                                    let ux = dx / len;
                                    let uy = dy / len;
                                    let head = (len * 0.14).clamp(4.0, 12.0);
                                    let wing = head * 0.45;
                                    let a1 = to_screen(
                                        g.end.x - ux * head - uy * wing,
                                        g.end.y - uy * head + ux * wing,
                                    );
                                    let a2 = to_screen(
                                        g.end.x - ux * head + uy * wing,
                                        g.end.y - uy * head - ux * wing,
                                    );
                                    painter.line_segment([a1, p1], Stroke::new(1.6, col));
                                    painter.line_segment([a2, p1], Stroke::new(1.6, col));
                                }
                            }
                        }
                    }

                    // Vertex & Bézier handle overlays in editing modes
                    if is_sel
                        && matches!(
                            self.active_tool,
                            CanvasTool::EditVertex | CanvasTool::EditBezier
                        )
                    {
                        for (sidx, seg) in piece.cut_boundary.segments.iter().enumerate() {
                            let p0 = match seg {
                                Segment::Line { start, .. } | Segment::Cubic { start, .. } => {
                                    *start
                                }
                            };
                            let sp0 = to_screen(p0.x, p0.y);
                            let vcol = if self.selected_seg_idx == Some(sidx) {
                                c32(pal.confirmed_feature)
                            } else {
                                c32(pal.ruler_text)
                            };
                            painter.circle_filled(sp0, 4.0, vcol);
                            if self.active_tool == CanvasTool::EditBezier {
                                if let Segment::Cubic { c1, c2, end, .. } = seg {
                                    let sc1 = to_screen(c1.x, c1.y);
                                    let sc2 = to_screen(c2.x, c2.y);
                                    let sp3 = to_screen(end.x, end.y);
                                    let hcol = c32(pal.proposed_feature);
                                    painter.line_segment([sp0, sc1], Stroke::new(1.0, hcol));
                                    painter.line_segment([sp3, sc2], Stroke::new(1.0, hcol));
                                    painter.circle_stroke(sc1, 4.5, Stroke::new(1.5, hcol));
                                    painter.circle_stroke(sc2, 4.5, Stroke::new(1.5, hcol));
                                }
                            }
                        }
                    }

                    // Piece label at centroid
                    if !cut_pts.is_empty() {
                        let cx = cut_pts.iter().map(|p| p.x).sum::<f64>() / cut_pts.len() as f64;
                        let cy = cut_pts.iter().map(|p| p.y).sum::<f64>() / cut_pts.len() as f64;
                        painter.text(
                            to_screen(cx, cy),
                            Align2::CENTER_CENTER,
                            format!("{} (x{})", piece.name, piece.quantity),
                            FontId::proportional(13.0),
                            c32(pal.ruler_text),
                        );
                    }
                }
                // Live trace / freehand preview overlays
                if !self.trace_points.is_empty() {
                    let tcol = c32(pal.proposed_feature);
                    for i in 0..self.trace_points.len() {
                        let sp = to_screen(self.trace_points[i].x, self.trace_points[i].y);
                        painter.circle_filled(sp, 3.5, tcol);
                        if i + 1 < self.trace_points.len() {
                            let sp2 =
                                to_screen(self.trace_points[i + 1].x, self.trace_points[i + 1].y);
                            painter.line_segment([sp, sp2], Stroke::new(1.8, tcol));
                        }
                    }
                }
                if self.freehand_points.len() >= 2 {
                    let fcol = c32(pal.proposed_feature);
                    for w in self.freehand_points.windows(2) {
                        painter.line_segment(
                            [to_screen(w[0].x, w[0].y), to_screen(w[1].x, w[1].y)],
                            Stroke::new(1.6, fcol),
                        );
                    }
                }
            } else {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "No active pattern. Use Home → New Synthetic Demo Tab or Digitize.",
                    FontId::proportional(15.0),
                    c32(pal.ruler_text),
                );
            }

            // Measure overlay
            if let Some(a) = self.measure_start {
                let b = self.measure_end.or(self.cursor_world_mm).unwrap_or(a);
                let pa = to_screen(a.x, a.y);
                let pb = to_screen(b.x, b.y);
                let col = c32(pal.confirmed_feature);
                painter.line_segment([pa, pb], Stroke::new(1.8, col));
                painter.circle_filled(pa, 3.5, col);
                painter.circle_filled(pb, 3.5, col);
                let mid = Pos2::new((pa.x + pb.x) * 0.5, (pa.y + pb.y) * 0.5 - 10.0);
                painter.text(
                    mid,
                    Align2::CENTER_BOTTOM,
                    format_length_display(a.distance_mm(b), unit),
                    FontId::monospace(12.5),
                    col,
                );
            }

            // Rulers & 100 mm scale bar
            let text_col = c32(pal.ruler_text);
            if self.workspace.preferences.layout.show_rulers {
                painter.rect_stroke(
                    rect,
                    0.0,
                    Stroke::new(1.0, c32(pal.raw_contour).gamma_multiply(0.6)),
                    StrokeKind::Inside,
                );
                // Numeric mm tick marks along top and left edges
                let step = nice_grid_step_mm(self.canvas.px_per_mm);
                let tl = self.canvas.screen_to_world(0.0, 0.0);
                let br = self
                    .canvas
                    .screen_to_world(rect.width() as f64, rect.height() as f64);
                let mut gx = (tl.x.min(br.x) / step).floor() * step;
                while gx <= tl.x.max(br.x) {
                    let sx = to_screen(gx, 0.0).x;
                    if sx >= rect.min.x + 28.0 && sx <= rect.max.x - 16.0 {
                        painter.line_segment(
                            [Pos2::new(sx, rect.min.y), Pos2::new(sx, rect.min.y + 6.0)],
                            Stroke::new(1.0, text_col),
                        );
                        painter.text(
                            Pos2::new(sx + 2.0, rect.min.y + 24.0),
                            Align2::LEFT_TOP,
                            format!("{gx:.0}"),
                            FontId::monospace(10.0),
                            text_col.gamma_multiply(0.85),
                        );
                    }
                    gx += step;
                }
                let mut gy = (tl.y.min(br.y) / step).floor() * step;
                while gy <= tl.y.max(br.y) {
                    let sy = to_screen(0.0, gy).y;
                    if sy >= rect.min.y + 40.0 && sy <= rect.max.y - 32.0 {
                        painter.line_segment(
                            [Pos2::new(rect.min.x, sy), Pos2::new(rect.min.x + 6.0, sy)],
                            Stroke::new(1.0, text_col),
                        );
                        painter.text(
                            Pos2::new(rect.min.x + 8.0, sy),
                            Align2::LEFT_CENTER,
                            format!("{gy:.0}"),
                            FontId::monospace(10.0),
                            text_col.gamma_multiply(0.85),
                        );
                    }
                    gy += step;
                }
                let bar_px = (100.0 * self.canvas.px_per_mm) as f32;
                let bx0 = rect.min.x + 16.0;
                let by = rect.max.y - 18.0;
                painter.line_segment(
                    [Pos2::new(bx0, by), Pos2::new(bx0 + bar_px, by)],
                    Stroke::new(2.0, text_col),
                );
                painter.text(
                    Pos2::new(bx0, by - 4.0),
                    Align2::LEFT_BOTTOM,
                    "100.0 mm ref bar",
                    FontId::monospace(11.0),
                    text_col,
                );
            }

            painter.text(
                rect.min + Vec2::new(12.0, 10.0),
                Align2::LEFT_TOP,
                format!(
                    "{DISPLAY_LOCKUP} | {} BG | {:.2} px/mm",
                    bg.label(),
                    self.canvas.px_per_mm
                ),
                FontId::proportional(12.5),
                text_col,
            );
        }

        fn render_grading(&mut self, ui: &mut egui::Ui) {
            ui.heading("Garment Size Grading Workspace");
            ui.colored_label(
                Color32::from_rgb(160, 210, 255),
                "Explicit rules only: scanCAD never invents or guesses garment grading increments.",
            );
            let active_piece = self.workspace.active_tab().and_then(|tab| {
                let target_id = self
                    .workspace
                    .active_piece_id
                    .as_deref()
                    .or(tab.active_piece_id.as_deref());
                target_id
                    .and_then(|id| tab.project.pieces.iter().find(|p| p.id == id))
                    .or_else(|| tab.project.pieces.first())
                    .cloned()
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Base Size:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.grading.base_size_name)
                        .desired_width(60.0),
                );
                ui.label("Sizes (comma-sep):");
                ui.add(
                    egui::TextEdit::singleline(&mut self.grading.target_sizes_input)
                        .desired_width(140.0),
                );
                ui.label("Units:");
                ui.selectable_value(&mut self.grading.input_unit, DisplayUnit::Mm, "mm");
                ui.selectable_value(&mut self.grading.input_unit, DisplayUnit::Cm, "cm");
                ui.selectable_value(&mut self.grading.input_unit, DisplayUnit::Inch, "in");
                if ui.button("Load Active Piece Vertices").clicked() {
                    if let Some(p) = &active_piece {
                        self.grading.load_rows_for_piece(p);
                    } else {
                        self.grading.status_message =
                            "Open a project with at least one pattern piece first.".to_string();
                    }
                }
                if ui.button("Generate Size Set").clicked() {
                    if let Some(p) = &active_piece {
                        if let Err(e) = self.grading.generate_size_set(p) {
                            self.grading.status_message = format!("Grading error: {e}");
                        }
                    }
                }
            });
            ui.label(&self.grading.status_message);

            let suffix = unit_suffix(self.grading.input_unit);
            egui::ScrollArea::vertical()
                .id_salt("grading_rules_scroll")
                .max_height(180.0)
                .show(ui, |ui| {
                    egui::Grid::new("grading_rule_grid")
                        .striped(true)
                        .show(ui, |ui| {
                            ui.strong("Vertex");
                            ui.strong(format!("ΔX ({suffix}/step)"));
                            ui.strong(format!("ΔY ({suffix}/step)"));
                            ui.end_row();
                            for row in &mut self.grading.rule_rows {
                                ui.label(&row.label);
                                ui.add(
                                    egui::TextEdit::singleline(&mut row.dx_input)
                                        .desired_width(70.0),
                                );
                                ui.add(
                                    egui::TextEdit::singleline(&mut row.dy_input)
                                        .desired_width(70.0),
                                );
                                ui.end_row();
                            }
                        });
                });

            if !self.grading.generated_sizes.is_empty() {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Size Visibility:");
                    for entry in &mut self.grading.generated_sizes {
                        let [r, g, b] = entry.color_rgb;
                        let tag = if entry.qc.valid_for_draft_export {
                            "OK"
                        } else {
                            "QC!"
                        };
                        ui.checkbox(
                            &mut entry.visible,
                            egui::RichText::new(format!(
                                "{} [{tag} {:.0}×{:.0} mm]",
                                entry.size_name, entry.qc.bbox_width_mm, entry.qc.bbox_height_mm
                            ))
                            .color(Color32::from_rgb(r, g, b)),
                        );
                    }
                });

                // Overlapping graded size-set preview canvas
                let desired = Vec2::new(ui.available_width().max(320.0), 260.0);
                let (rect, _resp) = ui.allocate_exact_size(desired, Sense::hover());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 4.0, Color32::from_rgb(20, 22, 26));
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_y = f64::INFINITY;
                let mut max_y = f64::NEG_INFINITY;
                for entry in self.grading.generated_sizes.iter().filter(|e| e.visible) {
                    let pts = tessellate_contour_path(
                        &entry.piece.cut_boundary,
                        DEFAULT_CHORD_TOLERANCE_MM,
                    );
                    if let Some((a, b, c, d)) = bounding_box(&pts) {
                        min_x = min_x.min(a);
                        min_y = min_y.min(b);
                        max_x = max_x.max(c);
                        max_y = max_y.max(d);
                    }
                }
                if min_x.is_finite() && max_x > min_x && max_y > min_y {
                    let pad = 20.0_f32;
                    let sx = (rect.width() - pad * 2.0) / (max_x - min_x) as f32;
                    let sy = (rect.height() - pad * 2.0) / (max_y - min_y) as f32;
                    let scale = sx.min(sy).max(0.01);
                    let to_screen = |p: WorldPointMm| -> Pos2 {
                        Pos2::new(
                            rect.left() + pad + (p.x - min_x) as f32 * scale,
                            rect.bottom() - pad - (p.y - min_y) as f32 * scale,
                        )
                    };
                    for entry in self.grading.generated_sizes.iter().filter(|e| e.visible) {
                        let [r, g, b] = entry.color_rgb;
                        let col = Color32::from_rgb(r, g, b);
                        let pts = tessellate_contour_path(
                            &entry.piece.cut_boundary,
                            DEFAULT_CHORD_TOLERANCE_MM,
                        );
                        if pts.len() >= 2 {
                            let mut sp: Vec<Pos2> = pts.iter().copied().map(to_screen).collect();
                            if entry.piece.cut_boundary.closed {
                                sp.push(sp[0]);
                            }
                            painter.add(egui::Shape::line(sp, Stroke::new(1.8, col)));
                        }
                    }
                }

                ui.horizontal_wrapped(|ui| {
                    ui.label("Export dir:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.grading.export_dir)
                            .desired_width(200.0),
                    );
                    if ui.button("Export All Valid Sizes (AAMA DXF)").clicked() {
                        let dir = PathBuf::from(&self.grading.export_dir);
                        let mut saved = 0usize;
                        let mut failed = 0usize;
                        for entry in &self.grading.generated_sizes {
                            if !entry.qc.valid_for_draft_export {
                                failed += 1;
                                continue;
                            }
                            let mut proj = Project::new(
                                format!("graded_{}", entry.size_name),
                                format!("{} Size {}", entry.piece.name, entry.size_name),
                            );
                            proj.pieces.push(entry.piece.clone());
                            if let Ok(dxf) = export_draft_dxf(&proj, DxfDialect::Aama) {
                                let out_p = dir.join(format!("{}.dxf", entry.piece.name));
                                if write_atomic(&out_p, dxf.dxf_ascii.as_bytes()).is_ok() {
                                    saved += 1;
                                } else {
                                    failed += 1;
                                }
                            } else {
                                failed += 1;
                            }
                        }
                        self.grading.status_message = format!(
                            "Exported {saved} graded DXF file(s) to '{}' (skipped/failed: {failed}).",
                            dir.display()
                        );
                    }
                });
            }
        }

        fn render_compare(&mut self, ui: &mut egui::Ui) {
            ui.heading("Measurements & Raw-vs-Edited Comparison");
            let unit = self.workspace.preferences.display_unit;
            if let Some(tab) = self.workspace.active_tab() {
                for piece in &tab.project.pieces {
                    let perim = contour_path_length_mm(&piece.cut_boundary, 32);
                    let mut pstate = self.properties.clone();
                    pstate.refresh_comparison(piece);
                    ui.group(|ui| {
                        ui.strong(format!("{} (qty {}, {:?})", piece.name, piece.quantity, piece.review_state));
                        ui.label(format!(
                            "Cut perimeter: {} | Holes: {} | Notches: {} | Drills: {}",
                            format_length_display(perim, unit),
                            piece.holes.len(),
                            piece.notches.len(),
                            piece.drill_points.len()
                        ));
                        if let Some(cmp) = &pstate.last_comparison {
                            ui.label(format!(
                                "Raw vs Edited → W diff: {:.3} mm | H diff: {:.3} mm | Max dev: {:.3} mm | Mean dev: {:.3} mm",
                                cmp.width_diff_mm,
                                cmp.height_diff_mm,
                                cmp.max_vertex_deviation_mm,
                                cmp.mean_vertex_deviation_mm
                            ));
                        }
                    });
                }
            } else {
                ui.label(
                    "Open a project to inspect pattern measurements and raw-vs-edited deviations.",
                );
            }
        }

        fn render_export(&mut self, ui: &mut egui::Ui) {
            ui.heading("Export & QC Gate");
            ui.horizontal(|ui| {
                ui.label("Output directory:");
                ui.text_edit_singleline(&mut self.export_output_dir);
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.export_dialog.export_dxf_aama, "DXF-AAMA");
                ui.checkbox(&mut self.export_dialog.export_dxf_astm, "DXF-ASTM");
                ui.checkbox(&mut self.export_dialog.export_dxf_generic, "Generic DXF");
                ui.checkbox(&mut self.export_dialog.export_svg, "SVG (1:1)");
                ui.checkbox(&mut self.export_dialog.export_pdf, "PDF (1:1)");
                ui.checkbox(&mut self.export_dialog.export_csv, "CSV");
                ui.checkbox(&mut self.export_dialog.export_png, "PNG");
                ui.checkbox(&mut self.export_qc_json, "QC JSON");
                ui.checkbox(&mut self.export_qc_md, "QC Markdown");
                ui.checkbox(&mut self.export_separate_dxf, "Separate AAMA DXF");
                ui.checkbox(&mut self.export_scancad_zip, "Project .scancad ZIP");
            });
            ui.horizontal(|ui| {
                ui.label("PDF:");
                ui.selectable_value(
                    &mut self.export_dialog.pdf_mode,
                    ExportPdfChoice::FullSize,
                    "Full",
                );
                ui.selectable_value(
                    &mut self.export_dialog.pdf_mode,
                    ExportPdfChoice::TiledA4,
                    "Tiled A4",
                );
                ui.selectable_value(
                    &mut self.export_dialog.pdf_mode,
                    ExportPdfChoice::TiledA3,
                    "Tiled A3",
                );
            });
            if let Some(tab) = self.workspace.active_tab() {
                let findings = validate_project(&tab.project);
                let label = classify_export_label(&tab.project, &findings);
                let errors = findings
                    .iter()
                    .filter(|f| f.severity == Severity::Error)
                    .count();
                let warnings = findings
                    .iter()
                    .filter(|f| f.severity == Severity::Warning)
                    .count();
                self.export_dialog.last_computed_label = label;
                ui.label(format!(
                    "Current classification: {} | errors: {errors} | warnings: {warnings} (Optitex PDS 25 verification required before factory use)",
                    label.as_str()
                ));
            }
            if ui.button("Export Selected Formats Atomically").clicked() {
                self.execute_export();
            }
            ui.separator();
            for line in &self.export_log {
                ui.label(line);
            }
        }

        fn execute_export(&mut self) {
            self.export_log.clear();
            let Some(tab) = self.workspace.active_tab() else {
                self.export_log
                    .push("No active project to export.".to_string());
                return;
            };
            let out_dir = PathBuf::from(&self.export_output_dir);
            if let Err(e) = std::fs::create_dir_all(&out_dir) {
                self.export_log.push(format!("mkdir error: {e}"));
                return;
            }
            let p = &tab.project;
            let write_res = |log: &mut Vec<String>, name: &str, bytes: &[u8]| {
                let dst = out_dir.join(name);
                match write_atomic(&dst, bytes) {
                    Ok(()) => log.push(format!("OK: {}", dst.display())),
                    Err(e) => log.push(format!("ERR {}: {e}", dst.display())),
                }
            };
            if self.export_dialog.export_dxf_aama {
                match export_draft_dxf(p, DxfDialect::Aama) {
                    Ok(res) => {
                        write_res(
                            &mut self.export_log,
                            "pattern_aama.dxf",
                            res.dxf_ascii.as_bytes(),
                        );
                        let aud = audit_dxf_ascii(&res.dxf_ascii, Some(DxfDialect::Aama));
                        self.export_log.push(format!(
                            "  AAMA self-audit: valid={} blocks={} closed={} errors={} warnings={}",
                            aud.valid,
                            aud.blocks.len(),
                            aud.closed_polyline_count,
                            aud.errors.len(),
                            aud.warnings.len()
                        ));
                    }
                    Err(e) => self.export_log.push(format!("AAMA error: {e}")),
                }
            }
            if self.export_dialog.export_dxf_astm {
                match export_draft_dxf(p, DxfDialect::Astm) {
                    Ok(res) => {
                        write_res(
                            &mut self.export_log,
                            "pattern_astm.dxf",
                            res.dxf_ascii.as_bytes(),
                        );
                        let aud = audit_dxf_ascii(&res.dxf_ascii, Some(DxfDialect::Astm));
                        self.export_log.push(format!(
                            "  ASTM self-audit: valid={} blocks={} closed={} errors={} warnings={}",
                            aud.valid,
                            aud.blocks.len(),
                            aud.closed_polyline_count,
                            aud.errors.len(),
                            aud.warnings.len()
                        ));
                    }
                    Err(e) => self.export_log.push(format!("ASTM error: {e}")),
                }
            }
            if self.export_dialog.export_dxf_generic {
                match export_draft_dxf(p, DxfDialect::Generic) {
                    Ok(res) => {
                        write_res(
                            &mut self.export_log,
                            "pattern_generic.dxf",
                            res.dxf_ascii.as_bytes(),
                        );
                        let aud = audit_dxf_ascii(&res.dxf_ascii, Some(DxfDialect::Generic));
                        self.export_log.push(format!(
                            "  GENERIC self-audit: valid={} blocks={} closed={} errors={} warnings={}",
                            aud.valid,
                            aud.blocks.len(),
                            aud.closed_polyline_count,
                            aud.errors.len(),
                            aud.warnings.len()
                        ));
                    }
                    Err(e) => self.export_log.push(format!("Generic DXF error: {e}")),
                }
            }
            if self.export_dialog.export_svg {
                match export_project_svg(p) {
                    Ok((svg_text, _label)) => {
                        write_res(&mut self.export_log, "pattern.svg", svg_text.as_bytes())
                    }
                    Err(e) => self.export_log.push(format!("SVG error: {e}")),
                }
            }
            if self.export_dialog.export_pdf {
                let mode = match self.export_dialog.pdf_mode {
                    ExportPdfChoice::FullSize => PdfPageMode::FullSize { margin_mm: 20.0 },
                    ExportPdfChoice::TiledA4 => PdfPageMode::TiledA4 { margin_mm: 10.0 },
                    ExportPdfChoice::TiledA3 | ExportPdfChoice::TiledCustom => {
                        PdfPageMode::TiledA3 { margin_mm: 10.0 }
                    }
                };
                match export_project_pdf(p, mode) {
                    Ok((pdf_bytes, _pages, _label)) => {
                        write_res(&mut self.export_log, "pattern.pdf", &pdf_bytes)
                    }
                    Err(e) => self.export_log.push(format!("PDF error: {e}")),
                }
            }
            if self.export_dialog.export_csv {
                let csv = export_project_csv(p);
                write_res(&mut self.export_log, "pattern_metrics.csv", csv.as_bytes());
            }
            if self.export_dialog.export_png {
                match export_project_png(p, 1000, 700, true) {
                    Ok(bytes) => write_res(&mut self.export_log, "pattern_preview.png", &bytes),
                    Err(e) => self.export_log.push(format!("PNG error: {e}")),
                }
            }
            if self.export_qc_json {
                match export_draft_dxf(p, DxfDialect::Aama) {
                    Ok(res) => {
                        let rep = build_loss_report(p, &res.report, &res.findings);
                        write_res(
                            &mut self.export_log,
                            "qc_report.json",
                            format_qc_report_json(&rep).as_bytes(),
                        );
                    }
                    Err(e) => self.export_log.push(format!("QC JSON error: {e}")),
                }
            }
            if self.export_qc_md {
                match export_draft_dxf(p, DxfDialect::Aama) {
                    Ok(res) => {
                        let rep = build_loss_report(p, &res.report, &res.findings);
                        write_res(
                            &mut self.export_log,
                            "qc_report.md",
                            format_qc_report_md(&rep).as_bytes(),
                        );
                    }
                    Err(e) => self.export_log.push(format!("QC MD error: {e}")),
                }
            }
            if self.export_separate_dxf {
                match export_separate_pieces_dxf(p, DxfDialect::Aama) {
                    Ok(files) => {
                        let sep_dir = out_dir.join("pieces");
                        if let Err(e) = std::fs::create_dir_all(&sep_dir) {
                            self.export_log.push(format!("Separate dir error: {e}"));
                        } else {
                            let mut count = 0usize;
                            for (name, res) in &files {
                                let dst = sep_dir.join(name);
                                if let Ok(()) = write_atomic(&dst, res.dxf_ascii.as_bytes()) {
                                    count += 1;
                                }
                            }
                            self.export_log
                                .push(format!("OK: exported {count} separate AAMA DXF file(s)."));
                        }
                    }
                    Err(e) => self.export_log.push(format!("Separate DXF error: {e}")),
                }
            }
            if self.export_scancad_zip {
                let bundle_dir = out_dir.join("project_bundle");
                let dirs = ProjectDirs::from_root(&bundle_dir);
                match dirs.save_project_json(p) {
                    Ok(()) => {
                        let archive = out_dir.join("pattern.scancad");
                        match export_folder_archive(&dirs.root, &archive) {
                            Ok(n) => self
                                .export_log
                                .push(format!("OK: {} ({n} file(s))", archive.display())),
                            Err(e) => self.export_log.push(format!("ZIP error: {e}")),
                        }
                    }
                    Err(e) => self.export_log.push(format!("Project JSON error: {e}")),
                }
            }
            self.status_bar_message =
                format!("Export run complete ({} line(s)).", self.export_log.len());
        }

        fn render_recovery(&mut self, ui: &mut egui::Ui) {
            ui.heading("Backup, Recovery & Diagnostics");
            ui.horizontal(|ui| {
                ui.label("Project folder:");
                ui.text_edit_singleline(&mut self.project_folder_input);
                if ui.button("Atomic Save + Backup").clicked() {
                    if let Some(tab) = self.workspace.active_tab() {
                        match autosave_project_with_backup(
                            Path::new(&self.project_folder_input),
                            &tab.project,
                            self.workspace.preferences.backup_retention_count,
                        ) {
                            Ok(bak) => self
                                .recovery_log
                                .push(format!("OK: saved & backed up to {}", bak.display())),
                            Err(e) => self.recovery_log.push(format!("Save error: {e}")),
                        }
                    } else {
                        self.recovery_log.push("No active project tab.".to_string());
                    }
                }
                if ui.button("Check Crash Markers").clicked() {
                    match check_project_crash_markers(Path::new(&self.project_folder_input)) {
                        Ok(markers) => self
                            .recovery_log
                            .push(format!("Crash temp markers found: {}", markers.len())),
                        Err(e) => self.recovery_log.push(format!("Check error: {e}")),
                    }
                }
                if ui.button("Export .scancad ZIP").clicked() {
                    let root = Path::new(&self.project_folder_input);
                    let dirs = ProjectDirs::from_root(root);
                    let archive = root.with_extension("scancad");
                    match export_folder_archive(&dirs.root, &archive) {
                        Ok(n) => self
                            .recovery_log
                            .push(format!("OK: archived {n} file(s) → {}", archive.display())),
                        Err(e) => self.recovery_log.push(format!("Archive error: {e}")),
                    }
                }
            });
            ui.separator();
            ui.label(format!(
                "Package: {PACKAGE_NAME} | OS: {} ({})",
                std::env::consts::OS,
                std::env::consts::ARCH
            ));
            ui.label(format!(
                "Resident full-res/thumb image RAM across open tabs: {} bytes",
                self.workspace.total_resident_image_ram_bytes()
            ));
            ui.label("Offline status: zero network calls, zero telemetry, zero external runtime.");
            for line in &self.recovery_log {
                ui.label(line);
            }
        }

        fn render_settings(&mut self, ui: &mut egui::Ui) {
            ui.heading("Settings & Keyboard Shortcuts");
            ui.horizontal(|ui| {
                ui.label("Display unit:");
                ui.selectable_value(
                    &mut self.workspace.preferences.display_unit,
                    DisplayUnit::Mm,
                    "mm",
                );
                ui.selectable_value(
                    &mut self.workspace.preferences.display_unit,
                    DisplayUnit::Cm,
                    "cm",
                );
                ui.selectable_value(
                    &mut self.workspace.preferences.display_unit,
                    DisplayUnit::Inch,
                    "in",
                );
            });
            ui.add(
                egui::Slider::new(&mut self.workspace.preferences.ui_font_scale, 0.9..=1.4)
                    .text("UI scale"),
            );
            ui.add(
                egui::Slider::new(
                    &mut self.workspace.preferences.autosave_interval_secs,
                    10..=600,
                )
                .text("Autosave interval (s)"),
            );
            ui.add(
                egui::Slider::new(
                    &mut self.workspace.preferences.backup_retention_count,
                    1..=50,
                )
                .text("Backup retention"),
            );
            ui.horizontal(|ui| {
                ui.label("Preferences dir:");
                ui.text_edit_singleline(&mut self.config_dir_input);
                if ui.button("Save preferences.json").clicked() {
                    match save_preferences_file(
                        Path::new(&self.config_dir_input),
                        &self.workspace.preferences,
                    ) {
                        Ok(p) => self.status_bar_message = format!("Saved '{}'.", p.display()),
                        Err(e) => self.status_bar_message = format!("Save prefs error: {e}"),
                    }
                }
                if ui.button("Load preferences.json").clicked() {
                    match load_preferences_file(Path::new(&self.config_dir_input)) {
                        Ok(prefs) => {
                            self.workspace.preferences = prefs;
                            self.status_bar_message = "Loaded preferences.".to_string();
                        }
                        Err(e) => self.status_bar_message = format!("Load prefs error: {e}"),
                    }
                }
            });
            ui.separator();
            ui.strong("Keyboard Shortcuts:");
            ui.label("  F11 — Toggle full-screen CAD canvas");
            ui.label("  F — Fit active pattern to canvas");
            ui.label("  Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y — Undo / Redo");
        }

        fn render_mobile_capture(&mut self, ui: &mut egui::Ui) {
            ui.heading("scanCAD Capture — Android Companion Receiver");
            ui.label("Local-LAN pairing & offline .scancadcap.zip package import. Receiver is disabled by default.");
            ui.add_space(6.0);

            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.group(|ui| {
                    ui.strong("1. Local Receiver Controls");
                    ui.horizontal(|ui| {
                        ui.label("Bind address:");
                        ui.text_edit_singleline(&mut self.mobile_receiver.bind_addr_input);
                        ui.label("Desktop name:");
                        ui.text_edit_singleline(&mut self.mobile_receiver.desktop_name_input);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Inbox folder:");
                        ui.text_edit_singleline(&mut self.mobile_receiver.inbox_dir_input);
                    });
                    ui.horizontal(|ui| {
                        if !self.mobile_receiver.is_running() {
                            if ui.button("Start Receiver").clicked() {
                                if let Err(e) = self.mobile_receiver.start() {
                                    self.mobile_receiver.status_message = format!("Start failed: {e}");
                                }
                            }
                        } else {
                            if ui.button("Stop Receiver").clicked() {
                                self.mobile_receiver.stop();
                            }
                            if ui.button("Rotate Pairing Code").clicked() {
                                self.mobile_receiver.rotate_code();
                            }
                        }
                        if let Some(addr) = self.mobile_receiver.bound_addr() {
                            ui.label(format!("Active: {addr}"));
                        }
                    });
                    ui.label(&self.mobile_receiver.status_message);

                    if let Some(offer) = self.mobile_receiver.current_offer() {
                        ui.separator();
                        ui.label(format!("Pairing Code (explicit approval required): {}", offer.pairing_code));
                        let mut uri = offer.to_qr_uri();
                        ui.horizontal(|ui| {
                            ui.label("QR URI:");
                            ui.add(egui::TextEdit::singleline(&mut uri).desired_width(520.0));
                        });
                    }
                });

                ui.add_space(6.0);
                ui.group(|ui| {
                    ui.strong("2. Pending Pairing Requests");
                    let pending = self.mobile_receiver.pending_pairs();
                    if pending.is_empty() {
                        ui.label("No pending phone requests.");
                    } else {
                        for p in pending {
                            ui.horizontal(|ui| {
                                ui.label(format!("{} ({}) — id: {}", p.request.device_name, p.request.model, p.request.device_id));
                                if ui.button("Approve").clicked() {
                                    self.mobile_receiver.approve_device(&p.request.device_id);
                                }
                                if ui.button("Deny").clicked() {
                                    self.mobile_receiver.deny_device(&p.request.device_id);
                                }
                            });
                        }
                    }
                });

                ui.add_space(6.0);
                ui.group(|ui| {
                    ui.strong("3. Trusted Devices");
                    let trusted = self.mobile_receiver.trusted_devices();
                    if trusted.is_empty() {
                        ui.label("No paired phones yet.");
                    } else {
                        for d in trusted {
                            ui.horizontal(|ui| {
                                let state = if d.revoked { "REVOKED" } else { "TRUSTED" };
                                ui.label(format!("{} [{state}] — {}", d.device_name, d.device_id));
                                if !d.revoked && ui.button("Revoke").clicked() {
                                    self.mobile_receiver.revoke_device(&d.device_id);
                                }
                            });
                        }
                    }
                });

                ui.add_space(6.0);
                ui.group(|ui| {
                    ui.strong("4. Offline .scancadcap.zip Package Import (USB / MTP)");
                    ui.horizontal(|ui| {
                        ui.label("Package path:");
                        ui.text_edit_singleline(&mut self.mobile_receiver.offline_package_input);
                        if ui.button("Verify & Import").clicked() {
                            if let Err(e) = self.mobile_receiver.import_offline_package() {
                                self.mobile_receiver.status_message = format!("Import rejected: {e}");
                            }
                        }
                    });
                    for p in &self.mobile_receiver.imported_from_package {
                        ui.horizontal(|ui| {
                            ui.label(p.display().to_string());
                            if ui.button("Open in Calibrate").clicked() {
                                self.calib_image_input = p.display().to_string();
                                self.workspace.active_screen = ScreenView::CalibrationWizard;
                            }
                            if ui.button("Open in Digitize").clicked() {
                                self.digitize_pgm_input = p.display().to_string();
                                self.workspace.active_screen = ScreenView::DigitizeSegment;
                            }
                        });
                    }
                });

                ui.add_space(6.0);
                ui.group(|ui| {
                    ui.strong("5. Received Transfers");
                    let txs = self.mobile_receiver.received_transfers();
                    if txs.is_empty() {
                        ui.label("No wireless transfers received in this session.");
                    } else {
                        for tx in txs {
                            ui.horizontal(|ui| {
                                let short_sha: String = tx.sha256.chars().take(12).collect();
                                ui.label(format!(
                                    "{} — {} ({}) [{}] sha256:{short_sha}…",
                                    tx.transfer_id, tx.piece_name, tx.kind, tx.calibration_status
                                ));
                                if ui.button("Calibrate").clicked() {
                                    let target = tx.extracted_paths.first().unwrap_or(&tx.saved_path);
                                    self.calib_image_input = target.display().to_string();
                                    self.workspace.active_screen = ScreenView::CalibrationWizard;
                                }
                                if ui.button("Digitize").clicked() {
                                    let target = tx.extracted_paths.first().unwrap_or(&tx.saved_path);
                                    self.digitize_pgm_input = target.display().to_string();
                                    self.workspace.active_screen = ScreenView::DigitizeSegment;
                                }
                            });
                        }
                    }
                });
            });
        }

        fn render_about(&mut self, ui: &mut egui::Ui) {
            ui.heading(DISPLAY_LOCKUP);
            ui.label(format!("Publisher: {PUBLISHER}"));
            ui.label(format!("License: {LICENSE_SPDX}"));
            ui.label(format!(
                "Native UI: eframe 0.38.1 / egui 0.38.1 (glow OpenGL, {} {})",
                std::env::consts::OS,
                std::env::consts::ARCH
            ));
            ui.label("Official logo slot reserved (assets/branding/logo.svg or logo.png).");
            ui.label(
                "Offline CPU-first textile pattern digitization — no cloud, no telemetry, no accounts.",
            );
            ui.label(
                "Preview notice: OpenCV 4.x, UVC hardware capture, physical metrology, and Optitex PDS 25 import remain separately gated.",
            );
        }
    }

    fn i_shift(ctx: &egui::Context) -> bool {
        ctx.input(|i| i.modifiers.shift)
    }

    fn draw_poly(
        painter: &egui::Painter,
        pts: &[WorldPointMm],
        closed: bool,
        to_screen: &impl Fn(f64, f64) -> Pos2,
        stroke: Stroke,
    ) {
        if pts.len() < 2 {
            return;
        }
        let n = if closed { pts.len() } else { pts.len() - 1 };
        for i in 0..n {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            painter.line_segment([to_screen(a.x, a.y), to_screen(b.x, b.y)], stroke);
        }
    }

    fn upsert_sa_edge(list: &mut Vec<SeamAllowanceEdge>, entry: SeamAllowanceEdge) {
        if let Some(existing) = list.iter_mut().find(|e| e.edge_index == entry.edge_index) {
            *existing = entry;
        } else {
            list.push(entry);
        }
    }

    /// Minimal pure-Rust Netpbm PGM (`P5` binary / `P2` ASCII) grayscale parser.
    /// Rejects non-PGM headers, `maxval` outside `1..=255`, and images > 40 MP.
    pub fn parse_pgm(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
        let (w, h, px) = scancad_capture::parse_pgm_grayscale(bytes)?;
        Ok((w as usize, h as usize, px))
    }

    impl eframe::App for ScanCadApp {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            let ctx = ui.ctx().clone();
            self.apply_theme(&ctx);
            self.handle_shortcuts(&ctx);

            if !self.workspace.preferences.layout.full_screen_canvas {
                self.render_top_bar(ui);
            }
            if !self.workspace.preferences.layout.full_screen_canvas
                && self.workspace.active_screen == ScreenView::CadWorkspace
                && self.workspace.preferences.operating_mode == OperatingMode::Advanced
            {
                if self.workspace.preferences.layout.left_panel_open {
                    self.render_left_panel(ui);
                }
                if self.workspace.preferences.layout.right_panel_open {
                    self.render_right_panel(ui);
                }
            }

            if self.workspace.preferences.layout.bottom_status_open {
                egui::Panel::bottom("scancad_status_bar").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(&self.status_bar_message);
                        if let Some(cur) = self.cursor_world_mm {
                            ui.separator();
                            let u = self.workspace.preferences.display_unit;
                            ui.label(format!(
                                "X: {}  Y: {}",
                                format_length_display(cur.x, u),
                                format_length_display(cur.y, u)
                            ));
                        }
                    });
                });
            }

            egui::CentralPanel::default().show(ui, |ui| {
                self.render_central(ui);
            });
        }
    }

    pub fn run_native_gui() -> eframe::Result<()> {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1366.0, 820.0])
                .with_min_inner_size([960.0, 600.0]),
            ..Default::default()
        };
        eframe::run_native(
            DISPLAY_LOCKUP,
            options,
            Box::new(|_cc| Ok(Box::new(ScanCadApp::default()))),
        )
    }

    // Silence unused EvidenceSource warning cleanly if not referenced directly in future toggles
    #[allow(dead_code)]
    fn _source_check(s: EvidenceSource) -> EvidenceSource {
        s
    }

    fn parse_roi_inputs(
        enabled: bool,
        x: &str,
        y: &str,
        w: &str,
        h: &str,
    ) -> Result<Option<RoiRectPx>, String> {
        if !enabled {
            return Ok(None);
        }
        let px = x
            .trim()
            .parse::<usize>()
            .map_err(|_| "ROI x must be a non-negative integer".to_string())?;
        let py = y
            .trim()
            .parse::<usize>()
            .map_err(|_| "ROI y must be a non-negative integer".to_string())?;
        let pw = w
            .trim()
            .parse::<usize>()
            .map_err(|_| "ROI width must be a positive integer".to_string())?;
        let ph = h
            .trim()
            .parse::<usize>()
            .map_err(|_| "ROI height must be a positive integer".to_string())?;
        if pw == 0 || ph == 0 {
            return Err("ROI width and height must be > 0".to_string());
        }
        Ok(Some(RoiRectPx {
            x: px,
            y: py,
            width: pw,
            height: ph,
        }))
    }

    fn parse_board_mm_inputs(w: &str, h: &str) -> Result<(f64, f64), String> {
        let bw = w
            .trim()
            .parse::<f64>()
            .map_err(|_| "Board width must be a positive number in mm".to_string())?;
        let bh = h
            .trim()
            .parse::<f64>()
            .map_err(|_| "Board height must be a positive number in mm".to_string())?;
        if !bw.is_finite() || !bh.is_finite() || bw <= 0.0 || bh <= 0.0 {
            return Err("Board width and height must be finite and > 0 mm".to_string());
        }
        Ok((bw, bh))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::time::{SystemTime, UNIX_EPOCH};

        #[test]
        fn gui_transforms_use_undo_redo_and_invalidate_review() {
            let mut app = ScanCadApp::default();
            let proj = build_synthetic_demo_project();
            let pid = proj.pieces[0].id.clone();
            app.workspace.open_tab("t1", proj);

            app.transform_active_piece(&pid, "duplicate");
            assert_eq!(
                app.workspace
                    .active_tab()
                    .expect("tab")
                    .project
                    .pieces
                    .len(),
                2
            );

            app.perform_undo_redo(false);
            assert_eq!(
                app.workspace
                    .active_tab()
                    .expect("tab")
                    .project
                    .pieces
                    .len(),
                1
            );

            app.perform_undo_redo(true);
            assert_eq!(
                app.workspace
                    .active_tab()
                    .expect("tab")
                    .project
                    .pieces
                    .len(),
                2
            );

            app.transform_active_piece(&pid, "rotate");
            assert_eq!(
                app.workspace.active_tab().expect("tab").project.pieces[0].review_state,
                FeatureStatus::Proposed
            );
        }

        #[test]
        fn gui_execute_export_writes_dxf_svg_qc_atomically() {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("time")
                .as_nanos();
            let dir = std::env::temp_dir().join(format!("scancad_gui_exp_{nanos}"));
            let mut app = ScanCadApp::default();
            app.workspace
                .open_tab("exp", build_synthetic_demo_project());
            app.export_output_dir = dir.to_string_lossy().to_string();
            app.export_dialog.export_pdf = true;
            app.export_dialog.export_png = true;
            app.export_separate_dxf = true;
            app.export_scancad_zip = true;
            app.execute_export();

            assert!(dir.join("pattern_aama.dxf").exists());
            assert!(dir.join("pattern_astm.dxf").exists());
            assert!(dir.join("pattern.svg").exists());
            assert!(dir.join("pattern.pdf").exists());
            assert!(dir.join("pattern_preview.png").exists());
            assert!(dir.join("pattern_metrics.csv").exists());
            assert!(dir.join("qc_report.json").exists());
            assert!(dir.join("qc_report.md").exists());
            assert!(dir.join("pieces").exists());
            assert!(dir.join("pattern.scancad").exists());
            let _ = std::fs::remove_dir_all(&dir);
        }

        #[test]
        fn parse_pgm_p5_and_p2_and_rejects_bad_header() {
            let p5 = b"P5\n# synthetic\n2 2\n255\n\x00\x40\x80\xff";
            let (w, h, px) = parse_pgm(p5).expect("p5 ok");
            assert_eq!((w, h, px), (2, 2, vec![0, 64, 128, 255]));

            let p2 = b"P2\n# ascii\n2 2\n10\n0 5 10 2\n";
            let (w2, h2, px2) = parse_pgm(p2).expect("p2 ok");
            assert_eq!((w2, h2, px2), (2, 2, vec![0, 127, 255, 51]));

            assert!(parse_pgm(b"P6\n2 2\n255\n").is_err());
            assert!(parse_pgm(b"P5\n2 2\n255\n\x00\x01").is_err());
        }

        #[derive(Default)]
        struct HeadlessTextureStore {
            live: std::collections::BTreeMap<egui::TextureId, [usize; 2]>,
            uploads: usize,
            frees: usize,
        }

        impl HeadlessTextureStore {
            fn apply(&mut self, delta: &mut egui::TexturesDelta) {
                for (id, deltas) in &delta.set {
                    for img in deltas {
                        let [w, h] = img.image.resolution();
                        assert!(w > 0 && h > 0, "empty texture delta for {id:?}");
                        if let Some([px, py]) = img.pos {
                            let existing = self.live.get(id).copied().unwrap_or_else(|| {
                                panic!("partial texture update for unallocated {id:?}")
                            });
                            assert!(
                                px + w <= existing[0] && py + h <= existing[1],
                                "partial update out of bounds for {id:?}"
                            );
                        } else {
                            self.live.insert(*id, [w, h]);
                        }
                        self.uploads += 1;
                    }
                }
                for id in &delta.free {
                    self.live.remove(id);
                    self.frees += 1;
                }
                delta.clear();
            }
        }

        #[test]
        fn gui_renders_all_12_screens_headlessly_in_egui() {
            let mut app = ScanCadApp::default();
            app.workspace
                .open_tab("demo", build_synthetic_demo_project());
            let ctx = egui::Context::default();
            let mut textures = HeadlessTextureStore::default();
            let screens = [
                ScreenView::HomeLibrary,
                ScreenView::CameraImport,
                ScreenView::CalibrationWizard,
                ScreenView::DigitizeSegment,
                ScreenView::CadWorkspace,
                ScreenView::GradingWorkspace,
                ScreenView::MeasurementsCompare,
                ScreenView::ExportQcGate,
                ScreenView::RecoveryDiagnostics,
                ScreenView::SettingsShortcuts,
                ScreenView::MobileCapture,
                ScreenView::About,
            ];
            for screen in screens {
                app.workspace.active_screen = screen;
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1366.0, 820.0),
                    )),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |ui| {
                    app.apply_theme(ui.ctx());
                    app.render_top_bar(ui);
                    if screen == ScreenView::CadWorkspace {
                        app.render_right_panel(ui);
                    }
                    egui::CentralPanel::default().show(ui, |ui| {
                        app.render_central(ui);
                    });
                });
                textures.apply(&mut out.textures_delta);
                assert!(
                    out.textures_delta.is_empty(),
                    "TexturesDelta must be empty after apply on {screen:?}"
                );
                assert!(
                    !out.shapes.is_empty(),
                    "expected non-empty draw shapes on {screen:?}"
                );
            }
            assert!(
                textures.uploads > 0 && textures.live.contains_key(&egui::TextureId::default()),
                "expected font atlas upload into headless texture store"
            );
        }

        #[test]
        fn parse_roi_and_fiducial_board_inputs_validates_bounds() {
            assert_eq!(parse_roi_inputs(false, "bad", "0", "0", "0"), Ok(None));
            assert_eq!(
                parse_roi_inputs(true, "10", "20", "300", "200"),
                Ok(Some(RoiRectPx {
                    x: 10,
                    y: 20,
                    width: 300,
                    height: 200
                }))
            );
            assert!(parse_roi_inputs(true, "10", "20", "0", "200").is_err());
            assert!(parse_roi_inputs(true, "-1", "20", "100", "100").is_err());
            assert_eq!(parse_board_mm_inputs("360", "240"), Ok((360.0, 240.0)));
            assert!(parse_board_mm_inputs("0", "240").is_err());
            assert!(parse_board_mm_inputs("NaN", "240").is_err());
        }
    }
}
