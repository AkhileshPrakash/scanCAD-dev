//! Multi-format V1 export & QC gate dialog state (`DXF-AAMA`, `DXF-ASTM`, `Generic DXF`,
//! `SVG`, `PDF` full/tiled + 100 mm bar, `JSON`, `CSV`, `PNG`).

use scancad_pattern_core::{DisplayUnit, ExportLabel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportPdfChoice {
    FullSize,
    TiledA4,
    TiledA3,
    TiledCustom,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportDialogState {
    pub export_dxf_aama: bool,
    pub export_dxf_astm: bool,
    pub export_dxf_generic: bool,
    pub export_svg: bool,
    pub export_pdf: bool,
    pub export_json: bool,
    pub export_csv: bool,
    pub export_png: bool,
    pub pdf_mode: ExportPdfChoice,
    pub custom_pdf_width_mm: f64,
    pub custom_pdf_height_mm: f64,
    pub include_100mm_scale_bar: bool,
    pub combined_multi_piece: bool,
    pub selected_only: bool,
    pub export_unit: DisplayUnit,
    pub confirm_overwrite: bool,
    pub last_computed_label: ExportLabel,
    pub pending_warnings: Vec<String>,
}

impl Default for ExportDialogState {
    fn default() -> Self {
        Self {
            export_dxf_aama: true,
            export_dxf_astm: true,
            export_dxf_generic: false,
            export_svg: true,
            export_pdf: false,
            export_json: true,
            export_csv: true,
            export_png: false,
            pdf_mode: ExportPdfChoice::TiledA4,
            custom_pdf_width_mm: 914.0, // 36 in plotter roll
            custom_pdf_height_mm: 1200.0,
            include_100mm_scale_bar: true,
            combined_multi_piece: true,
            selected_only: false,
            export_unit: DisplayUnit::Mm,
            confirm_overwrite: true,
            last_computed_label: ExportLabel::DraftUncalibrated,
            pending_warnings: Vec::new(),
        }
    }
}
