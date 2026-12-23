use std::path::{Component, Path};

pub const PROJECT_FILE_EXTENSION: &str = "scancad.json";

/// Rejects absolute paths, parent directory traversal (`..`), and drive prefixes.
pub fn validate_relative_asset_path(raw: &str) -> Result<(), String> {
    if raw.trim().is_empty() {
        return Err("Asset path cannot be empty.".to_string());
    }
    if raw.contains('\0') {
        return Err("Asset path contains NUL byte.".to_string());
    }
    let path = Path::new(raw);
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
        assert!(validate_relative_asset_path("../secret.jpg").is_err());
        assert!(validate_relative_asset_path("/etc/passwd").is_err());
        assert!(validate_relative_asset_path("").is_err());
    }
}
