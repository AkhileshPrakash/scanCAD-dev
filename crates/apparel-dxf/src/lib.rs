#![forbid(unsafe_code)]
//! Apparel DXF R12 ASCII export (`AAMA`, `ASTM`, and `GENERIC` profiles), SVG, PDF, CSV, PNG,
//! adaptive cubic Bézier tessellation, and explicit QC/loss reporting.

pub mod aama;
pub mod astm;
pub mod audit;
pub mod csv_export;
pub mod pdf;
pub mod png_preview;
pub mod qc_report;
pub mod svg;
pub mod tessellate;
pub mod validation;
pub mod writer;

pub use audit::{audit_dxf_ascii, DxfAuditReport, DxfBlockSummary, DxfInsertSummary};
pub use csv_export::export_project_csv;
pub use pdf::{export_project_pdf, PdfPageMode};
pub use png_preview::export_project_png;
pub use qc_report::{
    build_loss_report, export_separate_pieces_dxf, format_qc_report_json, format_qc_report_md,
    ExportLossReport,
};
pub use svg::export_project_svg;
pub use tessellate::{tessellate_contour_path, DEFAULT_CHORD_TOLERANCE_MM};
pub use validation::validate_for_dialect;
pub use writer::{
    export_draft_dxf, export_selected_pieces_dxf, sanitize_dxf_name, DxfDialect, DxfExportResult,
};
