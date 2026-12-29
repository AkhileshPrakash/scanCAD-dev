use scancad_pattern_core::{SeamAllowanceEdge, WorldPointMm};

use crate::measurement::signed_area_mm2;
use crate::topology::has_self_intersection;

/// Automatic seam allowance offsetting is NEVER inferred or enabled silently.
pub fn explicit_offset_not_enabled() -> Result<(), &'static str> {
    Err("Automatic seam offset is disabled: preserve exact digitized boundary role and never infer unseen seam allowance.")
}

#[derive(Debug, Clone, PartialEq)]
pub struct OffsetResult {
    pub polygon: Vec<WorldPointMm>,
    pub warnings: Vec<String>,
    pub has_self_intersection: bool,
}

/// Computes an explicit outward polygon from a closed boundary using operator-confirmed
/// per-edge seam allowance widths (different widths allowed for neckline, shoulders, sides, hem).
///
/// Safety rules:
/// - Rejects any edge whose `allowance_mm` is negative or non-finite.
/// - Refuses to apply unconfirmed seam allowances unless `allow_unconfirmed` is explicitly true.
/// - Clamps extreme sharp-corner miter spikes to `miter_limit * max_adjacent_allowance`.
/// - Checks output for self-intersections and reports explicit warnings (never drops geometry silently).
pub fn compute_per_edge_offset_polygon(
    contour: &[WorldPointMm],
    edges: &[SeamAllowanceEdge],
    miter_limit: f64,
    allow_unconfirmed: bool,
) -> Result<OffsetResult, String> {
    let n = contour.len();
    if n < 3 {
        return Err("Boundary requires at least 3 vertices for seam allowance offset.".to_string());
    }
    let ccw = signed_area_mm2(contour) >= 0.0;
    let limit = miter_limit.max(1.5);
    let mut warnings = Vec::new();
    let mut offsets = vec![0.0f64; n];

    for entry in edges {
        if entry.edge_index >= n {
            return Err(format!(
                "Seam allowance edge index {} out of bounds (contour has {n} edges).",
                entry.edge_index
            ));
        }
        if let Some(w) = entry.allowance_mm {
            if !w.is_finite() || w < 0.0 {
                return Err(format!(
                    "Invalid seam allowance {w} mm on edge {}.",
                    entry.edge_index
                ));
            }
            if w > 0.0 && !entry.confirmed && !allow_unconfirmed {
                return Err(format!(
                    "Seam allowance on edge {} ({w:.2} mm) is not confirmed by operator.",
                    entry.edge_index
                ));
            }
            offsets[entry.edge_index] = w;
        }
    }

    // Offset line (origin point, unit direction) for each edge.
    let mut lines: Vec<(WorldPointMm, (f64, f64))> = Vec::with_capacity(n);
    for i in 0..n {
        let a = contour[i];
        let b = contour[(i + 1) % n];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let len = dx.hypot(dy);
        if len < 1e-9 {
            return Err(format!(
                "Degenerate edge {i} (< 1e-9 mm) prevents safe offset."
            ));
        }
        let dir = (dx / len, dy / len);
        // Outward normal (right of edge for CCW, left of edge for CW).
        let out_n = if ccw {
            (dir.1, -dir.0)
        } else {
            (-dir.1, dir.0)
        };
        let d = offsets[i];
        lines.push((
            WorldPointMm {
                x: a.x + out_n.0 * d,
                y: a.y + out_n.1 * d,
            },
            dir,
        ));
    }

    let mut result = Vec::with_capacity(n);
    for i in 0..n {
        let prev = (i + n - 1) % n;
        let (p1, d1) = lines[prev];
        let (p2, d2) = lines[i];
        let v = contour[i];
        let denom = d1.0 * d2.1 - d1.1 * d2.0;
        let max_adj = offsets[prev].max(offsets[i]);

        if denom.abs() < 1e-6 {
            // Nearly collinear transition — average midpoint if offsets differ.
            if (offsets[prev] - offsets[i]).abs() > 0.01 {
                warnings.push(format!(
                    "Step transition at vertex {i} ({:.2} mm -> {:.2} mm); review corner manually.",
                    offsets[prev], offsets[i]
                ));
            }
            let out_prev = if ccw { (d1.1, -d1.0) } else { (-d1.1, d1.0) };
            let out_curr = if ccw { (d2.1, -d2.0) } else { (-d2.1, d2.0) };
            result.push(WorldPointMm {
                x: v.x + 0.5 * (out_prev.0 * offsets[prev] + out_curr.0 * offsets[i]),
                y: v.y + 0.5 * (out_prev.1 * offsets[prev] + out_curr.1 * offsets[i]),
            });
            continue;
        }

        let t = ((p2.x - p1.x) * d2.1 - (p2.y - p1.y) * d2.0) / denom;
        let mut ix = p1.x + t * d1.0;
        let mut iy = p1.y + t * d1.1;
        let dist = (ix - v.x).hypot(iy - v.y);
        if max_adj > 0.0 && dist > limit * max_adj {
            // Miter clamp to prevent long sharp-corner spikes.
            let scale = (limit * max_adj) / dist;
            ix = v.x + (ix - v.x) * scale;
            iy = v.y + (iy - v.y) * scale;
            warnings.push(format!(
                "Sharp corner miter clamped at vertex {i} (limit {limit:.1}x)."
            ));
        }
        result.push(WorldPointMm { x: ix, y: iy });
    }

    let self_int = has_self_intersection(&result, true);
    if self_int {
        warnings.push(
            "Offset seam allowance boundary has a self-intersection; adjust allowance or review corner."
                .to_string(),
        );
    }

    Ok(OffsetResult {
        polygon: result,
        warnings,
        has_self_intersection: self_int,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measurement::bounding_box;
    use scancad_pattern_core::EdgeZone;

    #[test]
    fn per_edge_seam_allowance_expands_rect_asymmetrically() {
        let rect = [
            WorldPointMm::new(0.0, 0.0).expect("ok"), // edge 0: hem +20mm
            WorldPointMm::new(100.0, 0.0).expect("ok"), // edge 1: side +10mm
            WorldPointMm::new(100.0, 200.0).expect("ok"), // edge 2: neck +8mm
            WorldPointMm::new(0.0, 200.0).expect("ok"), // edge 3: center fold 0mm
        ];
        let edges = vec![
            SeamAllowanceEdge {
                edge_index: 0,
                zone: EdgeZone::Hem,
                allowance_mm: Some(20.0),
                confirmed: true,
            },
            SeamAllowanceEdge {
                edge_index: 1,
                zone: EdgeZone::Side,
                allowance_mm: Some(10.0),
                confirmed: true,
            },
            SeamAllowanceEdge {
                edge_index: 2,
                zone: EdgeZone::Neckline,
                allowance_mm: Some(8.0),
                confirmed: true,
            },
            SeamAllowanceEdge {
                edge_index: 3,
                zone: EdgeZone::CenterFront,
                allowance_mm: Some(0.0),
                confirmed: true,
            },
        ];
        let res = compute_per_edge_offset_polygon(&rect, &edges, 3.0, false).expect("offset");
        let (min_x, min_y, max_x, max_y) = bounding_box(&res.polygon).expect("bbox");
        assert!((min_x - 0.0).abs() < 1e-6);
        assert!((max_x - 110.0).abs() < 1e-6);
        assert!((min_y + 20.0).abs() < 1e-6);
        assert!((max_y - 208.0).abs() < 1e-6);
        assert!(!res.has_self_intersection);
    }

    #[test]
    fn rejects_unconfirmed_seam_allowance_when_strict() {
        let rect = [
            WorldPointMm::new(0.0, 0.0).expect("ok"),
            WorldPointMm::new(100.0, 0.0).expect("ok"),
            WorldPointMm::new(100.0, 100.0).expect("ok"),
            WorldPointMm::new(0.0, 100.0).expect("ok"),
        ];
        let edges = vec![SeamAllowanceEdge {
            edge_index: 0,
            zone: EdgeZone::Hem,
            allowance_mm: Some(15.0),
            confirmed: false,
        }];
        assert!(compute_per_edge_offset_polygon(&rect, &edges, 3.0, false).is_err());
    }
}
