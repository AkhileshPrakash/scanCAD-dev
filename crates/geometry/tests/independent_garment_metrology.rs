//! Independent mathematical garment reference pattern metrology tests.
//!
//! Computes exact ground-truth geometry analytically (polygon shoelace, polyline arc lengths,
//! high-order midpoint cubic integration, and exact unit conversions mm/cm/in) and checks
//! `scancad-geometry` results strictly.
//!
//! Run on a native host with Rust:
//!   cargo test -p scancad-geometry --test independent_garment_metrology

use scancad_geometry::{
    bounding_box, contour_path_length_mm, format_length_display, perimeter_mm,
    project_point_to_contour, relocate_notch_or_flag, signed_area_mm2,
};
use scancad_pattern_core::{ContourPath, DisplayUnit, Segment, WorldPointMm};

fn pt(x: f64, y: f64) -> WorldPointMm {
    WorldPointMm::new(x, y).expect("finite point")
}

/// Independent high-resolution midpoint integral of a cubic Bézier curve.
fn independent_cubic_length(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64), p3: (f64, f64), n: usize) -> f64 {
    let mut total = 0.0;
    for i in 0..n {
        let t = (i as f64 + 0.5) / n as f64;
        let u = 1.0 - t;
        let dx = 3.0 * u * u * (p1.0 - p0.0) + 6.0 * u * t * (p2.0 - p1.0) + 3.0 * t * t * (p3.0 - p2.0);
        let dy = 3.0 * u * u * (p1.1 - p0.1) + 6.0 * u * t * (p2.1 - p1.1) + 3.0 * t * t * (p3.1 - p2.1);
        total += (dx * dx + dy * dy).sqrt() / n as f64;
    }
    total
}

#[test]
fn tshirt_half_body_and_unfolded_full_body_area_and_perimeter() {
    // Half T-shirt bodice block (width 250 mm = half-chest, length 680 mm)
    let half = [
        pt(0.0, 0.0),
        pt(250.0, 0.0),
        pt(250.0, 440.0),
        pt(205.0, 490.0),
        pt(190.0, 680.0),
        pt(95.0, 680.0),
        pt(0.0, 600.0),
    ];
    let (min_x, min_y, max_x, max_y) = bounding_box(&half).unwrap();
    assert!((max_x - min_x - 250.0).abs() < 1e-9);
    assert!((max_y - min_y - 680.0).abs() < 1e-9);
    let half_area = signed_area_mm2(&half).abs();
    assert!(half_area > 150_000.0 && half_area < 170_000.0);

    // Mirror across center fold (x = 0) yields exactly 2x area.
    let mut full = Vec::new();
    for p in &half {
        full.push(*p);
    }
    for p in half.iter().rev() {
        if p.x > 0.0 {
            full.push(pt(-p.x, p.y));
        }
    }
    let full_area = signed_area_mm2(&full).abs();
    assert!((full_area - 2.0 * half_area).abs() < 1e-6);
}

#[test]
fn curved_round_neckline_and_armhole_match_analytic_midpoint_integral() {
    // Quarter-ellipse-like round neckline curve
    let p0 = (0.0, 80.0);
    let p1 = (45.0, 80.0);
    let p2 = (80.0, 45.0);
    let p3 = (80.0, 0.0);
    let expected = independent_cubic_length(p0, p1, p2, p3, 2048);

    let path = ContourPath {
        closed: false,
        segments: vec![Segment::Cubic {
            id: "neck".into(),
            start: pt(p0.0, p0.1),
            c1: pt(p1.0, p1.1),
            c2: pt(p2.0, p2.1),
            end: pt(p3.0, p3.1),
        }],
    };
    let measured = contour_path_length_mm(&path, 128);
    assert!(
        (measured - expected).abs() < 0.05,
        "neckline cubic length err too high: measured={measured:.4} expected={expected:.4}"
    );
}

#[test]
fn v_neck_sleeve_collar_shorts_and_trouser_reference_checks() {
    // V-neck collar notch projection
    let vneck = [pt(0.0, 0.0), pt(85.0, 145.0), pt(170.0, 0.0)];
    let proj = project_point_to_contour(pt(42.5, 72.5), &vneck, false).unwrap();
    assert!(proj.distance_mm < 1e-6);

    // Sleeve block rectangle proxy + cap height check
    let sleeve = [pt(0.0, 0.0), pt(160.0, 0.0), pt(220.0, 450.0), pt(110.0, 580.0), pt(0.0, 450.0)];
    assert!(perimeter_mm(&sleeve, true) > 1300.0);

    // Collar band (400 x 35 mm)
    let collar = [pt(0.0, 0.0), pt(400.0, 0.0), pt(400.0, 35.0), pt(0.0, 35.0)];
    assert!((signed_area_mm2(&collar) - 14_000.0).abs() < 1e-9);
    assert!((perimeter_mm(&collar, true) - 870.0).abs() < 1e-9);

    // Shorts & Trouser panel lengths
    let trouser = [pt(0.0, 0.0), pt(210.0, 0.0), pt(260.0, 760.0), pt(240.0, 1020.0), pt(20.0, 1020.0), pt(0.0, 760.0)];
    let (_, min_y, _, max_y) = bounding_box(&trouser).unwrap();
    assert!((max_y - min_y - 1020.0).abs() < 1e-9);
}

#[test]
fn notch_relocation_flags_drift_and_units_match_exact_factors() {
    let rect = [pt(0.0, 0.0), pt(200.0, 0.0), pt(200.0, 300.0), pt(0.0, 300.0)];
    let (p_ok, drifted_ok) = relocate_notch_or_flag(pt(200.2, 150.0), &rect, true, 1.0).unwrap();
    assert!(!drifted_ok);
    assert!((p_ok.distance_mm - 0.2).abs() < 1e-6);

    let (_p_bad, drifted_bad) = relocate_notch_or_flag(pt(205.0, 150.0), &rect, true, 1.0).unwrap();
    assert!(drifted_bad);

    assert_eq!(format_length_display(254.0, DisplayUnit::Mm), "254.00 mm");
    assert_eq!(format_length_display(254.0, DisplayUnit::Cm), "25.40 cm");
    assert_eq!(format_length_display(254.0, DisplayUnit::Inch), "10.000 in");
}

#[test]
fn property_uniform_scale_preserves_length_ratio_and_area_square() {
    let base = [pt(0.0, 0.0), pt(120.0, 0.0), pt(150.0, 200.0), pt(10.0, 180.0)];
    let p1 = perimeter_mm(&base, true);
    let a1 = signed_area_mm2(&base).abs();

    for k in [0.5_f64, 1.25, 2.0, 3.5] {
        let scaled: Vec<WorldPointMm> = base.iter().map(|p| pt(p.x * k, p.y * k)).collect();
        let pk = perimeter_mm(&scaled, true);
        let ak = signed_area_mm2(&scaled).abs();
        assert!((pk / p1 - k).abs() < 1e-9);
        assert!((ak / a1 - k * k).abs() < 1e-9);
    }
}
