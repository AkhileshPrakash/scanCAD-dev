//! Pure-Rust connected-components labeling, nested hole detection, Moore-neighbor boundary
//! tracing, border-clipping checks, minimum-area filtering, and overlap rejection.
//!
//! Uses `u32` label maps and bounding-box-scoped hole extraction (no full-frame `inv_mask` or
//! full-frame `bg_labels` allocations), cutting peak RAM at 12 MP from ~272 MiB to <100 MiB
//! while keeping output deterministic, `#![forbid(unsafe_code)]`, and fully offline.

use scancad_pattern_core::units::PixelPoint;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContourRejectReason {
    TouchesBorder,
    OverlappingPieces,
    BelowAreaThreshold,
    DegenerateContour,
    OpenCvFeatureDisabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelBounds {
    pub min_x: usize,
    pub min_y: usize,
    pub max_x: usize,
    pub max_y: usize,
}

impl PixelBounds {
    pub fn width(&self) -> usize {
        self.max_x.saturating_sub(self.min_x) + 1
    }

    pub fn height(&self) -> usize {
        self.max_y.saturating_sub(self.min_y) + 1
    }

    pub fn area(&self) -> usize {
        self.width().saturating_mul(self.height())
    }

    pub fn intersects(&self, other: &Self, margin_px: usize) -> bool {
        let x_overlap = self.min_x <= other.max_x.saturating_add(margin_px)
            && other.min_x <= self.max_x.saturating_add(margin_px);
        let y_overlap = self.min_y <= other.max_y.saturating_add(margin_px)
            && other.min_y <= self.max_y.saturating_add(margin_px);
        x_overlap && y_overlap
    }

    pub fn touches_image_border(
        &self,
        img_width: usize,
        img_height: usize,
        margin_px: usize,
    ) -> bool {
        self.min_x <= margin_px
            || self.min_y <= margin_px
            || self.max_x + margin_px + 1 >= img_width
            || self.max_y + margin_px + 1 >= img_height
    }
}

/// Extracted inner hole inside a piece silhouette.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedHole {
    pub area_px: usize,
    pub bounds: PixelBounds,
    pub centroid: PixelPoint,
    pub contour: Vec<PixelPoint>,
}

/// Validated or rejected candidate piece extracted from a binary foreground mask.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedPieceCandidate {
    pub label_id: usize,
    pub area_px: usize,
    pub bounds: PixelBounds,
    pub centroid: PixelPoint,
    pub outer_contour: Vec<PixelPoint>,
    pub holes: Vec<ExtractedHole>,
    pub reject_reasons: Vec<ContourRejectReason>,
}

/// Tuning parameters for pure-Rust component extraction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtractionConfig {
    pub min_piece_area_px: usize,
    pub min_hole_area_px: usize,
    pub border_margin_px: usize,
    pub overlap_margin_px: usize,
}

impl Default for ExtractionConfig {
    fn default() -> Self {
        Self {
            min_piece_area_px: 120,
            min_hole_area_px: 12,
            border_margin_px: 1,
            overlap_margin_px: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtractionSummary {
    pub candidates: Vec<ExtractedPieceCandidate>,
    pub rejected_noise_count: usize,
    pub overlapping_pairs: Vec<(usize, usize)>,
}

struct UnionFind {
    parent: Vec<u32>,
    rank: Vec<u8>,
}

impl UnionFind {
    fn new(count: usize) -> Self {
        Self {
            parent: (0..count as u32).collect(),
            rank: vec![0; count],
        }
    }

    fn make_set(&mut self) -> u32 {
        let id = self.parent.len() as u32;
        self.parent.push(id);
        self.rank.push(0);
        id
    }

    fn find(&mut self, mut x: u32) -> u32 {
        while self.parent[x as usize] != x {
            let p = self.parent[x as usize];
            self.parent[x as usize] = self.parent[p as usize];
            x = p;
        }
        x
    }

    fn union(&mut self, a: u32, b: u32) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra == rb {
            return;
        }
        if self.rank[ra as usize] < self.rank[rb as usize] {
            self.parent[ra as usize] = rb;
        } else if self.rank[ra as usize] > self.rank[rb as usize] {
            self.parent[rb as usize] = ra;
        } else {
            self.parent[rb as usize] = ra;
            self.rank[ra as usize] = self.rank[ra as usize].saturating_add(1);
        }
    }
}

/// 4-connected two-pass union-find component labeling using compact `u32` labels.
/// Background pixels receive label `0`; foreground components receive labels `1..=K`.
pub fn label_connected_components_u32(
    mask: &[bool],
    width: usize,
    height: usize,
) -> (Vec<u32>, usize) {
    let total = width.saturating_mul(height);
    if width == 0 || height == 0 || mask.len() != total {
        return (Vec::new(), 0);
    }

    let mut labels = vec![0u32; total];
    let mut uf = UnionFind::new(1); // 0 reserved for background

    for y in 0..height {
        let row_off = y * width;
        for x in 0..width {
            let idx = row_off + x;
            if !mask[idx] {
                continue;
            }
            let left = if x > 0 { labels[idx - 1] } else { 0 };
            let up = if y > 0 { labels[idx - width] } else { 0 };

            match (left != 0, up != 0) {
                (false, false) => {
                    labels[idx] = uf.make_set();
                }
                (true, false) => labels[idx] = left,
                (false, true) => labels[idx] = up,
                (true, true) => {
                    let chosen = left.min(up);
                    labels[idx] = chosen;
                    if left != up {
                        uf.union(left, up);
                    }
                }
            }
        }
    }

    let mut remap = vec![0u32; uf.parent.len()];
    let mut next_id = 1u32;
    for l in labels.iter_mut() {
        if *l == 0 {
            continue;
        }
        let root = uf.find(*l) as usize;
        if remap[root] == 0 {
            remap[root] = next_id;
            next_id += 1;
        }
        *l = remap[root];
    }

    (labels, (next_id - 1) as usize)
}

/// Public compatibility wrapper returning `usize` labels.
pub fn label_connected_components(
    mask: &[bool],
    width: usize,
    height: usize,
) -> (Vec<usize>, usize) {
    let (labels_u32, count) = label_connected_components_u32(mask, width, height);
    (labels_u32.into_iter().map(|v| v as usize).collect(), count)
}

fn trace_moore_contour_u32(
    labels: &[u32],
    width: usize,
    height: usize,
    target_label: u32,
    bounds: PixelBounds,
) -> Vec<PixelPoint> {
    if width == 0 || height == 0 || labels.len() != width * height || target_label == 0 {
        return Vec::new();
    }

    let mut start: Option<(usize, usize)> = None;
    'search: for y in bounds.min_y..=bounds.max_y.min(height - 1) {
        for x in bounds.min_x..=bounds.max_x.min(width - 1) {
            if labels[y * width + x] == target_label {
                start = Some((x, y));
                break 'search;
            }
        }
    }
    let Some((sx, sy)) = start else {
        return Vec::new();
    };

    const DIRS: [(isize, isize); 8] = [
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
    ];

    let is_target = |x: isize, y: isize| -> bool {
        if x < 0 || y < 0 || x >= width as isize || y >= height as isize {
            return false;
        }
        labels[(y as usize) * width + (x as usize)] == target_label
    };

    let mut contour = vec![PixelPoint {
        x: sx as f64 + 0.5,
        y: sy as f64 + 0.5,
    }];

    let mut cx = sx as isize;
    let mut cy = sy as isize;
    let mut backtrack_dir = 0usize;
    let max_steps = (width + height)
        .saturating_mul(32)
        .max(256)
        .min(width.saturating_mul(height).saturating_mul(4).max(256));

    for _ in 0..max_steps {
        let mut found = None;
        for step in 0..8 {
            let dir = (backtrack_dir + 1 + step) % 8;
            let nx = cx + DIRS[dir].0;
            let ny = cy + DIRS[dir].1;
            if is_target(nx, ny) {
                found = Some((nx, ny, dir));
                break;
            }
        }

        let Some((nx, ny, entered_dir)) = found else {
            break;
        };

        if nx == sx as isize && ny == sy as isize && contour.len() >= 2 {
            break;
        }

        contour.push(PixelPoint {
            x: nx as f64 + 0.5,
            y: ny as f64 + 0.5,
        });

        backtrack_dir = (entered_dir + 4) % 8;
        cx = nx;
        cy = ny;
    }

    contour
}

/// Traces a single closed outer boundary of `target_label` in `labels` using Moore-neighbor
/// tracing starting from the top-leftmost pixel belonging to the component.
pub fn trace_moore_contour(
    labels: &[usize],
    width: usize,
    height: usize,
    target_label: usize,
    bounds: PixelBounds,
) -> Vec<PixelPoint> {
    let l32: Vec<u32> = labels.iter().map(|&v| v as u32).collect();
    trace_moore_contour_u32(&l32, width, height, target_label as u32, bounds)
}

/// Removes collinear intermediate pixels to keep contours compact while preserving all corners.
pub fn compress_collinear_pixels(points: &[PixelPoint]) -> Vec<PixelPoint> {
    if points.len() <= 3 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(points.len());
    let n = points.len();
    for i in 0..n {
        let prev = points[(i + n - 1) % n];
        let curr = points[i];
        let next = points[(i + 1) % n];
        let cross = (curr.x - prev.x) * (next.y - curr.y) - (curr.y - prev.y) * (next.x - curr.x);
        if cross.abs() > 1e-6 {
            out.push(curr);
        }
    }
    if out.len() >= 3 {
        out
    } else {
        points.to_vec()
    }
}

/// Extracts enclosed interior holes for one foreground component strictly inside its bounding
/// box (avoiding full-frame inverted mask and background label allocations).
fn extract_holes_in_bbox(
    fg_labels: &[u32],
    img_width: usize,
    target_fg: u32,
    b: PixelBounds,
    min_hole_area_px: usize,
) -> Vec<ExtractedHole> {
    let bw = b.width();
    let bh = b.height();
    if bw < 3 || bh < 3 {
        return Vec::new();
    }

    let total = bw * bh;
    let mut local_labels = vec![0u32; total];
    let mut uf = UnionFind::new(1);

    for ly in 0..bh {
        let gy = b.min_y + ly;
        let row_g = gy * img_width + b.min_x;
        let row_l = ly * bw;
        for lx in 0..bw {
            // Only non-target pixels inside the bbox can belong to holes or bbox exterior.
            if fg_labels[row_g + lx] == target_fg {
                continue;
            }
            let idx = row_l + lx;
            let left = if lx > 0 { local_labels[idx - 1] } else { 0 };
            let up = if ly > 0 { local_labels[idx - bw] } else { 0 };
            match (left != 0, up != 0) {
                (false, false) => local_labels[idx] = uf.make_set(),
                (true, false) => local_labels[idx] = left,
                (false, true) => local_labels[idx] = up,
                (true, true) => {
                    let chosen = left.min(up);
                    local_labels[idx] = chosen;
                    if left != up {
                        uf.union(left, up);
                    }
                }
            }
        }
    }

    let mut remap = vec![0u32; uf.parent.len()];
    let mut next_id = 1u32;
    for l in local_labels.iter_mut() {
        if *l == 0 {
            continue;
        }
        let root = uf.find(*l) as usize;
        if remap[root] == 0 {
            remap[root] = next_id;
            next_id += 1;
        }
        *l = remap[root];
    }
    let bg_count = (next_id - 1) as usize;
    if bg_count == 0 {
        return Vec::new();
    }

    let mut touches_bbox_border = vec![false; bg_count + 1];
    let mut mixed_parent = vec![false; bg_count + 1];
    let mut areas = vec![0usize; bg_count + 1];
    let mut sum_x = vec![0f64; bg_count + 1];
    let mut sum_y = vec![0f64; bg_count + 1];
    let mut hbounds: Vec<Option<PixelBounds>> = vec![None; bg_count + 1];

    for ly in 0..bh {
        let gy = b.min_y + ly;
        let row_g = gy * img_width + b.min_x;
        let row_l = ly * bw;
        for lx in 0..bw {
            let bl = local_labels[row_l + lx] as usize;
            if bl == 0 {
                continue;
            }
            if lx == 0 || ly == 0 || lx + 1 == bw || ly + 1 == bh {
                touches_bbox_border[bl] = true;
            }
            // Reject voids occupied by another foreground piece (nested unrelated piece).
            let gf = fg_labels[row_g + lx];
            if gf != 0 && gf != target_fg {
                mixed_parent[bl] = true;
            }
            areas[bl] += 1;
            sum_x[bl] += (b.min_x + lx) as f64 + 0.5;
            sum_y[bl] += gy as f64 + 0.5;
            hbounds[bl] = Some(match hbounds[bl] {
                Some(hb) => PixelBounds {
                    min_x: hb.min_x.min(lx),
                    min_y: hb.min_y.min(ly),
                    max_x: hb.max_x.max(lx),
                    max_y: hb.max_y.max(ly),
                },
                None => PixelBounds {
                    min_x: lx,
                    min_y: ly,
                    max_x: lx,
                    max_y: ly,
                },
            });
        }
    }

    let mut holes = Vec::new();
    for bl in 1..=bg_count {
        if touches_bbox_border[bl] || mixed_parent[bl] || areas[bl] < min_hole_area_px {
            continue;
        }
        let Some(lb) = hbounds[bl] else {
            continue;
        };
        let raw_hole = trace_moore_contour_u32(&local_labels, bw, bh, bl as u32, lb);
        let mut contour = compress_collinear_pixels(&raw_hole);
        for pt in &mut contour {
            pt.x += b.min_x as f64;
            pt.y += b.min_y as f64;
        }
        holes.push(ExtractedHole {
            area_px: areas[bl],
            bounds: PixelBounds {
                min_x: lb.min_x + b.min_x,
                min_y: lb.min_y + b.min_y,
                max_x: lb.max_x + b.min_x,
                max_y: lb.max_y + b.min_y,
            },
            centroid: PixelPoint {
                x: sum_x[bl] / areas[bl] as f64,
                y: sum_y[bl] / areas[bl] as f64,
            },
            contour,
        });
    }
    holes
}

/// Extracts foreground piece candidates, nested interior holes, border-clip flags, and
/// bounding-box overlap flags from a binary mask.
pub fn extract_piece_candidates(
    mask: &[bool],
    width: usize,
    height: usize,
    config: &ExtractionConfig,
) -> ExtractionSummary {
    let total = width.saturating_mul(height);
    if width == 0 || height == 0 || mask.len() != total {
        return ExtractionSummary {
            candidates: Vec::new(),
            rejected_noise_count: 0,
            overlapping_pairs: Vec::new(),
        };
    }

    let (fg_labels, fg_count) = label_connected_components_u32(mask, width, height);
    if fg_count == 0 {
        return ExtractionSummary {
            candidates: Vec::new(),
            rejected_noise_count: 0,
            overlapping_pairs: Vec::new(),
        };
    }

    let mut areas = vec![0usize; fg_count + 1];
    let mut sum_x = vec![0f64; fg_count + 1];
    let mut sum_y = vec![0f64; fg_count + 1];
    let mut bounds: Vec<Option<PixelBounds>> = vec![None; fg_count + 1];

    for y in 0..height {
        let row_off = y * width;
        for x in 0..width {
            let lbl = fg_labels[row_off + x] as usize;
            if lbl == 0 {
                continue;
            }
            areas[lbl] += 1;
            sum_x[lbl] += x as f64 + 0.5;
            sum_y[lbl] += y as f64 + 0.5;
            bounds[lbl] = Some(match bounds[lbl] {
                Some(b) => PixelBounds {
                    min_x: b.min_x.min(x),
                    min_y: b.min_y.min(y),
                    max_x: b.max_x.max(x),
                    max_y: b.max_y.max(y),
                },
                None => PixelBounds {
                    min_x: x,
                    min_y: y,
                    max_x: x,
                    max_y: y,
                },
            });
        }
    }

    let mut candidates = Vec::new();
    let mut rejected_noise_count = 0usize;

    for lbl in 1..=fg_count {
        let area = areas[lbl];
        if area < config.min_piece_area_px {
            rejected_noise_count += 1;
            continue;
        }
        let Some(b) = bounds[lbl] else {
            continue;
        };
        let raw_contour = trace_moore_contour_u32(&fg_labels, width, height, lbl as u32, b);
        let outer_contour = compress_collinear_pixels(&raw_contour);
        let holes =
            extract_holes_in_bbox(&fg_labels, width, lbl as u32, b, config.min_hole_area_px);
        let mut reject_reasons = Vec::new();

        if b.touches_image_border(width, height, config.border_margin_px) {
            reject_reasons.push(ContourRejectReason::TouchesBorder);
        }
        if outer_contour.len() < 3 {
            reject_reasons.push(ContourRejectReason::DegenerateContour);
        }

        candidates.push(ExtractedPieceCandidate {
            label_id: lbl,
            area_px: area,
            bounds: b,
            centroid: PixelPoint {
                x: sum_x[lbl] / area as f64,
                y: sum_y[lbl] / area as f64,
            },
            outer_contour,
            holes,
            reject_reasons,
        });
    }

    let mut overlapping_pairs = Vec::new();
    let n = candidates.len();
    for i in 0..n {
        for j in (i + 1)..n {
            if candidates[i]
                .bounds
                .intersects(&candidates[j].bounds, config.overlap_margin_px)
            {
                overlapping_pairs.push((candidates[i].label_id, candidates[j].label_id));
                if !candidates[i]
                    .reject_reasons
                    .contains(&ContourRejectReason::OverlappingPieces)
                {
                    candidates[i]
                        .reject_reasons
                        .push(ContourRejectReason::OverlappingPieces);
                }
                if !candidates[j]
                    .reject_reasons
                    .contains(&ContourRejectReason::OverlappingPieces)
                {
                    candidates[j]
                        .reject_reasons
                        .push(ContourRejectReason::OverlappingPieces);
                }
            }
        }
    }

    candidates.sort_by(|a, b| {
        a.bounds
            .min_y
            .cmp(&b.bounds.min_y)
            .then_with(|| a.bounds.min_x.cmp(&b.bounds.min_x))
    });

    ExtractionSummary {
        candidates,
        rejected_noise_count,
        overlapping_pairs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_two_pieces_with_hole_and_filters_noise() {
        let w = 64usize;
        let h = 48usize;
        let mut mask = vec![false; w * h];

        for y in 6..26 {
            for x in 6..26 {
                let in_hole = (13..18).contains(&x) && (13..18).contains(&y);
                if !in_hole {
                    mask[y * w + x] = true;
                }
            }
        }
        for y in 10..30 {
            for x in 38..56 {
                mask[y * w + x] = true;
            }
        }
        mask[40 * w + 10] = true;
        mask[40 * w + 11] = true;
        mask[41 * w + 10] = true;
        mask[41 * w + 11] = true;

        let summary = extract_piece_candidates(
            &mask,
            w,
            h,
            &ExtractionConfig {
                min_piece_area_px: 100,
                min_hole_area_px: 10,
                border_margin_px: 1,
                overlap_margin_px: 0,
            },
        );
        assert_eq!(summary.candidates.len(), 2);
        assert_eq!(summary.rejected_noise_count, 1);
        assert!(summary.overlapping_pairs.is_empty());
        assert_eq!(summary.candidates[0].holes.len(), 1);
        assert_eq!(summary.candidates[0].holes[0].area_px, 25);
        assert!(summary.candidates[0].reject_reasons.is_empty());
        assert!(summary.candidates[1].outer_contour.len() >= 4);
    }

    #[test]
    fn flags_border_clipping_and_bbox_overlap() {
        let w = 40usize;
        let h = 40usize;
        let mut mask = vec![false; w * h];

        for y in 4..20 {
            for x in 0..14 {
                mask[y * w + x] = true;
            }
        }
        for y in 12..28 {
            for x in 15..28 {
                mask[y * w + x] = true;
            }
        }

        let summary = extract_piece_candidates(
            &mask,
            w,
            h,
            &ExtractionConfig {
                min_piece_area_px: 50,
                min_hole_area_px: 10,
                border_margin_px: 1,
                overlap_margin_px: 2,
            },
        );
        assert_eq!(summary.candidates.len(), 2);
        assert!(summary.candidates[0]
            .reject_reasons
            .contains(&ContourRejectReason::TouchesBorder));
        assert_eq!(summary.overlapping_pairs.len(), 1);
    }
}
