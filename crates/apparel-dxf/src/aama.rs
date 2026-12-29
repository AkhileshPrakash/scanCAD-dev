//! AAMA 292 R12 ASCII layer mapping (starting conventions from `docs/05_APPAREL_DXF.md`).
//! Interior cutout holes use layer `11` (separate from internal lines on layer `8`).
//! Annotation/text uses layer `19`.
//! UNVERIFIED against licensed Optitex PDS 25 — update only with recorded sample evidence.

pub const PROFILE_ID: &str = "AAMA-R12-DRAFT-2";
pub const LAYER_CUT: &str = "1";
pub const LAYER_NOTCH: &str = "4";
pub const LAYER_GRAIN: &str = "7";
pub const LAYER_INTERNAL: &str = "8";
pub const LAYER_CUTOUT: &str = "11";
pub const LAYER_DRILL: &str = "13";
pub const LAYER_SEW: &str = "14";
pub const LAYER_TEXT: &str = "19";
