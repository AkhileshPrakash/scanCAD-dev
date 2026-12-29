use std::path::{Component, Path};

pub const PROJECT_FILE_EXTENSION: &str = "scancad.json";

/// Rejects absolute paths, parent directory traversal (`..`), Windows drive prefixes,
/// UNC paths, reserved DOS device names, and trailing dots/spaces across all platforms.
pub fn validate_relative_asset_path(raw: &str) -> Result<(), String> {
    if raw.trim().is_empty() {
        return Err("Asset path cannot be empty.".to_string());
    }
    if raw.contains('\0') {
        return Err("Asset path contains NUL byte.".to_string());
    }
    if raw.starts_with('/') || raw.starts_with('\\') {
        return Err(format!(
            "Absolute or UNC asset paths are forbidden: '{raw}'"
        ));
    }
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(format!("Windows drive-prefixed path is forbidden: '{raw}'"));
    }
    let normalized = raw.replace('\\', "/");
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(format!("Unsafe parent traversal in '{raw}'"));
        }
        if seg.ends_with(' ') || seg.ends_with('.') {
            return Err(format!(
                "Path segment ending in space/dot is invalid on Windows: '{raw}'"
            ));
        }
        let stem = seg.split('.').next().unwrap_or(seg).to_ascii_uppercase();
        if matches!(
            stem.as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        ) {
            return Err(format!(
                "Windows reserved device filename is forbidden: '{raw}'"
            ));
        }
    }
    let path = Path::new(&normalized);
    if path.is_absolute() {
        return Err(format!("Absolute asset paths are forbidden: '{raw}'"));
    }
    for comp in path.components() {
        match comp {
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Unsafe path component in '{raw}'"));
            }
            Component::Normal(_) | Component::CurDir => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal_and_absolute_paths() {
        assert!(validate_relative_asset_path("images/sample.jpg").is_ok());
        assert!(validate_relative_asset_path("images/pattern café.png").is_ok());
        assert!(validate_relative_asset_path("../secret.jpg").is_err());
        assert!(validate_relative_asset_path("images\\..\\secret.jpg").is_err());
        assert!(validate_relative_asset_path("/etc/passwd").is_err());
        assert!(validate_relative_asset_path("C:\\Users\\secret.jpg").is_err());
        assert!(validate_relative_asset_path("c:/temp/a.png").is_err());
        assert!(validate_relative_asset_path("\\\\server\\share\\a.png").is_err());
        assert!(validate_relative_asset_path("images/CON.txt").is_err());
        assert!(validate_relative_asset_path("images/nul").is_err());
        assert!(validate_relative_asset_path("images/bad.").is_err());
        assert!(validate_relative_asset_path("").is_err());
    }
}
