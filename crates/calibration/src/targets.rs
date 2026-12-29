//! Configurable printable fiducial / board reference SVG generator.
//! Print at 100% scale and MEASURE actual physical distances with a caliper/ruler before calibrating.

#[derive(Debug, Clone)]
pub struct FiducialBoardConfig {
    pub width_mm: f64,
    pub height_mm: f64,
    pub margin_mm: f64,
    pub marker_size_mm: f64,
    pub title: String,
}

impl FiducialBoardConfig {
    /// Provisional starter default (not hardcoded to any single table).
    pub fn provisional_table_default() -> Self {
        Self {
            width_mm: 600.0,
            height_mm: 400.0,
            margin_mm: 20.0,
            marker_size_mm: 30.0,
            title:
                "scanCAD by Nexvora - Configurable Fiducial Reference Sheet (MEASURE ACTUAL PRINT)"
                    .to_string(),
        }
    }
}

pub fn generate_fiducial_board_svg(cfg: &FiducialBoardConfig) -> String {
    let w = cfg.width_mm;
    let h = cfg.height_mm;
    let m = cfg.margin_mm;
    let s = cfg.marker_size_mm;
    let inner_w = w - 2.0 * m;
    let inner_h = h - 2.0 * m;

    let corners = [
        ("F1_TL", m, m),
        ("F2_TR", w - m - s, m),
        ("F3_BR", w - m - s, h - m - s),
        ("F4_BL", m, h - m - s),
    ];

    let mut svg = String::new();
    svg.push_str(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{h}mm" viewBox="0 0 {w} {h}">"#
    ));
    svg.push('\n');
    svg.push_str(&format!(r#"  <rect x="0" y="0" width="{w}" height="{h}" fill="white" stroke="black" stroke-width="0.5"/>"#));
    svg.push('\n');
    svg.push_str(&format!(
        r#"  <rect x="{m}" y="{m}" width="{inner_w}" height="{inner_h}" fill="none" stroke="black" stroke-width="0.3" stroke-dasharray="4 4"/>"#
    ));
    svg.push('\n');
    for (label, cx, cy) in corners {
        svg.push_str(&format!(
            r#"  <rect x="{cx}" y="{cy}" width="{s}" height="{s}" fill="black"/>"#
        ));
        svg.push('\n');
        let ix = cx + s * 0.25;
        let iy = cy + s * 0.25;
        let isz = s * 0.5;
        svg.push_str(&format!(
            r#"  <rect x="{ix}" y="{iy}" width="{isz}" height="{isz}" fill="white"/>"#
        ));
        svg.push('\n');
        svg.push_str(&format!(
            r#"  <text x="{cx}" y="{}" font-family="monospace" font-size="6" fill="black">{label}</text>"#,
            cy - 2.0
        ));
        svg.push('\n');
    }
    // 100 mm independent scale verification bar
    let bx = (w - 100.0) / 2.0;
    let by = h - m - 8.0;
    svg.push_str(&format!(
        r#"  <line x1="{bx}" y1="{by}" x2="{}" y2="{by}" stroke="black" stroke-width="1"/>"#,
        bx + 100.0
    ));
    svg.push('\n');
    svg.push_str(&format!(
        r#"  <text x="{bx}" y="{}" font-family="monospace" font-size="5" fill="black">100.0 mm check bar (verify with ruler/caliper)</text>"#,
        by - 2.0
    ));
    svg.push('\n');
    svg.push_str(&format!(
        r#"  <text x="{m}" y="{}" font-family="sans-serif" font-size="5" fill="black">{}</text>"#,
        m - 6.0,
        cfg.title
    ));
    svg.push('\n');
    svg.push_str("</svg>\n");
    svg
}
