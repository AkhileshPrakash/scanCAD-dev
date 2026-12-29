//! Pure-Rust zero-dependency PNG preview rasterizer (RGB8, stored zlib deflate blocks).
//! Produces clean pattern preview images with optional scale-grid ticks.

use crate::tessellate::{tessellate_contour_path, DEFAULT_CHORD_TOLERANCE_MM};
use scancad_geometry::bounding_box;
use scancad_pattern_core::{BoundaryRole, FeatureStatus, Project};

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % MOD_ADLER;
        b = (b + a) % MOD_ADLER;
    }
    (b << 16) | a
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut crc_buf = Vec::with_capacity(4 + data.len());
    crc_buf.extend_from_slice(kind);
    crc_buf.extend_from_slice(data);
    out.extend_from_slice(&crc_buf);
    out.extend_from_slice(&crc32(&crc_buf).to_be_bytes());
}

fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut z = Vec::new();
    z.push(0x78);
    z.push(0x01);
    let mut pos = 0;
    while pos < raw.len() {
        let len = (raw.len() - pos).min(65_535);
        let is_final = pos + len == raw.len();
        z.push(if is_final { 0x01 } else { 0x00 });
        let l16 = len as u16;
        z.extend_from_slice(&l16.to_le_bytes());
        z.extend_from_slice(&(!l16).to_le_bytes());
        z.extend_from_slice(&raw[pos..pos + len]);
        pos += len;
    }
    z.extend_from_slice(&adler32(raw).to_be_bytes());
    z
}

fn draw_line(buf: &mut [u8], w: usize, h: usize, p0: (i32, i32), p1: (i32, i32), rgb: [u8; 3]) {
    let (x0, y0) = p0;
    let (x1, y1) = p1;
    let mut x = x0;
    let mut y = y0;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
            let idx = ((y as usize) * w + (x as usize)) * 3;
            buf[idx] = rgb[0];
            buf[idx + 1] = rgb[1];
            buf[idx + 2] = rgb[2];
        }
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// Renders a PNG preview image of all pieces in `project`.
pub fn export_project_png(
    project: &Project,
    width: u32,
    height: u32,
    show_grid: bool,
) -> Result<Vec<u8>, String> {
    if project.pieces.is_empty() {
        return Err("Project contains no pieces to render.".to_string());
    }
    let w = width.clamp(128, 2048) as usize;
    let h = height.clamp(128, 2048) as usize;
    let mut rgb = vec![24u8; w * h * 3]; // neutral dark preview background

    let mut all_pts = Vec::new();
    for p in &project.pieces {
        all_pts.extend(tessellate_contour_path(
            &p.cut_boundary,
            DEFAULT_CHORD_TOLERANCE_MM,
        ));
        if let Some(sew) = &p.sew_boundary {
            all_pts.extend(tessellate_contour_path(sew, DEFAULT_CHORD_TOLERANCE_MM));
        }
    }
    let (min_x, min_y, max_x, max_y) =
        bounding_box(&all_pts).ok_or_else(|| "Pattern geometry is empty.".to_string())?;
    let pad = 24.0;
    let span_x = (max_x - min_x).max(1.0);
    let span_y = (max_y - min_y).max(1.0);
    let scale = ((w as f64 - 2.0 * pad) / span_x).min((h as f64 - 2.0 * pad) / span_y);

    if show_grid {
        let step = 50usize;
        for gx in (0..w).step_by(step) {
            draw_line(
                &mut rgb,
                w,
                h,
                (gx as i32, 0),
                (gx as i32, (h - 1) as i32),
                [38, 42, 50],
            );
        }
        for gy in (0..h).step_by(step) {
            draw_line(
                &mut rgb,
                w,
                h,
                (0, gy as i32),
                ((w - 1) as i32, gy as i32),
                [38, 42, 50],
            );
        }
    }

    let to_px = |wx: f64, wy: f64| -> (i32, i32) {
        let px = pad + (wx - min_x) * scale;
        let py = (h as f64 - pad) - (wy - min_y) * scale;
        (px.round() as i32, py.round() as i32)
    };

    for piece in &project.pieces {
        let verts = tessellate_contour_path(&piece.cut_boundary, DEFAULT_CHORD_TOLERANCE_MM);
        if verts.len() >= 2 {
            let count = if piece.cut_boundary.closed {
                verts.len()
            } else {
                verts.len() - 1
            };
            for i in 0..count {
                let (x0, y0) = to_px(verts[i].x, verts[i].y);
                let (x1, y1) = to_px(
                    verts[(i + 1) % verts.len()].x,
                    verts[(i + 1) % verts.len()].y,
                );
                draw_line(&mut rgb, w, h, (x0, y0), (x1, y1), [56, 232, 180]);
            }
        }
        if piece.boundary_role != BoundaryRole::Sew {
            if let Some(sew) = &piece.sew_boundary {
                let sv = tessellate_contour_path(sew, DEFAULT_CHORD_TOLERANCE_MM);
                if sv.len() >= 2 {
                    let count = if sew.closed { sv.len() } else { sv.len() - 1 };
                    for i in 0..count {
                        let (x0, y0) = to_px(sv[i].x, sv[i].y);
                        let (x1, y1) = to_px(sv[(i + 1) % sv.len()].x, sv[(i + 1) % sv.len()].y);
                        draw_line(&mut rgb, w, h, (x0, y0), (x1, y1), [255, 110, 96]);
                    }
                }
            }
        }
        for hole in &piece.holes {
            let hv = tessellate_contour_path(hole, DEFAULT_CHORD_TOLERANCE_MM);
            if hv.len() >= 2 {
                let count = if hole.closed { hv.len() } else { hv.len() - 1 };
                for i in 0..count {
                    let (x0, y0) = to_px(hv[i].x, hv[i].y);
                    let (x1, y1) = to_px(hv[(i + 1) % hv.len()].x, hv[(i + 1) % hv.len()].y);
                    draw_line(&mut rgb, w, h, (x0, y0), (x1, y1), [110, 192, 255]);
                }
            }
        }
        for il in piece
            .internal_lines
            .iter()
            .filter(|l| l.status != FeatureStatus::Rejected)
        {
            let iv = tessellate_contour_path(&il.path, DEFAULT_CHORD_TOLERANCE_MM);
            if iv.len() >= 2 {
                let count = if il.path.closed {
                    iv.len()
                } else {
                    iv.len() - 1
                };
                for i in 0..count {
                    let (x0, y0) = to_px(iv[i].x, iv[i].y);
                    let (x1, y1) = to_px(iv[(i + 1) % iv.len()].x, iv[(i + 1) % iv.len()].y);
                    draw_line(&mut rgb, w, h, (x0, y0), (x1, y1), [120, 170, 255]);
                }
            }
        }
        for notch in piece
            .notches
            .iter()
            .filter(|n| n.status != FeatureStatus::Rejected)
        {
            let (x0, y0) = to_px(notch.anchor.x, notch.anchor.y);
            let (x1, y1) = to_px(
                notch.anchor.x + notch.inward_normal.0 * notch.depth_mm,
                notch.anchor.y + notch.inward_normal.1 * notch.depth_mm,
            );
            draw_line(&mut rgb, w, h, (x0, y0), (x1, y1), [255, 214, 70]);
        }
        for drill in piece
            .drill_points
            .iter()
            .filter(|d| d.status != FeatureStatus::Rejected)
        {
            let r_mm = (drill.diameter_mm * 0.5).max(0.5);
            let segs = 12usize;
            for i in 0..segs {
                let a0 = 2.0 * std::f64::consts::PI * (i as f64) / (segs as f64);
                let a1 = 2.0 * std::f64::consts::PI * ((i + 1) as f64) / (segs as f64);
                let p0 = to_px(
                    drill.position.x + r_mm * a0.cos(),
                    drill.position.y + r_mm * a0.sin(),
                );
                let p1 = to_px(
                    drill.position.x + r_mm * a1.cos(),
                    drill.position.y + r_mm * a1.sin(),
                );
                draw_line(&mut rgb, w, h, p0, p1, [255, 190, 90]);
            }
        }
        if let Some(g) = &piece.grain_line {
            if g.status != FeatureStatus::Rejected {
                let (x0, y0) = to_px(g.start.x, g.start.y);
                let (x1, y1) = to_px(g.end.x, g.end.y);
                draw_line(&mut rgb, w, h, (x0, y0), (x1, y1), [230, 152, 255]);
            }
        }
    }

    let mut raw = Vec::with_capacity(h * (1 + w * 3));
    for y in 0..h {
        raw.push(0); // filter type None
        let start = y * w * 3;
        raw.extend_from_slice(&rgb[start..start + w * 3]);
    }

    let mut png = Vec::new();
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(2); // RGB color
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    write_chunk(&mut png, b"IHDR", &ihdr);
    write_chunk(&mut png, b"IDAT", &zlib_stored(&raw));
    write_chunk(&mut png, b"IEND", &[]);
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;
    use scancad_pattern_core::{
        ContourPath, EvidenceSource, GrainLine, PatternPiece, PieceSide, WorldPointMm,
    };

    #[test]
    fn png_renders_sew_boundary_and_omits_rejected_grainline() {
        let cut = [
            WorldPointMm { x: 0.0, y: 0.0 },
            WorldPointMm { x: 100.0, y: 0.0 },
            WorldPointMm { x: 100.0, y: 100.0 },
            WorldPointMm { x: 0.0, y: 100.0 },
        ];
        let sew = [
            WorldPointMm { x: 10.0, y: 10.0 },
            WorldPointMm { x: 90.0, y: 10.0 },
            WorldPointMm { x: 90.0, y: 90.0 },
            WorldPointMm { x: 10.0, y: 90.0 },
        ];
        let mut p = Project::new("png_1", "PNG Parity");
        p.pieces.push(PatternPiece {
            id: "p1".into(),
            source_id: None,
            transform_id: None,
            name: "PANEL".into(),
            style_code: String::new(),
            size: "M".into(),
            quantity: 1,
            material: String::new(),
            side: PieceSide::Unspecified,
            on_fold: false,
            fold_edge_index: None,
            boundary_role: BoundaryRole::Cut,
            raw_contour: cut.to_vec(),
            cut_boundary: ContourPath::from_polyline(&cut, true),
            sew_boundary: Some(ContourPath::from_polyline(&sew, true)),
            edge_seam_allowances: Vec::new(),
            holes: Vec::new(),
            internal_lines: Vec::new(),
            notches: Vec::new(),
            drill_points: Vec::new(),
            grain_line: Some(GrainLine {
                id: "g_rej".into(),
                start: WorldPointMm { x: 50.0, y: 10.0 },
                end: WorldPointMm { x: 50.0, y: 90.0 },
                directed: false,
                source: EvidenceSource::Automatic,
                status: FeatureStatus::Rejected,
            }),
            evidence: EvidenceSource::Synthetic,
            provenance_note: String::new(),
            operator_notes: String::new(),
            review_state: FeatureStatus::Proposed,
        });
        let png = export_project_png(&p, 200, 200, false).expect("png");
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        // Verify sew color [255, 110, 96] appears and rejected grain color [230, 152, 255] does not.
        assert!(png.windows(3).any(|w| w == [255, 110, 96]));
        assert!(!png.windows(3).any(|w| w == [230, 152, 255]));
    }
}
