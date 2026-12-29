use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Writes `bytes` to a sibling temporary file, fsyncs, backs up existing target,
/// and atomically renames the temporary file over `target`.
pub fn write_atomic(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;

    let file_name = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let tmp_path = parent.join(format!(".{file_name}.{pid}.{seq}.scancad_tmp"));
    let bak_path = parent.join(format!("{file_name}.bak"));

    {
        let mut tmp = File::create(&tmp_path)?;
        tmp.write_all(bytes)?;
        tmp.sync_all()?;
    }

    if let Ok(meta) = fs::symlink_metadata(target) {
        if meta.file_type().is_symlink() {
            let _ = fs::remove_file(&tmp_path);
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "Refusing atomic overwrite of symlink '{}'",
                    target.display()
                ),
            ));
        }
        if meta.len() > 0 {
            let _ = fs::copy(target, &bak_path);
        }
    }

    let mut last_err = None;
    #[cfg(windows)]
    let backoffs_ms: &[u64] = &[10, 25, 50];
    #[cfg(not(windows))]
    let backoffs_ms: &[u64] = &[];
    let mut renamed = false;
    for attempt in 0..=backoffs_ms.len() {
        match fs::rename(&tmp_path, target) {
            Ok(()) => {
                renamed = true;
                break;
            }
            Err(err)
                if cfg!(windows)
                    && err.kind() == io::ErrorKind::PermissionDenied
                    && attempt < backoffs_ms.len() =>
            {
                last_err = Some(err);
                std::thread::sleep(std::time::Duration::from_millis(backoffs_ms[attempt]));
            }
            Err(err) => {
                last_err = Some(err);
                break;
            }
        }
    }
    if !renamed {
        let _ = fs::remove_file(&tmp_path);
        return Err(last_err.unwrap_or_else(|| io::Error::other("atomic rename failed")));
    }

    Ok(())
}
