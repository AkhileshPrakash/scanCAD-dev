//! Official branding constants per `BRANDING.md` and `DEC-001`.
//!
//! Do NOT embed watermarks into exported DXF geometry or user photographs.

pub const APP_NAME: &str = "scanCAD";
pub const PUBLISHER: &str = "Nexvora";
pub const DISPLAY_LOCKUP: &str = "scanCAD by Nexvora";
pub const PACKAGE_NAME: &str = "scancad";
pub const LICENSE_SPDX: &str = "Apache-2.0";
pub const COPYRIGHT_HOLDER_STATUS: &str = "<LEGAL_COPYRIGHT_HOLDER_PENDING_CONFIRMATION>";
pub const LOGO_SVG_PATH: &str = "assets/branding/logo.svg";
pub const LOGO_PNG_PATH: &str = "assets/branding/logo.png";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn official_branding_constants_match_spec() {
        assert_eq!(APP_NAME, "scanCAD");
        assert_eq!(PUBLISHER, "Nexvora");
        assert_eq!(DISPLAY_LOCKUP, "scanCAD by Nexvora");
        assert_eq!(PUBLISHER.len(), 7);
        assert!(PUBLISHER.ends_with('a'));
    }
}
