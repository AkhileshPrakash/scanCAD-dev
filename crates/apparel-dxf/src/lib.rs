#![forbid(unsafe_code)]
//! Apparel DXF R12 ASCII export (`AAMA`, `ASTM`, and `GENERIC` profiles).
//!
//! All exports are strictly tagged `DRAFT` until independently verified with Python `ezdxf`
//! and imported into licensed **Optitex PDS 25** per `docs/05_APPAREL_DXF.md`.

pub mod aama;
pub mod astm;
pub mod validation;
pub mod writer;

pub use validation::validate_for_dialect;
pub use writer::{DxfDialect, DxfExportResult, export_draft_dxf, sanitize_dxf_name};
