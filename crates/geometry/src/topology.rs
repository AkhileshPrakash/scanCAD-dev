use scancad_pattern_core::WorldPointMm;

use crate::measurement::signed_area_mm2;

pub fn is_ccw(points: &[WorldPointMm]) -> bool {
    signed_area_mm2(points) >= 0.0
}

fn ccw_turn(a: WorldPointMm, b: WorldPointMm, c: WorldPointMm) -> bool {
    (c.y - a.y) * (b.x - a.x) > (b.y - a.y) * (c.x - a.x)
}

fn segments_intersect(
    a: WorldPointMm,
    b: WorldPointMm,
    c: WorldPointMm,
    d: WorldPointMm,
) -> bool {
    ccw_turn(a, c, d) != ccw_turn(b, c, d) && ccw_turn(a, b, c) != ccw_turn(a, b, d)
}

pub fn has_self_intersection(points: &[WorldPointMm], closed: bool) -> bool {
    let n = points.len();
    if n < 4 {
        return false;
    }
    let count = if closed { n } else { n - 1 };
    for i in 0..count {
        let a = points[i];
        let b = points[(i + 1) % n];
        for j in (i + 2)..count {
            if closed && i == 0 && j == count - 1 {
                continue;
            }
            let c = points[j];
            let d = points[(j + 1) % n];
            if segments_intersect(a, b, c, d) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_bowtie_self_intersection() {
        let bowtie = [
            WorldPointMm::new(0.0, 0.0).unwrap(),
            WorldPointMm::new(100.0, 100.0).unwrap(),
            WorldPointMm::new(100.0, 0.0).unwrap(),
            WorldPointMm::new(0.0, 100.0).unwrap(),
        ];
        assert!(has_self_intersection(&bowtie, true));
    }
}
