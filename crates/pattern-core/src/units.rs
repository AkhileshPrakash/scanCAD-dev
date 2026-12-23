//! Strongly-typed physical and image coordinate units.
//!
//! World coordinates: right-handed Cartesian in millimetres (`x` right, `y` up).
//! Pixel coordinates: image space (`x` right, `y` down).
//! Do not alias pixel and world points; convert explicitly through a transform.

use std::fmt;

pub const MM_PER_CM: f64 = 10.0;
pub const MM_PER_INCH: f64 = 25.4;

/// A finite distance in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Mm(f64);

impl Mm {
    pub fn new(value: f64) -> Option<Self> {
        if value.is_finite() {
            Some(Self(value))
        } else {
            None
        }
    }

    pub fn value(self) -> f64 {
        self.0
    }

    pub fn abs(self) -> Self {
        Self(self.0.abs())
    }

    pub fn from_cm(cm: f64) -> Option<Self> {
        Self::new(cm * MM_PER_CM)
    }

    pub fn from_inches(inches: f64) -> Option<Self> {
        Self::new(inches * MM_PER_INCH)
    }

    pub fn to_display(self, unit: DisplayUnit) -> f64 {
        match unit {
            DisplayUnit::Mm => self.0,
            DisplayUnit::Cm => self.0 / MM_PER_CM,
            DisplayUnit::Inch => self.0 / MM_PER_INCH,
        }
    }
}

impl fmt::Display for Mm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.3} mm", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayUnit {
    Mm,
    Cm,
    Inch,
}

/// Image-space pixel point (`x` right, `y` down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelPoint {
    pub x: f64,
    pub y: f64,
}

impl PixelPoint {
    pub fn new(x: f64, y: f64) -> Option<Self> {
        if x.is_finite() && y.is_finite() {
            Some(Self { x, y })
        } else {
            None
        }
    }

    pub fn distance_to(self, other: Self) -> f64 {
        (other.x - self.x).hypot(other.y - self.y)
    }
}

/// World-space metric point in millimetres (`x` right, `y` up).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldPointMm {
    pub x: f64,
    pub y: f64,
}

impl WorldPointMm {
    pub fn new(x: f64, y: f64) -> Option<Self> {
        if x.is_finite() && y.is_finite() {
            Some(Self { x, y })
        } else {
            None
        }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    pub fn distance_mm(self, other: Self) -> f64 {
        (other.x - self.x).hypot(other.y - self.y)
    }

    pub fn translated(self, dx_mm: f64, dy_mm: f64) -> Option<Self> {
        Self::new(self.x + dx_mm, self.y + dy_mm)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_finite_units() {
        assert!(Mm::new(f64::NAN).is_none());
        assert!(Mm::new(f64::INFINITY).is_none());
        assert!(WorldPointMm::new(f64::NEG_INFINITY, 0.0).is_none());
        assert!(PixelPoint::new(1.0, f64::NAN).is_none());
    }

    #[test]
    fn unit_round_trips() {
        let len = Mm::from_inches(4.0).expect("valid inches");
        assert!((len.value() - 101.6).abs() < 1e-9);
        assert!((len.to_display(DisplayUnit::Inch) - 4.0).abs() < 1e-9);
        assert!((len.to_display(DisplayUnit::Cm) - 10.16).abs() < 1e-9);
    }
}
