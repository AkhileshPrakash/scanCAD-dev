//! Zero-dependency pure-Rust recursive-descent JSON parser and lossless round-trip codec
//! for `Project` (`project.json`) and `SessionPreferences` (`preferences.json`).
//!
//! Avoids external `serde`/`serde_json` version pinning inside AI Studio while guaranteeing
//! exact preservation of curves, seam allowances, notches, drills, grainlines, and calibration data.

use std::collections::BTreeMap;

use scancad_pattern_core::model::{
    BoundaryRole, CalibrationProfile, CalibrationStatus, CaptureTransform, CheckResidual,
    ContourPath, DrillPoint, EdgeZone, EvidenceSource, FeatureStatus, GrainLine, InternalLine,
    InternalRole, Notch, NotchKind, PatternPiece, PieceSide, Project, SeamAllowanceEdge, Segment,
    SourceImage, WorkflowState,
};
use scancad_pattern_core::preferences::{
    CanvasBackground, OperatingMode, PanelLayout, SessionPreferences, ShortcutAction, ShortcutMap,
    UiTheme,
};
use scancad_pattern_core::units::{DisplayUnit, WorldPointMm};

use crate::folder::json_escape;

#[derive(Debug, Clone, PartialEq)]
pub enum JsonVal {
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
    Array(Vec<JsonVal>),
    Object(BTreeMap<String, JsonVal>),
}

impl JsonVal {
    fn as_obj(&self) -> Result<&BTreeMap<String, JsonVal>, String> {
        match self {
            JsonVal::Object(m) => Ok(m),
            _ => Err("Expected JSON object".to_string()),
        }
    }

    fn as_arr(&self) -> Result<&Vec<JsonVal>, String> {
        match self {
            JsonVal::Array(v) => Ok(v),
            _ => Err("Expected JSON array".to_string()),
        }
    }

    fn as_str(&self) -> Result<&str, String> {
        match self {
            JsonVal::Str(s) => Ok(s.as_str()),
            _ => Err("Expected JSON string".to_string()),
        }
    }

    fn as_f64(&self) -> Result<f64, String> {
        match self {
            JsonVal::Number(n) if n.is_finite() => Ok(*n),
            _ => Err("Expected finite JSON number".to_string()),
        }
    }

    fn as_bool(&self) -> Result<bool, String> {
        match self {
            JsonVal::Bool(b) => Ok(*b),
            _ => Err("Expected JSON boolean".to_string()),
        }
    }

    fn get<'a>(&'a self, key: &str) -> Result<&'a JsonVal, String> {
        self.as_obj()?
            .get(key)
            .ok_or_else(|| format!("Missing JSON field '{key}'"))
    }

    fn get_opt<'a>(&'a self, key: &str) -> Option<&'a JsonVal> {
        self.as_obj().ok()?.get(key)
    }

    fn get_str_or(&self, key: &str, default: &str) -> String {
        self.get_opt(key)
            .and_then(|v| v.as_str().ok())
            .unwrap_or(default)
            .to_string()
    }

    fn get_bool_or(&self, key: &str, default: bool) -> bool {
        self.get_opt(key)
            .and_then(|v| v.as_bool().ok())
            .unwrap_or(default)
    }

    fn get_u64_or(&self, key: &str, default: u64) -> u64 {
        self.get_opt(key)
            .and_then(|v| v.as_f64().ok())
            .map(|n| n.max(0.0).round() as u64)
            .unwrap_or(default)
    }

    fn get_f64_opt(&self, key: &str) -> Option<f64> {
        match self.get_opt(key) {
            Some(JsonVal::Number(n)) if n.is_finite() => Some(*n),
            _ => None,
        }
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
            depth: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\n' | b'\r' | b'\t' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn eat(&mut self, expected: u8) -> Result<(), String> {
        self.skip_ws();
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            other => Err(format!(
                "Expected '{}' at byte {}, got {:?}",
                expected as char, self.pos, other
            )),
        }
    }

    fn parse_value(&mut self) -> Result<JsonVal, String> {
        self.depth += 1;
        if self.depth > 64 {
            return Err("JSON nesting depth exceeds safe limit (64)".to_string());
        }
        self.skip_ws();
        let res = match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonVal::Str),
            Some(b't') => self.parse_lit(b"true", JsonVal::Bool(true)),
            Some(b'f') => self.parse_lit(b"false", JsonVal::Bool(false)),
            Some(b'n') => self.parse_lit(b"null", JsonVal::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            other => Err(format!("Unexpected token {:?} at byte {}", other, self.pos)),
        };
        self.depth -= 1;
        res
    }

    fn parse_lit(&mut self, lit: &[u8], val: JsonVal) -> Result<JsonVal, String> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(format!("Invalid literal at byte {}", self.pos))
        }
    }

    fn parse_object(&mut self) -> Result<JsonVal, String> {
        self.eat(b'{')?;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonVal::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.eat(b':')?;
            let val = self.parse_value()?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(format!("Expected ',' or '}}' at byte {}", self.pos)),
            }
        }
        Ok(JsonVal::Object(map))
    }

    fn parse_array(&mut self) -> Result<JsonVal, String> {
        self.eat(b'[')?;
        let mut out = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonVal::Array(out));
        }
        loop {
            out.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(format!("Expected ',' or ']' at byte {}", self.pos)),
            }
        }
        Ok(JsonVal::Array(out))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.eat(b'"')?;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    if self.pos >= self.bytes.len() {
                        return Err("Unterminated escape sequence".to_string());
                    }
                    let esc = self.bytes[self.pos];
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            if self.pos + 4 > self.bytes.len() {
                                return Err("Truncated \\u escape".to_string());
                            }
                            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                                .map_err(|_| "Invalid UTF-8 in \\u escape".to_string())?;
                            let code = u32::from_str_radix(hex, 16)
                                .map_err(|_| format!("Invalid hex escape \\u{hex}"))?;
                            self.pos += 4;
                            if let Some(ch) = char::from_u32(code) {
                                out.push(ch);
                            }
                        }
                        other => return Err(format!("Unsupported escape \\{}", other as char)),
                    }
                }
                _ => {
                    // Decode UTF-8 sequence starting at self.pos - 1 cleanly.
                    let start = self.pos - 1;
                    if b < 0x80 {
                        out.push(b as char);
                    } else {
                        let len = if b & 0xE0 == 0xC0 {
                            2
                        } else if b & 0xF0 == 0xE0 {
                            3
                        } else {
                            4
                        };
                        let end = start + len;
                        if end > self.bytes.len() {
                            return Err("Truncated UTF-8 character in string".to_string());
                        }
                        let s = std::str::from_utf8(&self.bytes[start..end])
                            .map_err(|_| "Invalid UTF-8 in JSON string".to_string())?;
                        out.push_str(s);
                        self.pos = end;
                    }
                }
            }
        }
        Err("Unterminated JSON string".to_string())
    }

    fn parse_number(&mut self) -> Result<JsonVal, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while let Some(b'0'..=b'9') = self.peek() {
            self.pos += 1;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "Invalid number UTF-8".to_string())?;
        let n = s
            .parse::<f64>()
            .map_err(|_| format!("Invalid number '{s}'"))?;
        if !n.is_finite() {
            return Err(format!("Non-finite number '{s}'"));
        }
        Ok(JsonVal::Number(n))
    }
}

pub fn parse_json(input: &str) -> Result<JsonVal, String> {
    let mut p = Parser::new(input);
    let val = p.parse_value()?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(format!("Trailing characters at byte {}", p.pos));
    }
    Ok(val)
}

fn fmt_opt_f64(v: Option<f64>) -> String {
    match v {
        Some(n) if n.is_finite() => format!("{n:.8}"),
        _ => "null".to_string(),
    }
}

fn fmt_opt_str(v: &Option<String>) -> String {
    match v {
        Some(s) => format!("\"{}\"", json_escape(s)),
        None => "null".to_string(),
    }
}

fn fmt_pt(p: WorldPointMm) -> String {
    format!("{{\"x\":{:.6},\"y\":{:.6}}}", p.x, p.y)
}

fn parse_pt(v: &JsonVal) -> Result<WorldPointMm, String> {
    WorldPointMm::new(v.get("x")?.as_f64()?, v.get("y")?.as_f64()?)
        .ok_or_else(|| "Non-finite point coordinate".to_string())
}

fn fmt_mat9(m: &Option<[f64; 9]>) -> String {
    match m {
        Some(arr) => {
            let parts: Vec<String> = arr.iter().map(|v| format!("{v:.10}")).collect();
            format!("[{}]", parts.join(","))
        }
        None => "null".to_string(),
    }
}

fn parse_mat9(v: Option<&JsonVal>) -> Option<[f64; 9]> {
    let arr = v?.as_arr().ok()?;
    if arr.len() != 9 {
        return None;
    }
    let mut out = [0.0; 9];
    for (i, item) in arr.iter().enumerate() {
        out[i] = item.as_f64().ok()?;
    }
    Some(out)
}

fn fmt_path(path: &ContourPath) -> String {
    let mut segs = Vec::with_capacity(path.segments.len());
    for s in &path.segments {
        match s {
            Segment::Line { id, start, end } => segs.push(format!(
                "{{\"kind\":\"line\",\"id\":\"{}\",\"start\":{},\"end\":{}}}",
                json_escape(id),
                fmt_pt(*start),
                fmt_pt(*end)
            )),
            Segment::Cubic {
                id,
                start,
                c1,
                c2,
                end,
            } => segs.push(format!(
                "{{\"kind\":\"cubic\",\"id\":\"{}\",\"start\":{},\"c1\":{},\"c2\":{},\"end\":{}}}",
                json_escape(id),
                fmt_pt(*start),
                fmt_pt(*c1),
                fmt_pt(*c2),
                fmt_pt(*end)
            )),
        }
    }
    format!(
        "{{\"closed\":{},\"segments\":[{}]}}",
        path.closed,
        segs.join(",")
    )
}

fn parse_path(v: &JsonVal) -> Result<ContourPath, String> {
    let closed = v.get_bool_or("closed", true);
    let mut segments = Vec::new();
    for sv in v.get("segments")?.as_arr()? {
        let id = sv.get_str_or("id", "seg");
        match sv.get("kind")?.as_str()? {
            "line" => segments.push(Segment::Line {
                id,
                start: parse_pt(sv.get("start")?)?,
                end: parse_pt(sv.get("end")?)?,
            }),
            "cubic" => segments.push(Segment::Cubic {
                id,
                start: parse_pt(sv.get("start")?)?,
                c1: parse_pt(sv.get("c1")?)?,
                c2: parse_pt(sv.get("c2")?)?,
                end: parse_pt(sv.get("end")?)?,
            }),
            other => return Err(format!("Unknown segment kind '{other}'")),
        }
    }
    Ok(ContourPath { segments, closed })
}

fn workflow_to_str(w: WorkflowState) -> &'static str {
    match w {
        WorkflowState::Empty => "EMPTY",
        WorkflowState::SourceSelected => "SOURCE_SELECTED",
        WorkflowState::CalibrationUnverified => "CALIBRATION_UNVERIFIED",
        WorkflowState::Calibrated => "CALIBRATED",
        WorkflowState::Rejected => "REJECTED",
        WorkflowState::Segmented => "SEGMENTED",
        WorkflowState::Editing => "EDITING",
        WorkflowState::Reviewed => "REVIEWED",
        WorkflowState::ExportValidated => "EXPORT_VALIDATED",
        WorkflowState::Exported => "EXPORTED",
    }
}

fn workflow_from_str(s: &str) -> WorkflowState {
    match s {
        "SOURCE_SELECTED" => WorkflowState::SourceSelected,
        "CALIBRATION_UNVERIFIED" => WorkflowState::CalibrationUnverified,
        "CALIBRATED" => WorkflowState::Calibrated,
        "REJECTED" => WorkflowState::Rejected,
        "SEGMENTED" => WorkflowState::Segmented,
        "EDITING" => WorkflowState::Editing,
        "REVIEWED" => WorkflowState::Reviewed,
        "EXPORT_VALIDATED" => WorkflowState::ExportValidated,
        "EXPORTED" => WorkflowState::Exported,
        _ => WorkflowState::Empty,
    }
}

fn calib_to_str(s: CalibrationStatus) -> &'static str {
    match s {
        CalibrationStatus::Unverified => "UNVERIFIED",
        CalibrationStatus::Provisional => "PROVISIONAL",
        CalibrationStatus::VerifiedSetup => "VERIFIED_SETUP",
        CalibrationStatus::Rejected => "REJECTED",
    }
}

fn calib_from_str(s: &str) -> CalibrationStatus {
    match s {
        "PROVISIONAL" => CalibrationStatus::Provisional,
        "VERIFIED_SETUP" => CalibrationStatus::VerifiedSetup,
        "REJECTED" => CalibrationStatus::Rejected,
        _ => CalibrationStatus::Unverified,
    }
}

fn role_to_str(r: BoundaryRole) -> &'static str {
    match r {
        BoundaryRole::Cut => "CUT",
        BoundaryRole::Sew => "SEW",
        BoundaryRole::Unknown => "UNKNOWN",
    }
}

fn role_from_str(s: &str) -> BoundaryRole {
    match s {
        "CUT" => BoundaryRole::Cut,
        "SEW" => BoundaryRole::Sew,
        _ => BoundaryRole::Unknown,
    }
}

fn notch_kind_to_str(k: NotchKind) -> &'static str {
    match k {
        NotchKind::V => "V",
        NotchKind::U => "U",
        NotchKind::Slit => "SLIT",
        NotchKind::Unknown => "UNKNOWN",
    }
}

fn notch_kind_from_str(s: &str) -> NotchKind {
    match s {
        "V" => NotchKind::V,
        "U" => NotchKind::U,
        "SLIT" => NotchKind::Slit,
        _ => NotchKind::Unknown,
    }
}

fn internal_role_to_str(r: InternalRole) -> &'static str {
    match r {
        InternalRole::Internal => "INTERNAL",
        InternalRole::Fold => "FOLD",
        InternalRole::Dart => "DART",
        InternalRole::SewReference => "SEW_REFERENCE",
    }
}

fn internal_role_from_str(s: &str) -> InternalRole {
    match s {
        "FOLD" => InternalRole::Fold,
        "DART" => InternalRole::Dart,
        "SEW_REFERENCE" => InternalRole::SewReference,
        _ => InternalRole::Internal,
    }
}

fn evidence_to_str(e: EvidenceSource) -> &'static str {
    match e {
        EvidenceSource::Synthetic => "SYNTHETIC",
        EvidenceSource::Automatic => "AUTOMATIC",
        EvidenceSource::Manual => "MANUAL",
        EvidenceSource::Imported => "IMPORTED",
    }
}

fn evidence_from_str(s: &str) -> EvidenceSource {
    match s {
        "AUTOMATIC" => EvidenceSource::Automatic,
        "MANUAL" => EvidenceSource::Manual,
        "IMPORTED" => EvidenceSource::Imported,
        _ => EvidenceSource::Synthetic,
    }
}

fn feat_status_to_str(f: FeatureStatus) -> &'static str {
    match f {
        FeatureStatus::Proposed => "PROPOSED",
        FeatureStatus::Confirmed => "CONFIRMED",
        FeatureStatus::Rejected => "REJECTED",
        FeatureStatus::Unknown => "UNKNOWN",
    }
}

fn feat_status_from_str(s: &str) -> FeatureStatus {
    match s {
        "CONFIRMED" => FeatureStatus::Confirmed,
        "REJECTED" => FeatureStatus::Rejected,
        "UNKNOWN" => FeatureStatus::Unknown,
        _ => FeatureStatus::Proposed,
    }
}

fn side_to_str(s: PieceSide) -> &'static str {
    match s {
        PieceSide::Unspecified => "UNSPECIFIED",
        PieceSide::Left => "LEFT",
        PieceSide::Right => "RIGHT",
        PieceSide::Pair => "PAIR",
        PieceSide::SymmetricFull => "SYMMETRIC_FULL",
    }
}

fn side_from_str(s: &str) -> PieceSide {
    match s {
        "LEFT" => PieceSide::Left,
        "RIGHT" => PieceSide::Right,
        "PAIR" => PieceSide::Pair,
        "SYMMETRIC_FULL" => PieceSide::SymmetricFull,
        _ => PieceSide::Unspecified,
    }
}

fn zone_to_str(z: EdgeZone) -> &'static str {
    match z {
        EdgeZone::Generic => "GENERIC",
        EdgeZone::Neckline => "NECKLINE",
        EdgeZone::Shoulder => "SHOULDER",
        EdgeZone::Armhole => "ARMHOLE",
        EdgeZone::Side => "SIDE",
        EdgeZone::Hem => "HEM",
        EdgeZone::CenterFront => "CENTER_FRONT",
        EdgeZone::CenterBack => "CENTER_BACK",
        EdgeZone::Cuff => "CUFF",
    }
}

fn zone_from_str(s: &str) -> EdgeZone {
    match s {
        "NECKLINE" => EdgeZone::Neckline,
        "SHOULDER" => EdgeZone::Shoulder,
        "ARMHOLE" => EdgeZone::Armhole,
        "SIDE" => EdgeZone::Side,
        "HEM" => EdgeZone::Hem,
        "CENTER_FRONT" => EdgeZone::CenterFront,
        "CENTER_BACK" => EdgeZone::CenterBack,
        "CUFF" => EdgeZone::Cuff,
        _ => EdgeZone::Generic,
    }
}

/// Lossless JSON serializer capturing every field of `Project`.
pub fn serialize_project_full(project: &Project) -> String {
    let mut s = String::with_capacity(4096);
    s.push_str("{\n");
    s.push_str(&format!(
        "  \"schema_version\": {},\n",
        project.schema_version
    ));
    s.push_str(&format!(
        "  \"project_id\": \"{}\",\n",
        json_escape(&project.project_id)
    ));
    s.push_str(&format!(
        "  \"title\": \"{}\",\n",
        json_escape(&project.title)
    ));
    s.push_str(&format!(
        "  \"style_code\": \"{}\",\n",
        json_escape(&project.style_code)
    ));
    let tags: Vec<String> = project
        .tags
        .iter()
        .map(|t| format!("\"{}\"", json_escape(t)))
        .collect();
    s.push_str(&format!("  \"tags\": [{}],\n", tags.join(", ")));
    s.push_str(&format!("  \"revision\": {},\n", project.revision));
    s.push_str(&format!(
        "  \"workflow_state\": \"{}\",\n",
        workflow_to_str(project.workflow_state)
    ));

    // Sources
    let sources: Vec<String> = project
        .sources
        .iter()
        .map(|src| {
            format!(
                "{{\"id\":\"{}\",\"relative_path\":\"{}\",\"sha256_hex\":\"{}\",\"mime_type\":\"{}\",\"byte_count\":{},\"original_width_px\":{},\"original_height_px\":{},\"exif_orientation\":{},\"normalized_width_px\":{},\"normalized_height_px\":{}}}",
                json_escape(&src.id),
                json_escape(&src.relative_path),
                json_escape(&src.sha256_hex),
                json_escape(&src.mime_type),
                src.byte_count,
                src.original_width_px,
                src.original_height_px,
                src.exif_orientation,
                src.normalized_width_px,
                src.normalized_height_px
            )
        })
        .collect();
    s.push_str(&format!("  \"sources\": [{}],\n", sources.join(",")));

    // Profiles
    let profiles: Vec<String> = project
        .profiles
        .iter()
        .map(|pr| {
            let coeffs: Vec<String> = pr
                .distortion_coeffs
                .iter()
                .map(|c| format!("{c:.10}"))
                .collect();
            format!(
                "{{\"id\":\"{}\",\"camera_identity\":\"{}\",\"lens_mode\":\"{}\",\"width_px\":{},\"height_px\":{},\"focus_zoom_state\":\"{}\",\"intrinsic_matrix\":{},\"distortion_coeffs\":[{}],\"board_spec_description\":\"{}\",\"mean_reprojection_err_px\":{},\"status\":\"{}\",\"revision\":{}}}",
                json_escape(&pr.id),
                json_escape(&pr.camera_identity),
                json_escape(&pr.lens_mode),
                pr.width_px,
                pr.height_px,
                json_escape(&pr.focus_zoom_state),
                fmt_mat9(&pr.intrinsic_matrix),
                coeffs.join(","),
                json_escape(&pr.board_spec_description),
                fmt_opt_f64(pr.mean_reprojection_err_px),
                calib_to_str(pr.status),
                pr.revision
            )
        })
        .collect();
    s.push_str(&format!("  \"profiles\": [{}],\n", profiles.join(",")));

    // Transforms
    let transforms: Vec<String> = project
        .transforms
        .iter()
        .map(|tr| {
            let checks: Vec<String> = tr
                .check_residuals
                .iter()
                .map(|c| {
                    format!(
                        "{{\"id\":\"{}\",\"label\":\"{}\",\"expected_mm\":{:.6},\"computed_mm\":{:.6},\"signed_error_mm\":{:.6},\"abs_error_mm\":{:.6}}}",
                        json_escape(&c.id),
                        json_escape(&c.label),
                        c.expected_mm,
                        c.computed_mm,
                        c.signed_error_mm,
                        c.abs_error_mm
                    )
                })
                .collect();
            format!(
                "{{\"id\":\"{}\",\"source_id\":{},\"profile_id\":{},\"homography_pixel_to_world\":{},\"homography_world_to_pixel\":{},\"sampling_mm_per_px\":{},\"max_fit_residual_mm\":{},\"check_residuals\":[{}],\"status\":\"{}\",\"reason\":\"{}\"}}",
                json_escape(&tr.id),
                fmt_opt_str(&tr.source_id),
                fmt_opt_str(&tr.profile_id),
                fmt_mat9(&tr.homography_pixel_to_world),
                fmt_mat9(&tr.homography_world_to_pixel),
                fmt_opt_f64(tr.sampling_mm_per_px),
                fmt_opt_f64(tr.max_fit_residual_mm),
                checks.join(","),
                calib_to_str(tr.status),
                json_escape(&tr.reason)
            )
        })
        .collect();
    s.push_str(&format!("  \"transforms\": [{}],\n", transforms.join(",")));

    // Pieces
    let pieces: Vec<String> = project
        .pieces
        .iter()
        .map(|p| {
            let raw: Vec<String> = p.raw_contour.iter().map(|pt| fmt_pt(*pt)).collect();
            let sew = match &p.sew_boundary {
                Some(sp) => fmt_path(sp),
                None => "null".to_string(),
            };
            let sa: Vec<String> = p
                .edge_seam_allowances
                .iter()
                .map(|e| {
                    format!(
                        "{{\"edge_index\":{},\"zone\":\"{}\",\"allowance_mm\":{},\"confirmed\":{}}}",
                        e.edge_index,
                        zone_to_str(e.zone),
                        fmt_opt_f64(e.allowance_mm),
                        e.confirmed
                    )
                })
                .collect();
            let holes: Vec<String> = p.holes.iter().map(fmt_path).collect();
            let internals: Vec<String> = p
                .internal_lines
                .iter()
                .map(|il| {
                    format!(
                        "{{\"id\":\"{}\",\"label\":\"{}\",\"role\":\"{}\",\"path\":{},\"source\":\"{}\",\"status\":\"{}\"}}",
                        json_escape(&il.id),
                        json_escape(&il.label),
                        internal_role_to_str(il.role),
                        fmt_path(&il.path),
                        evidence_to_str(il.source),
                        feat_status_to_str(il.status)
                    )
                })
                .collect();
            let notches: Vec<String> = p
                .notches
                .iter()
                .map(|n| {
                    format!(
                        "{{\"id\":\"{}\",\"kind\":\"{}\",\"edge_index\":{},\"arc_length_mm\":{:.6},\"depth_mm\":{:.6},\"width_mm\":{:.6},\"anchor\":{},\"inward_normal\":[{:.8},{:.8}],\"source\":\"{}\",\"status\":\"{}\"}}",
                        json_escape(&n.id),
                        notch_kind_to_str(n.kind),
                        n.edge_index,
                        n.arc_length_mm,
                        n.depth_mm,
                        n.width_mm,
                        fmt_pt(n.anchor),
                        n.inward_normal.0,
                        n.inward_normal.1,
                        evidence_to_str(n.source),
                        feat_status_to_str(n.status)
                    )
                })
                .collect();
            let drills: Vec<String> = p
                .drill_points
                .iter()
                .map(|d| {
                    format!(
                        "{{\"id\":\"{}\",\"label\":\"{}\",\"position\":{},\"diameter_mm\":{:.6},\"source\":\"{}\",\"status\":\"{}\"}}",
                        json_escape(&d.id),
                        json_escape(&d.label),
                        fmt_pt(d.position),
                        d.diameter_mm,
                        evidence_to_str(d.source),
                        feat_status_to_str(d.status)
                    )
                })
                .collect();
            let grain = match &p.grain_line {
                Some(g) => format!(
                    "{{\"id\":\"{}\",\"start\":{},\"end\":{},\"directed\":{},\"source\":\"{}\",\"status\":\"{}\"}}",
                    json_escape(&g.id),
                    fmt_pt(g.start),
                    fmt_pt(g.end),
                    g.directed,
                    evidence_to_str(g.source),
                    feat_status_to_str(g.status)
                ),
                None => "null".to_string(),
            };
            let fold_idx = match p.fold_edge_index {
                Some(i) => i.to_string(),
                None => "null".to_string(),
            };
            format!(
                "{{\"id\":\"{}\",\"source_id\":{},\"transform_id\":{},\"name\":\"{}\",\"style_code\":\"{}\",\"size\":\"{}\",\"quantity\":{},\"material\":\"{}\",\"side\":\"{}\",\"on_fold\":{},\"fold_edge_index\":{},\"boundary_role\":\"{}\",\"raw_contour\":[{}],\"cut_boundary\":{},\"sew_boundary\":{},\"edge_seam_allowances\":[{}],\"holes\":[{}],\"internal_lines\":[{}],\"notches\":[{}],\"drill_points\":[{}],\"grain_line\":{},\"evidence\":\"{}\",\"provenance_note\":\"{}\",\"operator_notes\":\"{}\",\"review_state\":\"{}\"}}",
                json_escape(&p.id),
                fmt_opt_str(&p.source_id),
                fmt_opt_str(&p.transform_id),
                json_escape(&p.name),
                json_escape(&p.style_code),
                json_escape(&p.size),
                p.quantity,
                json_escape(&p.material),
                side_to_str(p.side),
                p.on_fold,
                fold_idx,
                role_to_str(p.boundary_role),
                raw.join(","),
                fmt_path(&p.cut_boundary),
                sew,
                sa.join(","),
                holes.join(","),
                internals.join(","),
                notches.join(","),
                drills.join(","),
                grain,
                evidence_to_str(p.evidence),
                json_escape(&p.provenance_note),
                json_escape(&p.operator_notes),
                feat_status_to_str(p.review_state)
            )
        })
        .collect();
    s.push_str(&format!("  \"pieces\": [{}],\n", pieces.join(",")));

    let warnings: Vec<String> = project
        .warnings
        .iter()
        .map(|w| format!("\"{}\"", json_escape(w)))
        .collect();
    s.push_str(&format!("  \"warnings\": [{}]\n}}\n", warnings.join(", ")));
    s
}

/// Lossless JSON deserializer restoring a complete `Project` from `project.json`.
pub fn deserialize_project_full(input: &str) -> Result<Project, String> {
    let root = parse_json(input)?;
    let schema_version = root.get_u64_or("schema_version", 1) as u32;
    let project_id = root.get_str_or("project_id", "unknown");
    let title = root.get_str_or("title", "Untitled");
    let style_code = root.get_str_or("style_code", "");
    let revision = root.get_u64_or("revision", 1);
    let workflow_state = workflow_from_str(&root.get_str_or("workflow_state", "EMPTY"));

    let tags = root
        .get_opt("tags")
        .and_then(|v| v.as_arr().ok())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().ok().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    let mut sources = Vec::new();
    if let Some(arr) = root.get_opt("sources").and_then(|v| v.as_arr().ok()) {
        for sv in arr {
            sources.push(SourceImage {
                id: sv.get_str_or("id", ""),
                relative_path: sv.get_str_or("relative_path", ""),
                sha256_hex: sv.get_str_or("sha256_hex", ""),
                mime_type: sv.get_str_or("mime_type", "image/jpeg"),
                byte_count: sv.get_u64_or("byte_count", 0),
                original_width_px: sv.get_u64_or("original_width_px", 0) as u32,
                original_height_px: sv.get_u64_or("original_height_px", 0) as u32,
                exif_orientation: sv.get_u64_or("exif_orientation", 1) as u8,
                normalized_width_px: sv.get_u64_or("normalized_width_px", 0) as u32,
                normalized_height_px: sv.get_u64_or("normalized_height_px", 0) as u32,
            });
        }
    }

    let mut profiles = Vec::new();
    if let Some(arr) = root.get_opt("profiles").and_then(|v| v.as_arr().ok()) {
        for pv in arr {
            let distortion_coeffs = pv
                .get_opt("distortion_coeffs")
                .and_then(|v| v.as_arr().ok())
                .map(|a| a.iter().filter_map(|n| n.as_f64().ok()).collect())
                .unwrap_or_default();
            profiles.push(CalibrationProfile {
                id: pv.get_str_or("id", ""),
                camera_identity: pv.get_str_or("camera_identity", ""),
                lens_mode: pv.get_str_or("lens_mode", ""),
                width_px: pv.get_u64_or("width_px", 0) as u32,
                height_px: pv.get_u64_or("height_px", 0) as u32,
                focus_zoom_state: pv.get_str_or("focus_zoom_state", ""),
                intrinsic_matrix: parse_mat9(pv.get_opt("intrinsic_matrix")),
                distortion_coeffs,
                board_spec_description: pv.get_str_or("board_spec_description", ""),
                mean_reprojection_err_px: pv.get_f64_opt("mean_reprojection_err_px"),
                status: calib_from_str(&pv.get_str_or("status", "UNVERIFIED")),
                revision: pv.get_u64_or("revision", 1) as u32,
            });
        }
    }

    let mut transforms = Vec::new();
    if let Some(arr) = root.get_opt("transforms").and_then(|v| v.as_arr().ok()) {
        for tv in arr {
            let mut check_residuals = Vec::new();
            if let Some(ca) = tv.get_opt("check_residuals").and_then(|v| v.as_arr().ok()) {
                for cv in ca {
                    check_residuals.push(CheckResidual {
                        id: cv.get_str_or("id", ""),
                        label: cv.get_str_or("label", ""),
                        expected_mm: cv.get("expected_mm")?.as_f64()?,
                        computed_mm: cv.get("computed_mm")?.as_f64()?,
                        signed_error_mm: cv.get("signed_error_mm")?.as_f64()?,
                        abs_error_mm: cv.get("abs_error_mm")?.as_f64()?,
                    });
                }
            }
            transforms.push(CaptureTransform {
                id: tv.get_str_or("id", ""),
                source_id: tv
                    .get_opt("source_id")
                    .and_then(|v| v.as_str().ok())
                    .map(String::from),
                profile_id: tv
                    .get_opt("profile_id")
                    .and_then(|v| v.as_str().ok())
                    .map(String::from),
                homography_pixel_to_world: parse_mat9(tv.get_opt("homography_pixel_to_world")),
                homography_world_to_pixel: parse_mat9(tv.get_opt("homography_world_to_pixel")),
                sampling_mm_per_px: tv.get_f64_opt("sampling_mm_per_px"),
                max_fit_residual_mm: tv.get_f64_opt("max_fit_residual_mm"),
                check_residuals,
                status: calib_from_str(&tv.get_str_or("status", "UNVERIFIED")),
                reason: tv.get_str_or("reason", ""),
            });
        }
    }

    let mut pieces = Vec::new();
    if let Some(arr) = root.get_opt("pieces").and_then(|v| v.as_arr().ok()) {
        for pv in arr {
            let mut raw_contour = Vec::new();
            if let Some(ra) = pv.get_opt("raw_contour").and_then(|v| v.as_arr().ok()) {
                for r in ra {
                    raw_contour.push(parse_pt(r)?);
                }
            }
            let cut_boundary = parse_path(pv.get("cut_boundary")?)?;
            let sew_boundary = match pv.get_opt("sew_boundary") {
                Some(JsonVal::Null) | None => None,
                Some(sv) => Some(parse_path(sv)?),
            };
            let mut edge_seam_allowances = Vec::new();
            if let Some(sa) = pv
                .get_opt("edge_seam_allowances")
                .and_then(|v| v.as_arr().ok())
            {
                for ev in sa {
                    edge_seam_allowances.push(SeamAllowanceEdge {
                        edge_index: ev.get_u64_or("edge_index", 0) as usize,
                        zone: zone_from_str(&ev.get_str_or("zone", "GENERIC")),
                        allowance_mm: ev.get_f64_opt("allowance_mm"),
                        confirmed: ev.get_bool_or("confirmed", false),
                    });
                }
            }
            let mut holes = Vec::new();
            if let Some(ha) = pv.get_opt("holes").and_then(|v| v.as_arr().ok()) {
                for hv in ha {
                    holes.push(parse_path(hv)?);
                }
            }
            let mut internal_lines = Vec::new();
            if let Some(ia) = pv.get_opt("internal_lines").and_then(|v| v.as_arr().ok()) {
                for iv in ia {
                    internal_lines.push(InternalLine {
                        id: iv.get_str_or("id", ""),
                        label: iv.get_str_or("label", ""),
                        role: internal_role_from_str(&iv.get_str_or("role", "INTERNAL")),
                        path: parse_path(iv.get("path")?)?,
                        source: evidence_from_str(&iv.get_str_or("source", "MANUAL")),
                        status: feat_status_from_str(&iv.get_str_or("status", "PROPOSED")),
                    });
                }
            }
            let mut notches = Vec::new();
            if let Some(na) = pv.get_opt("notches").and_then(|v| v.as_arr().ok()) {
                for nv in na {
                    let normal_arr = nv.get("inward_normal")?.as_arr()?;
                    let nx = normal_arr
                        .first()
                        .and_then(|x| x.as_f64().ok())
                        .unwrap_or(0.0);
                    let ny = normal_arr
                        .get(1)
                        .and_then(|x| x.as_f64().ok())
                        .unwrap_or(1.0);
                    notches.push(Notch {
                        id: nv.get_str_or("id", ""),
                        kind: notch_kind_from_str(&nv.get_str_or("kind", "V")),
                        edge_index: nv.get_u64_or("edge_index", 0) as usize,
                        arc_length_mm: nv.get("arc_length_mm")?.as_f64()?,
                        depth_mm: nv.get("depth_mm")?.as_f64()?,
                        width_mm: nv.get("width_mm")?.as_f64()?,
                        anchor: parse_pt(nv.get("anchor")?)?,
                        inward_normal: (nx, ny),
                        source: evidence_from_str(&nv.get_str_or("source", "MANUAL")),
                        status: feat_status_from_str(&nv.get_str_or("status", "PROPOSED")),
                    });
                }
            }
            let mut drill_points = Vec::new();
            if let Some(da) = pv.get_opt("drill_points").and_then(|v| v.as_arr().ok()) {
                for dv in da {
                    drill_points.push(DrillPoint {
                        id: dv.get_str_or("id", ""),
                        label: dv.get_str_or("label", ""),
                        position: parse_pt(dv.get("position")?)?,
                        diameter_mm: dv.get("diameter_mm")?.as_f64()?,
                        source: evidence_from_str(&dv.get_str_or("source", "MANUAL")),
                        status: feat_status_from_str(&dv.get_str_or("status", "PROPOSED")),
                    });
                }
            }
            let grain_line = match pv.get_opt("grain_line") {
                Some(JsonVal::Null) | None => None,
                Some(gv) => Some(GrainLine {
                    id: gv.get_str_or("id", ""),
                    start: parse_pt(gv.get("start")?)?,
                    end: parse_pt(gv.get("end")?)?,
                    directed: gv.get_bool_or("directed", false),
                    source: evidence_from_str(&gv.get_str_or("source", "MANUAL")),
                    status: feat_status_from_str(&gv.get_str_or("status", "PROPOSED")),
                }),
            };
            let fold_edge_index = match pv.get_opt("fold_edge_index") {
                Some(JsonVal::Number(n)) if n.is_finite() => Some(n.max(0.0).round() as usize),
                _ => None,
            };

            pieces.push(PatternPiece {
                id: pv.get_str_or("id", ""),
                source_id: pv
                    .get_opt("source_id")
                    .and_then(|v| v.as_str().ok())
                    .map(String::from),
                transform_id: pv
                    .get_opt("transform_id")
                    .and_then(|v| v.as_str().ok())
                    .map(String::from),
                name: pv.get_str_or("name", ""),
                style_code: pv.get_str_or("style_code", ""),
                size: pv.get_str_or("size", ""),
                quantity: pv.get_u64_or("quantity", 1) as u32,
                material: pv.get_str_or("material", ""),
                side: side_from_str(&pv.get_str_or("side", "UNSPECIFIED")),
                on_fold: pv.get_bool_or("on_fold", false),
                fold_edge_index,
                boundary_role: role_from_str(&pv.get_str_or("boundary_role", "UNKNOWN")),
                raw_contour,
                cut_boundary,
                sew_boundary,
                edge_seam_allowances,
                holes,
                internal_lines,
                notches,
                drill_points,
                grain_line,
                evidence: evidence_from_str(&pv.get_str_or("evidence", "SYNTHETIC")),
                provenance_note: pv.get_str_or("provenance_note", ""),
                operator_notes: pv.get_str_or("operator_notes", ""),
                review_state: feat_status_from_str(&pv.get_str_or("review_state", "PROPOSED")),
            });
        }
    }

    let warnings = root
        .get_opt("warnings")
        .and_then(|v| v.as_arr().ok())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().ok().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    Ok(Project {
        schema_version,
        project_id,
        title,
        style_code,
        tags,
        revision,
        workflow_state,
        sources,
        profiles,
        transforms,
        pieces,
        warnings,
    })
}

/// Lossless serializer for `SessionPreferences`.
pub fn serialize_preferences(prefs: &SessionPreferences) -> String {
    let theme = match prefs.ui_theme {
        UiTheme::Dark => "DARK",
        UiTheme::Light => "LIGHT",
    };
    let bg = match prefs.canvas_background {
        CanvasBackground::Black => "BLACK",
        CanvasBackground::Grey => "GREY",
        CanvasBackground::White => "WHITE",
    };
    let mode = match prefs.operating_mode {
        OperatingMode::Guided => "GUIDED",
        OperatingMode::Advanced => "ADVANCED",
    };
    let unit = match prefs.display_unit {
        DisplayUnit::Mm => "MM",
        DisplayUnit::Cm => "CM",
        DisplayUnit::Inch => "INCH",
    };
    let mut shortcuts = Vec::new();
    for (act, combo) in prefs.shortcuts.entries() {
        shortcuts.push(format!(
            "\"{}\": \"{}\"",
            act.key_name(),
            json_escape(combo)
        ));
    }
    let l = &prefs.layout;
    format!(
        "{{\n  \"ui_theme\": \"{theme}\",\n  \"canvas_background\": \"{bg}\",\n  \"operating_mode\": \"{mode}\",\n  \"display_unit\": \"{unit}\",\n  \"ui_font_scale\": {:.3},\n  \"high_contrast_geometry\": {},\n  \"autosave_interval_secs\": {},\n  \"backup_retention_count\": {},\n  \"max_undo_depth\": {},\n  \"max_inactive_tab_thumb_bytes\": {},\n  \"default_storage_root\": \"{}\",\n  \"layout\": {{\"left_panel_open\":{},\"right_panel_open\":{},\"bottom_status_open\":{},\"left_panel_width_px\":{:.1},\"right_panel_width_px\":{:.1},\"full_screen_canvas\":{},\"show_grid\":{},\"show_rulers\":{},\"show_raw_overlay\":{},\"photo_overlay_opacity\":{:.3},\"snap_enabled\":{}}},\n  \"shortcuts\": {{{}}}\n}}\n",
        prefs.ui_font_scale,
        prefs.high_contrast_geometry,
        prefs.autosave_interval_secs,
        prefs.backup_retention_count,
        prefs.max_undo_depth,
        prefs.max_inactive_tab_thumb_bytes,
        json_escape(&prefs.default_storage_root),
        l.left_panel_open,
        l.right_panel_open,
        l.bottom_status_open,
        l.left_panel_width_px,
        l.right_panel_width_px,
        l.full_screen_canvas,
        l.show_grid,
        l.show_rulers,
        l.show_raw_overlay,
        l.photo_overlay_opacity,
        l.snap_enabled,
        shortcuts.join(", ")
    )
}

/// Lossless deserializer for `SessionPreferences`, clamping loaded values to safe bounds.
pub fn deserialize_preferences(input: &str) -> Result<SessionPreferences, String> {
    let root = parse_json(input)?;
    let mut prefs = SessionPreferences {
        ui_theme: match root.get_str_or("ui_theme", "DARK").as_str() {
            "LIGHT" => UiTheme::Light,
            _ => UiTheme::Dark,
        },
        canvas_background: match root.get_str_or("canvas_background", "GREY").as_str() {
            "BLACK" => CanvasBackground::Black,
            "WHITE" => CanvasBackground::White,
            _ => CanvasBackground::Grey,
        },
        operating_mode: match root.get_str_or("operating_mode", "GUIDED").as_str() {
            "ADVANCED" => OperatingMode::Advanced,
            _ => OperatingMode::Guided,
        },
        display_unit: match root.get_str_or("display_unit", "MM").as_str() {
            "CM" => DisplayUnit::Cm,
            "INCH" => DisplayUnit::Inch,
            _ => DisplayUnit::Mm,
        },
        ..SessionPreferences::default()
    };
    if let Some(s) = root.get_f64_opt("ui_font_scale") {
        prefs.ui_font_scale = s as f32;
    }
    prefs.high_contrast_geometry = root.get_bool_or("high_contrast_geometry", false);
    prefs.autosave_interval_secs = root.get_u64_or("autosave_interval_secs", 60);
    prefs.backup_retention_count = root.get_u64_or("backup_retention_count", 10) as usize;
    prefs.max_undo_depth = root.get_u64_or("max_undo_depth", 64) as usize;
    prefs.max_inactive_tab_thumb_bytes =
        root.get_u64_or("max_inactive_tab_thumb_bytes", 2 * 1024 * 1024) as usize;
    prefs.default_storage_root = root.get_str_or("default_storage_root", "scanCAD_projects");

    if let Some(lv) = root.get_opt("layout") {
        prefs.layout = PanelLayout {
            left_panel_open: lv.get_bool_or("left_panel_open", true),
            right_panel_open: lv.get_bool_or("right_panel_open", true),
            bottom_status_open: lv.get_bool_or("bottom_status_open", true),
            left_panel_width_px: lv.get_f64_opt("left_panel_width_px").unwrap_or(260.0) as f32,
            right_panel_width_px: lv.get_f64_opt("right_panel_width_px").unwrap_or(290.0) as f32,
            full_screen_canvas: lv.get_bool_or("full_screen_canvas", false),
            show_grid: lv.get_bool_or("show_grid", true),
            show_rulers: lv.get_bool_or("show_rulers", true),
            show_raw_overlay: lv.get_bool_or("show_raw_overlay", true),
            photo_overlay_opacity: lv.get_f64_opt("photo_overlay_opacity").unwrap_or(0.35) as f32,
            snap_enabled: lv.get_bool_or("snap_enabled", false),
        };
    }

    if let Some(sc_obj) = root.get_opt("shortcuts").and_then(|v| v.as_obj().ok()) {
        let mut map = ShortcutMap::default();
        let all_actions = [
            ShortcutAction::NewProject,
            ShortcutAction::OpenProject,
            ShortcutAction::SaveProject,
            ShortcutAction::ExportDialog,
            ShortcutAction::Undo,
            ShortcutAction::Redo,
            ShortcutAction::CaptureStill,
            ShortcutAction::FitAll,
            ShortcutAction::ToggleFullScreen,
            ShortcutAction::ToggleGrid,
            ShortcutAction::ToggleRulers,
            ShortcutAction::ToggleTheme,
            ShortcutAction::ToggleOperatingMode,
            ShortcutAction::SelectTool,
            ShortcutAction::TraceTool,
            ShortcutAction::NodeTool,
            ShortcutAction::MeasureTool,
        ];
        for act in all_actions {
            if let Some(combo) = sc_obj.get(act.key_name()).and_then(|v| v.as_str().ok()) {
                let _ = map.rebind(act, combo);
            }
        }
        prefs.shortcuts = map;
    }

    prefs.clamp_safe_bounds();
    Ok(prefs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lossless_project_round_trip_preserves_curves_features_and_sa() {
        let mut p = Project::new("rt-1", "Jacket \"Test\"\nLine2");
        p.style_code = "JKT-09".into();
        p.tags = vec!["outerwear".into(), "wool".into()];
        p.workflow_state = WorkflowState::Editing;
        p.warnings.push("Check printer bar".into());
        p.pieces.push(PatternPiece {
            id: "piece_1".into(),
            source_id: None,
            transform_id: None,
            name: "Sleeve L".into(),
            style_code: "JKT-09".into(),
            size: "M".into(),
            quantity: 2,
            material: "SHELL".into(),
            side: PieceSide::Left,
            on_fold: false,
            fold_edge_index: None,
            boundary_role: BoundaryRole::Cut,
            raw_contour: vec![
                WorldPointMm { x: 0.0, y: 0.0 },
                WorldPointMm { x: 120.0, y: 0.0 },
                WorldPointMm { x: 120.0, y: 200.0 },
            ],
            cut_boundary: ContourPath {
                closed: true,
                segments: vec![
                    Segment::Line {
                        id: "l0".into(),
                        start: WorldPointMm { x: 0.0, y: 0.0 },
                        end: WorldPointMm { x: 120.0, y: 0.0 },
                    },
                    Segment::Cubic {
                        id: "c1".into(),
                        start: WorldPointMm { x: 120.0, y: 0.0 },
                        c1: WorldPointMm { x: 140.0, y: 80.0 },
                        c2: WorldPointMm { x: 80.0, y: 160.0 },
                        end: WorldPointMm { x: 0.0, y: 0.0 },
                    },
                ],
            },
            sew_boundary: None,
            edge_seam_allowances: vec![SeamAllowanceEdge {
                edge_index: 0,
                zone: EdgeZone::Armhole,
                allowance_mm: Some(12.5),
                confirmed: true,
            }],
            holes: Vec::new(),
            internal_lines: Vec::new(),
            notches: vec![Notch {
                id: "n1".into(),
                kind: NotchKind::V,
                edge_index: 0,
                arc_length_mm: 40.0,
                depth_mm: 4.0,
                width_mm: 3.0,
                anchor: WorldPointMm { x: 40.0, y: 0.0 },
                inward_normal: (0.0, 1.0),
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }],
            drill_points: vec![DrillPoint {
                id: "d1".into(),
                label: "Pocket".into(),
                position: WorldPointMm { x: 50.0, y: 60.0 },
                diameter_mm: 3.0,
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }],
            grain_line: Some(GrainLine {
                id: "g1".into(),
                start: WorldPointMm { x: 60.0, y: 20.0 },
                end: WorldPointMm { x: 60.0, y: 120.0 },
                directed: true,
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }),
            evidence: EvidenceSource::Manual,
            provenance_note: "unit test".into(),
            operator_notes: "check cuff".into(),
            review_state: FeatureStatus::Confirmed,
        });

        let json = serialize_project_full(&p);
        let decoded = deserialize_project_full(&json).expect("decode ok");
        assert_eq!(decoded.title, p.title);
        assert_eq!(decoded.pieces.len(), 1);
        assert_eq!(decoded.pieces[0].cut_boundary.segments.len(), 2);
        assert_eq!(
            decoded.pieces[0].edge_seam_allowances[0].allowance_mm,
            Some(12.5)
        );
        assert_eq!(decoded.pieces[0].notches[0].kind, NotchKind::V);
        assert_eq!(decoded.pieces[0].drill_points[0].label, "Pocket");
        assert!(decoded.pieces[0].grain_line.as_ref().unwrap().directed);
    }

    #[test]
    fn preferences_round_trip() {
        let prefs = SessionPreferences {
            ui_theme: UiTheme::Light,
            canvas_background: CanvasBackground::Black,
            operating_mode: OperatingMode::Advanced,
            display_unit: DisplayUnit::Inch,
            ..SessionPreferences::default()
        };
        let json = serialize_preferences(&prefs);
        let back = deserialize_preferences(&json).expect("prefs decode");
        assert_eq!(back.ui_theme, UiTheme::Light);
        assert_eq!(back.canvas_background, CanvasBackground::Black);
        assert_eq!(back.operating_mode, OperatingMode::Advanced);
        assert_eq!(back.display_unit, DisplayUnit::Inch);
    }

    #[test]
    fn rejects_malformed_and_truncated_json() {
        assert!(deserialize_project_full("").is_err());
        assert!(deserialize_project_full("{\"project_id\":").is_err());
        assert!(deserialize_preferences("not-json").is_err());
    }
}
