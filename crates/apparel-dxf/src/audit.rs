//! Pure-Rust offline ASCII R12 DXF structural parser & self-auditor.
//!
//! Validates paired `(group_code, value)` structure, section/block/polyline balance,
//! metric header variables (`$ACADVER`, `$INSUNITS`, `$MEASUREMENT`), layer definitions,
//! `INSERT`->`BLOCK` integrity, strict `1:1` insert scale factors, non-finite coordinates,
//! and reconstructed world-space bounding boxes.
//!
//! NOTE: This is an offline **structural self-audit** bundled inside `scanCAD` — it does NOT
//! replace independent Python `ezdxf` QA (`qa/dxf/verify_dxf.py`) or licensed Optitex PDS 25
//! import verification.

use std::collections::{BTreeMap, HashSet};

use crate::writer::DxfDialect;

#[derive(Debug, Clone, PartialEq)]
pub struct DxfBlockSummary {
    pub name: String,
    pub entity_count: usize,
    pub polyline_count: usize,
    pub closed_polyline_count: usize,
    pub line_count: usize,
    pub circle_count: usize,
    pub text_count: usize,
    pub min_x: Option<f64>,
    pub min_y: Option<f64>,
    pub max_x: Option<f64>,
    pub max_y: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DxfInsertSummary {
    pub block_name: String,
    pub x: f64,
    pub y: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub scale_z: f64,
    pub rotation_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DxfAuditReport {
    pub valid: bool,
    pub dialect_checked: String,
    pub acadver: Option<String>,
    pub insunits: Option<i32>,
    pub measurement: Option<i32>,
    pub has_eof: bool,
    pub sections: Vec<String>,
    pub declared_layers: Vec<String>,
    pub used_layers: Vec<String>,
    pub blocks: Vec<DxfBlockSummary>,
    pub inserts: Vec<DxfInsertSummary>,
    pub total_pairs: usize,
    pub total_entities: usize,
    pub polyline_count: usize,
    pub closed_polyline_count: usize,
    pub sew_polyline_count: usize,
    pub line_count: usize,
    pub circle_count: usize,
    pub text_count: usize,
    pub vertex_count: usize,
    pub world_bounds_mm: Option<(f64, f64, f64, f64)>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub note: String,
}

impl DxfAuditReport {
    pub fn to_json(&self) -> String {
        let esc = |s: &str| {
            s.replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
                .replace('\r', "\\r")
        };
        let str_arr = |items: &[String]| -> String {
            let inner: Vec<String> = items.iter().map(|s| format!("\"{}\"", esc(s))).collect();
            format!("[{}]", inner.join(","))
        };
        let bounds_json = match self.world_bounds_mm {
            Some((mnx, mny, mxx, mxy)) => {
                format!("[{mnx:.4},{mny:.4},{mxx:.4},{mxy:.4}]")
            }
            None => "null".to_string(),
        };
        let acad = self
            .acadver
            .as_deref()
            .map(|v| format!("\"{}\"", esc(v)))
            .unwrap_or_else(|| "null".to_string());
        let insu = self
            .insunits
            .map(|v| v.to_string())
            .unwrap_or_else(|| "null".to_string());
        let meas = self
            .measurement
            .map(|v| v.to_string())
            .unwrap_or_else(|| "null".to_string());
        format!(
            "{{\n  \"valid\": {},\n  \"dialect_checked\": \"{}\",\n  \"acadver\": {acad},\n  \"insunits\": {insu},\n  \"measurement\": {meas},\n  \"has_eof\": {},\n  \"sections\": {},\n  \"declared_layers\": {},\n  \"used_layers\": {},\n  \"block_count\": {},\n  \"insert_count\": {},\n  \"total_pairs\": {},\n  \"total_entities\": {},\n  \"polyline_count\": {},\n  \"closed_polyline_count\": {},\n  \"sew_polyline_count\": {},\n  \"line_count\": {},\n  \"circle_count\": {},\n  \"text_count\": {},\n  \"vertex_count\": {},\n  \"world_bounds_mm\": {bounds_json},\n  \"errors\": {},\n  \"warnings\": {},\n  \"note\": \"{}\"\n}}",
            self.valid,
            esc(&self.dialect_checked),
            self.has_eof,
            str_arr(&self.sections),
            str_arr(&self.declared_layers),
            str_arr(&self.used_layers),
            self.blocks.len(),
            self.inserts.len(),
            self.total_pairs,
            self.total_entities,
            self.polyline_count,
            self.closed_polyline_count,
            self.sew_polyline_count,
            self.line_count,
            self.circle_count,
            self.text_count,
            self.vertex_count,
            str_arr(&self.errors),
            str_arr(&self.warnings),
            esc(&self.note),
        )
    }
}

fn update_bounds(bounds: &mut Option<(f64, f64, f64, f64)>, x: f64, y: f64) {
    match bounds {
        Some((mnx, mny, mxx, mxy)) => {
            *mnx = mnx.min(x);
            *mny = mny.min(y);
            *mxx = mxx.max(x);
            *mxy = mxy.max(y);
        }
        None => *bounds = Some((x, y, x, y)),
    }
}

fn parse_group_pairs(ascii: &str) -> Result<Vec<(i32, String)>, String> {
    let lines: Vec<&str> = ascii.lines().map(|l| l.trim_end_matches('\r')).collect();
    if lines.is_empty() {
        return Err("DXF input is empty.".to_string());
    }
    let mut pairs = Vec::with_capacity(lines.len() / 2);
    let mut i = 0usize;
    while i < lines.len() {
        if i + 1 >= lines.len() {
            if lines[i].trim().is_empty() {
                break;
            }
            return Err(format!(
                "Truncated DXF group-code pair at line {} ('{}' missing value).",
                i + 1,
                lines[i].trim()
            ));
        }
        let code_str = lines[i].trim();
        let code: i32 = code_str.parse().map_err(|_| {
            format!(
                "Invalid integer DXF group code '{code_str}' at line {}.",
                i + 1
            )
        })?;
        pairs.push((code, lines[i + 1].trim().to_string()));
        i += 2;
    }
    Ok(pairs)
}

/// Parses and structurally audits an ASCII R12 DXF file without external Python/OpenCV tools.
pub fn audit_dxf_ascii(ascii: &str, expected_dialect: Option<DxfDialect>) -> DxfAuditReport {
    let dialect_checked = expected_dialect
        .map(|d| d.as_str().to_string())
        .unwrap_or_else(|| "AUTO".to_string());
    let note = "Pure-Rust structural self-audit only; independent ezdxf QA and licensed Optitex PDS 25 import remain required before production claims.".to_string();

    let pairs = match parse_group_pairs(ascii) {
        Ok(p) => p,
        Err(err) => {
            return DxfAuditReport {
                valid: false,
                dialect_checked,
                acadver: None,
                insunits: None,
                measurement: None,
                has_eof: false,
                sections: Vec::new(),
                declared_layers: Vec::new(),
                used_layers: Vec::new(),
                blocks: Vec::new(),
                inserts: Vec::new(),
                total_pairs: 0,
                total_entities: 0,
                polyline_count: 0,
                closed_polyline_count: 0,
                sew_polyline_count: 0,
                line_count: 0,
                circle_count: 0,
                text_count: 0,
                vertex_count: 0,
                world_bounds_mm: None,
                errors: vec![err],
                warnings: Vec::new(),
                note,
            };
        }
    };

    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut sections = Vec::new();
    let mut declared_layers_set: HashSet<String> = HashSet::new();
    let mut used_layers_set: HashSet<String> = HashSet::new();
    let mut declared_layers = Vec::new();
    let mut acadver: Option<String> = None;
    let mut insunits: Option<i32> = None;
    let mut measurement: Option<i32> = None;
    let mut has_eof = false;

    let mut cur_section: Option<String> = None;
    let mut cur_header_var: Option<String> = None;
    let mut in_table: Option<String> = None;
    let mut in_layer_entry = false;

    let mut cur_block: Option<DxfBlockSummary> = None;
    let mut block_names: HashSet<String> = HashSet::new();
    let mut blocks: Vec<DxfBlockSummary> = Vec::new();
    let mut inserts: Vec<DxfInsertSummary> = Vec::new();

    #[derive(Default)]
    struct PendingInsert {
        block_name: Option<String>,
        x: f64,
        y: f64,
        scale_x: f64,
        scale_y: f64,
        scale_z: f64,
        rotation_deg: f64,
    }
    let mut pending_insert: Option<PendingInsert> = None;

    let mut cur_entity: Option<String> = None;
    let mut in_polyline = false;
    let mut polyline_closed = false;
    let mut polyline_vertices = 0usize;
    let mut polyline_is_sew = false;
    let mut cur_x: Option<f64> = None;
    let mut cur_y: Option<f64> = None;
    let mut cur_r: Option<f64> = None;

    let mut total_entities = 0usize;
    let mut polyline_count = 0usize;
    let mut closed_polyline_count = 0usize;
    let mut sew_polyline_count = 0usize;
    let mut line_count = 0usize;
    let mut circle_count = 0usize;
    let mut text_count = 0usize;
    let mut vertex_count = 0usize;

    let flush_insert = |pi: &mut Option<PendingInsert>, inserts: &mut Vec<DxfInsertSummary>| {
        if let Some(p) = pi.take() {
            let name = p.block_name.unwrap_or_default();
            inserts.push(DxfInsertSummary {
                block_name: name,
                x: p.x,
                y: p.y,
                scale_x: p.scale_x,
                scale_y: p.scale_y,
                scale_z: p.scale_z,
                rotation_deg: p.rotation_deg,
            });
        }
    };

    let flush_vertex_to_block =
        |blk: &mut Option<DxfBlockSummary>, cx: &mut Option<f64>, cy: &mut Option<f64>| {
            if let (Some(x), Some(y)) = (cx.take(), cy.take()) {
                if let Some(b) = blk.as_mut() {
                    let mut tmp = match (b.min_x, b.min_y, b.max_x, b.max_y) {
                        (Some(a), Some(c), Some(d), Some(e)) => Some((a, c, d, e)),
                        _ => None,
                    };
                    update_bounds(&mut tmp, x, y);
                    if let Some((a, c, d, e)) = tmp {
                        b.min_x = Some(a);
                        b.min_y = Some(c);
                        b.max_x = Some(d);
                        b.max_y = Some(e);
                    }
                }
            }
        };

    for (idx, (code, val)) in pairs.iter().enumerate() {
        // Validate numeric finiteness on coordinate & scale group codes.
        if matches!(*code, 10..=39 | 40..=43 | 50) {
            match val.parse::<f64>() {
                Ok(n) if n.is_finite() => {}
                _ => {
                    errors.push(format!(
                        "Non-finite or invalid numeric value '{val}' for group code {code} (pair #{}).",
                        idx + 1
                    ));
                    continue;
                }
            }
        }

        if *code == 0 {
            // Flush pending vertex bounds before switching entity.
            if matches!(cur_entity.as_deref(), Some("VERTEX" | "LINE")) {
                flush_vertex_to_block(&mut cur_block, &mut cur_x, &mut cur_y);
            }
            if cur_entity.as_deref() == Some("CIRCLE") {
                if let (Some(cx), Some(cy), Some(r)) = (cur_x.take(), cur_y.take(), cur_r.take()) {
                    let rad = r.abs();
                    let mut p1x = Some(cx - rad);
                    let mut p1y = Some(cy - rad);
                    flush_vertex_to_block(&mut cur_block, &mut p1x, &mut p1y);
                    let mut p2x = Some(cx + rad);
                    let mut p2y = Some(cy + rad);
                    flush_vertex_to_block(&mut cur_block, &mut p2x, &mut p2y);
                } else {
                    cur_x = None;
                    cur_y = None;
                    cur_r = None;
                }
            }
            if cur_entity.as_deref() == Some("INSERT") {
                flush_insert(&mut pending_insert, &mut inserts);
            }
            in_layer_entry = false;

            match val.as_str() {
                "EOF" => {
                    has_eof = true;
                    cur_entity = None;
                    break;
                }
                "SECTION" => {
                    if let Some(open) = &cur_section {
                        errors.push(format!("Unclosed SECTION '{open}' before new SECTION."));
                    }
                    cur_section = Some(String::new());
                    cur_entity = None;
                }
                "ENDSEC" => {
                    if let Some(open_blk) = cur_block.take() {
                        errors.push(format!("Unclosed BLOCK '{}' before ENDSEC.", open_blk.name));
                    }
                    if in_polyline {
                        errors
                            .push("Unclosed POLYLINE (missing SEQEND) before ENDSEC.".to_string());
                        in_polyline = false;
                    }
                    if in_table.is_some() {
                        errors.push("Unclosed TABLE (missing ENDTAB) before ENDSEC.".to_string());
                        in_table = None;
                    }
                    if cur_section.take().is_none() {
                        errors.push("Unexpected ENDSEC outside any SECTION.".to_string());
                    }
                    cur_header_var = None;
                    cur_entity = None;
                }
                "TABLE" => {
                    if cur_section.as_deref() == Some("TABLES") {
                        in_table = Some(String::new());
                    }
                    cur_entity = None;
                }
                "ENDTAB" => {
                    if in_table.take().is_none() {
                        errors.push("Unexpected ENDTAB outside any TABLE.".to_string());
                    }
                    cur_entity = None;
                }
                "LAYER" if in_table.as_deref() == Some("LAYER") => {
                    in_layer_entry = true;
                    cur_entity = None;
                }
                "BLOCK" => {
                    if cur_section.as_deref() != Some("BLOCKS") {
                        errors.push("BLOCK encountered outside BLOCKS section.".to_string());
                    }
                    if let Some(prev) = cur_block.take() {
                        errors.push(format!(
                            "Nested/unclosed BLOCK '{}' before new BLOCK.",
                            prev.name
                        ));
                    }
                    cur_block = Some(DxfBlockSummary {
                        name: String::new(),
                        entity_count: 0,
                        polyline_count: 0,
                        closed_polyline_count: 0,
                        line_count: 0,
                        circle_count: 0,
                        text_count: 0,
                        min_x: None,
                        min_y: None,
                        max_x: None,
                        max_y: None,
                    });
                    cur_entity = Some("BLOCK".to_string());
                }
                "ENDBLK" => {
                    if in_polyline {
                        errors
                            .push("Unclosed POLYLINE (missing SEQEND) before ENDBLK.".to_string());
                        in_polyline = false;
                    }
                    match cur_block.take() {
                        Some(b) => {
                            if b.name.is_empty() {
                                errors.push(
                                    "BLOCK definition missing name (group code 2).".to_string(),
                                );
                            } else if !block_names.insert(b.name.clone()) {
                                errors.push(format!("Duplicate BLOCK name '{}'.", b.name));
                            }
                            blocks.push(b);
                        }
                        None => {
                            errors.push("Unexpected ENDBLK without matching BLOCK.".to_string())
                        }
                    }
                    cur_entity = None;
                }
                "POLYLINE" => {
                    if in_polyline {
                        errors.push("Nested POLYLINE without SEQEND.".to_string());
                    }
                    in_polyline = true;
                    polyline_closed = false;
                    polyline_vertices = 0;
                    polyline_is_sew = false;
                    polyline_count += 1;
                    total_entities += 1;
                    if let Some(b) = cur_block.as_mut() {
                        b.entity_count += 1;
                        b.polyline_count += 1;
                    }
                    cur_entity = Some("POLYLINE".to_string());
                }
                "VERTEX" => {
                    if !in_polyline {
                        errors.push("VERTEX encountered outside POLYLINE.".to_string());
                    }
                    polyline_vertices += 1;
                    vertex_count += 1;
                    cur_entity = Some("VERTEX".to_string());
                }
                "SEQEND" => {
                    if !in_polyline {
                        errors.push("Unexpected SEQEND without matching POLYLINE.".to_string());
                    } else {
                        if polyline_closed {
                            closed_polyline_count += 1;
                            if let Some(b) = cur_block.as_mut() {
                                b.closed_polyline_count += 1;
                            }
                            if polyline_vertices < 3 {
                                errors.push(format!(
                                    "Closed POLYLINE has only {polyline_vertices} vertices (minimum 3)."
                                ));
                            }
                        } else if polyline_vertices < 2 {
                            errors.push(format!(
                                "Open POLYLINE has only {polyline_vertices} vertices (minimum 2)."
                            ));
                        }
                        if polyline_is_sew {
                            sew_polyline_count += 1;
                        }
                        in_polyline = false;
                        polyline_is_sew = false;
                    }
                    cur_entity = Some("SEQEND".to_string());
                }
                "LINE" => {
                    line_count += 1;
                    total_entities += 1;
                    if let Some(b) = cur_block.as_mut() {
                        b.entity_count += 1;
                        b.line_count += 1;
                    }
                    cur_entity = Some("LINE".to_string());
                }
                "CIRCLE" => {
                    circle_count += 1;
                    total_entities += 1;
                    if let Some(b) = cur_block.as_mut() {
                        b.entity_count += 1;
                        b.circle_count += 1;
                    }
                    cur_entity = Some("CIRCLE".to_string());
                }
                "TEXT" => {
                    text_count += 1;
                    total_entities += 1;
                    if let Some(b) = cur_block.as_mut() {
                        b.entity_count += 1;
                        b.text_count += 1;
                    }
                    cur_entity = Some("TEXT".to_string());
                }
                "INSERT" => {
                    total_entities += 1;
                    pending_insert = Some(PendingInsert {
                        scale_x: 1.0,
                        scale_y: 1.0,
                        scale_z: 1.0,
                        ..PendingInsert::default()
                    });
                    cur_entity = Some("INSERT".to_string());
                }
                other => {
                    cur_entity = Some(other.to_string());
                }
            }
            continue;
        }

        // Section / table / header state transitions.
        if cur_section.as_deref() == Some("") && *code == 2 {
            cur_section = Some(val.clone());
            sections.push(val.clone());
            continue;
        }
        if cur_section.as_deref() == Some("HEADER") {
            if *code == 9 {
                cur_header_var = Some(val.clone());
            } else if let Some(var) = cur_header_var.as_deref() {
                match (var, *code) {
                    ("$ACADVER", 1) => acadver = Some(val.clone()),
                    ("$INSUNITS", 70) => insunits = val.parse::<i32>().ok(),
                    ("$MEASUREMENT", 70) => measurement = val.parse::<i32>().ok(),
                    _ => {}
                }
            }
            continue;
        }
        if in_table.as_deref() == Some("") && *code == 2 {
            in_table = Some(val.clone());
            continue;
        }
        if in_layer_entry && *code == 2 {
            if declared_layers_set.insert(val.clone()) {
                declared_layers.push(val.clone());
            }
            continue;
        }

        // Entity / block fields.
        if *code == 8 && cur_entity.is_some() {
            used_layers_set.insert(val.clone());
        }
        match cur_entity.as_deref() {
            Some("BLOCK") if *code == 2 => {
                if let Some(b) = cur_block.as_mut() {
                    b.name = val.clone();
                }
            }
            Some("POLYLINE") if *code == 8 => {
                if val == "14" || val == "SEW_LINE" {
                    polyline_is_sew = true;
                }
            }
            Some("POLYLINE") if *code == 70 => {
                if let Ok(flags) = val.parse::<i32>() {
                    polyline_closed = (flags & 1) != 0;
                }
            }
            Some("VERTEX") => {
                if *code == 10 {
                    cur_x = val.parse::<f64>().ok();
                } else if *code == 20 {
                    cur_y = val.parse::<f64>().ok();
                }
            }
            Some("LINE") => {
                if *code == 10 {
                    cur_x = val.parse::<f64>().ok();
                } else if *code == 20 {
                    cur_y = val.parse::<f64>().ok();
                } else if *code == 11 {
                    flush_vertex_to_block(&mut cur_block, &mut cur_x, &mut cur_y);
                    cur_x = val.parse::<f64>().ok();
                } else if *code == 21 {
                    cur_y = val.parse::<f64>().ok();
                }
            }
            Some("CIRCLE") => {
                if *code == 10 {
                    cur_x = val.parse::<f64>().ok();
                } else if *code == 20 {
                    cur_y = val.parse::<f64>().ok();
                } else if *code == 40 {
                    cur_r = val.parse::<f64>().ok();
                }
            }
            Some("INSERT") => {
                if let Some(pi) = pending_insert.as_mut() {
                    match *code {
                        2 => pi.block_name = Some(val.clone()),
                        10 => pi.x = val.parse::<f64>().unwrap_or(0.0),
                        20 => pi.y = val.parse::<f64>().unwrap_or(0.0),
                        41 => pi.scale_x = val.parse::<f64>().unwrap_or(1.0),
                        42 => pi.scale_y = val.parse::<f64>().unwrap_or(1.0),
                        43 => pi.scale_z = val.parse::<f64>().unwrap_or(1.0),
                        50 => pi.rotation_deg = val.parse::<f64>().unwrap_or(0.0),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    if cur_entity.as_deref() == Some("INSERT") {
        flush_insert(&mut pending_insert, &mut inserts);
    }
    if cur_section.is_some() {
        errors.push("Unclosed SECTION at end of DXF file.".to_string());
    }
    if !has_eof {
        errors.push("Missing terminal EOF marker (0 / EOF).".to_string());
    }
    for req in ["HEADER", "TABLES", "BLOCKS", "ENTITIES"] {
        if !sections.iter().any(|s| s == req) {
            errors.push(format!("Missing required DXF section '{req}'."));
        }
    }
    if acadver.as_deref() != Some("AC1009") {
        warnings.push(format!(
            "Expected $ACADVER=AC1009 (R12 ASCII), found {:?}.",
            acadver
        ));
    }
    if insunits != Some(4) {
        errors.push(format!(
            "Expected metric mm units ($INSUNITS=4), found {:?}.",
            insunits
        ));
    }
    if measurement != Some(1) {
        warnings.push(format!(
            "Expected metric $MEASUREMENT=1, found {:?}.",
            measurement
        ));
    }

    // Verify INSERT -> BLOCK integrity & strict 1:1 scaling.
    let block_map: BTreeMap<&str, &DxfBlockSummary> =
        blocks.iter().map(|b| (b.name.as_str(), b)).collect();
    let mut world_bounds_mm: Option<(f64, f64, f64, f64)> = None;
    for ins in &inserts {
        if !block_names.contains(&ins.block_name) {
            errors.push(format!(
                "INSERT references undefined BLOCK '{}'.",
                ins.block_name
            ));
            continue;
        }
        if (ins.scale_x - 1.0).abs() > 1e-4
            || (ins.scale_y - 1.0).abs() > 1e-4
            || (ins.scale_z - 1.0).abs() > 1e-4
        {
            errors.push(format!(
                "INSERT '{}' has non-unit scale ({:.4}, {:.4}, {:.4}); silent scaling is forbidden.",
                ins.block_name, ins.scale_x, ins.scale_y, ins.scale_z
            ));
        }
        if let Some(b) = block_map.get(ins.block_name.as_str()) {
            if let (Some(mnx), Some(mny), Some(mxx), Some(mxy)) =
                (b.min_x, b.min_y, b.max_x, b.max_y)
            {
                update_bounds(&mut world_bounds_mm, ins.x + mnx, ins.y + mny);
                update_bounds(&mut world_bounds_mm, ins.x + mxx, ins.y + mxy);
            }
        }
    }

    // Verify every used layer is declared in the LAYER table.
    let mut used_layers: Vec<String> = used_layers_set.into_iter().collect();
    used_layers.sort();
    for layer in &used_layers {
        if !declared_layers_set.contains(layer) {
            warnings.push(format!(
                "Layer '{layer}' is referenced by entities but not declared in TABLES/LAYER."
            ));
        }
    }

    if let Some(dialect @ (DxfDialect::Aama | DxfDialect::Astm)) = expected_dialect {
        let req_layers: &[&str] = match dialect {
            DxfDialect::Aama => &["1", "4", "7", "8", "11", "13", "14", "19"],
            DxfDialect::Astm => &["1", "4", "7", "8", "11", "13", "14", "15"],
            DxfDialect::Generic => &[],
        };
        for req_layer in req_layers {
            if !declared_layers_set.contains(*req_layer) {
                warnings.push(format!(
                    "{} profile missing declared layer '{req_layer}'.",
                    dialect.as_str()
                ));
            }
        }
    }

    let valid = errors.is_empty();
    DxfAuditReport {
        valid,
        dialect_checked,
        acadver,
        insunits,
        measurement,
        has_eof,
        sections,
        declared_layers,
        used_layers,
        blocks,
        inserts,
        total_pairs: pairs.len(),
        total_entities,
        polyline_count,
        closed_polyline_count,
        sew_polyline_count,
        line_count,
        circle_count,
        text_count,
        vertex_count,
        world_bounds_mm,
        errors,
        warnings,
        note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::writer::export_draft_dxf;
    use scancad_pattern_core::{
        BoundaryRole, ContourPath, DrillPoint, EvidenceSource, FeatureStatus, GrainLine, Notch,
        NotchKind, PatternPiece, PieceSide, Project, WorldPointMm,
    };

    fn sample_rect_project() -> Project {
        let pts = vec![
            WorldPointMm::new(10.0, 20.0).unwrap(),
            WorldPointMm::new(110.0, 20.0).unwrap(),
            WorldPointMm::new(110.0, 220.0).unwrap(),
            WorldPointMm::new(10.0, 220.0).unwrap(),
        ];
        let mut prj = Project::new("audit_1", "Audit Rect");
        prj.pieces.push(PatternPiece {
            id: "pc1".into(),
            source_id: None,
            transform_id: None,
            name: "FRONT_PANEL".into(),
            style_code: "TST".into(),
            size: "M".into(),
            quantity: 2,
            material: "COTTON".into(),
            side: PieceSide::Left,
            on_fold: false,
            fold_edge_index: None,
            boundary_role: BoundaryRole::Cut,
            raw_contour: pts.clone(),
            cut_boundary: ContourPath::from_polyline(&pts, true),
            sew_boundary: None,
            edge_seam_allowances: Vec::new(),
            holes: Vec::new(),
            internal_lines: Vec::new(),
            notches: vec![Notch {
                id: "n1".into(),
                kind: NotchKind::V,
                edge_index: 0,
                arc_length_mm: 50.0,
                depth_mm: 5.0,
                width_mm: 6.0,
                anchor: WorldPointMm::new(60.0, 20.0).unwrap(),
                inward_normal: (0.0, 1.0),
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }],
            drill_points: vec![DrillPoint {
                id: "d1".into(),
                label: "D1".into(),
                position: WorldPointMm::new(60.0, 120.0).unwrap(),
                diameter_mm: 4.0,
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }],
            grain_line: Some(GrainLine {
                id: "g1".into(),
                start: WorldPointMm::new(60.0, 50.0).unwrap(),
                end: WorldPointMm::new(60.0, 190.0).unwrap(),
                directed: false,
                source: EvidenceSource::Manual,
                status: FeatureStatus::Confirmed,
            }),
            evidence: EvidenceSource::Synthetic,
            provenance_note: "unit test".into(),
            operator_notes: String::new(),
            review_state: FeatureStatus::Confirmed,
        });
        prj
    }

    #[test]
    fn audits_exported_aama_astm_and_generic_dxf_with_exact_bounds() {
        let prj = sample_rect_project();
        for dialect in [DxfDialect::Aama, DxfDialect::Astm, DxfDialect::Generic] {
            let exp = export_draft_dxf(&prj, dialect).expect("export");
            let report = audit_dxf_ascii(&exp.dxf_ascii, Some(dialect));
            assert!(report.valid, "{}: {:?}", dialect.as_str(), report.errors);
            assert!(report.has_eof);
            assert_eq!(report.insunits, Some(4));
            assert_eq!(report.blocks.len(), 1);
            assert_eq!(report.inserts.len(), 1);
            assert_eq!(report.closed_polyline_count, 1);
            assert_eq!(report.circle_count, 1);
            assert_eq!(report.text_count, 1);
            let (mnx, mny, mxx, mxy) = report.world_bounds_mm.expect("world bounds");
            assert!((mnx - 10.0).abs() < 1e-3);
            assert!((mny - 20.0).abs() < 1e-3);
            assert!((mxx - 110.0).abs() < 1e-3);
            assert!((mxy - 220.0).abs() < 1e-3);
            assert!(report.to_json().contains("\"valid\": true"));
        }
    }

    #[test]
    fn rejects_dangling_insert_non_unit_scale_nan_and_missing_eof() {
        let prj = sample_rect_project();
        let exp = export_draft_dxf(&prj, DxfDialect::Aama).expect("export");

        let no_eof = exp.dxf_ascii.replace("0\nEOF\n", "");
        assert!(!audit_dxf_ascii(&no_eof, Some(DxfDialect::Aama)).valid);

        let dangling = exp
            .dxf_ascii
            .replace("2\nFRONT_PANEL\n10\n", "2\nGHOST_BLK\n10\n");
        let r_d = audit_dxf_ascii(&dangling, Some(DxfDialect::Aama));
        assert!(!r_d.valid);
        assert!(r_d.errors.iter().any(|e| e.contains("undefined BLOCK")));

        let scaled = exp.dxf_ascii.replace("41\n1.0000\n", "41\n1.5000\n");
        let r_s = audit_dxf_ascii(&scaled, Some(DxfDialect::Aama));
        assert!(!r_s.valid);
        assert!(r_s.errors.iter().any(|e| e.contains("non-unit scale")));

        let scaled_z = exp.dxf_ascii.replace("43\n1.0000\n", "43\n2.0000\n");
        let r_sz = audit_dxf_ascii(&scaled_z, Some(DxfDialect::Aama));
        assert!(!r_sz.valid);
        assert!(r_sz.errors.iter().any(|e| e.contains("non-unit scale")));

        let nan_dxf = exp.dxf_ascii.replace("100.0000", "NaN");
        let r_n = audit_dxf_ascii(&nan_dxf, Some(DxfDialect::Aama));
        assert!(!r_n.valid);
        assert!(r_n.errors.iter().any(|e| e.contains("Non-finite")));
    }

    #[test]
    fn roundtrips_sew_boundary_and_piece_metadata_in_dxf_audit() {
        let mut prj = sample_rect_project();
        let sew_pts = vec![
            WorldPointMm::new(20.0, 30.0).unwrap(),
            WorldPointMm::new(100.0, 30.0).unwrap(),
            WorldPointMm::new(100.0, 210.0).unwrap(),
            WorldPointMm::new(20.0, 210.0).unwrap(),
        ];
        prj.pieces[0].sew_boundary = Some(ContourPath::from_polyline(&sew_pts, true));
        prj.pieces[0].style_code = "ST-01\nBAD".into();
        prj.pieces[0].size = "XL".into();
        prj.pieces[0].material = "LINEN".into();
        let exp = export_draft_dxf(&prj, DxfDialect::Aama).expect("export");
        assert!(exp.dxf_ascii.contains("STYLE=ST-01_BAD"));
        assert!(exp.dxf_ascii.contains("SIZE=XL"));
        assert!(exp.dxf_ascii.contains("MAT=LINEN"));
        let report = audit_dxf_ascii(&exp.dxf_ascii, Some(DxfDialect::Aama));
        assert!(report.valid, "{:?}", report.errors);
        assert_eq!(report.sew_polyline_count, 1);
        assert_eq!(report.closed_polyline_count, 2);
        assert!(report.to_json().contains("\"sew_polyline_count\": 1"));
    }

    #[test]
    fn rejects_truncated_pair_and_empty_input() {
        assert!(!audit_dxf_ascii("", None).valid);
        assert!(!audit_dxf_ascii("0\nSECTION\n2", None).valid);
    }
}
