#![forbid(unsafe_code)]
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]
use std::process::ExitCode;

use scancad_pattern_core::DISPLAY_LOCKUP;

fn main() -> ExitCode {
    #[cfg(feature = "gui-eframe")]
    {
        if let Err(err) = scancad_desktop::ui_eframe::gui::run_native_gui() {
            eprintln!("error: failed to launch {DISPLAY_LOCKUP} GUI: {err}");
            return ExitCode::from(2);
        }
        ExitCode::SUCCESS
    }
    #[cfg(not(feature = "gui-eframe"))]
    {
        println!("{DISPLAY_LOCKUP} — native desktop shell");
        println!("GUI feature 'gui-eframe' is disabled in this headless build.");
        println!("Enable `--features gui-eframe` after pinning audited eframe/egui in UPSTREAM_LOCK.json.");
        println!("Run `cargo run -p scancad-cli -- doctor` for available CLI commands.");
        ExitCode::SUCCESS
    }
}
