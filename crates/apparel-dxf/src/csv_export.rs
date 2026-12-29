//! RFC-4180 CSV exporter for pattern measurements, piece metadata, and QC status.

use scancad_geometry::{bounding_box, perimeter_mm, signed_area_mm2};
use scancad_pattern_core::{classify_export_label, validate_project, Project};

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn export_project_csv(project: &Project) -> String {
    let findings = validate_project(project);
    let label = classify_export_label(project, &findings);
    let mut out = String::new();
    out.push_str("project_id,export_label,piece_id,piece_name,style_code,size,side,quantity,material,on_fold,boundary_role,width_mm,height_mm,perimeter_mm,area_mm2,notches,drills,internal_lines,sa_edges,review_state\n");
    for p in &project.pieces {
        let verts = p.cut_boundary.vertices();
        let (w, h) = bounding_box(&verts)
            .map(|(minx, miny, maxx, maxy)| (maxx - minx, maxy - miny))
            .unwrap_or((0.0, 0.0));
        let perim = perimeter_mm(&verts, p.cut_boundary.closed);
        let area = signed_area_mm2(&verts).abs();
        out.push_str(&format!(
            "{},{},{},{},{},{},{:?},{},{},{},{:?},{:.3},{:.3},{:.3},{:.2},{},{},{},{},{:?}\n",
            csv_escape(&project.project_id),
            label.as_str(),
            csv_escape(&p.id),
            csv_escape(&p.name),
            csv_escape(&p.style_code),
            csv_escape(&p.size),
            p.side,
            p.quantity,
            csv_escape(&p.material),
            p.on_fold,
            p.boundary_role,
            w,
            h,
            perim,
            area,
            p.notches.len(),
            p.drill_points.len(),
            p.internal_lines.len(),
            p.edge_seam_allowances.len(),
            p.review_state
        ));
    }
    out
}
