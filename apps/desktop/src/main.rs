#![forbid(unsafe_code)]
use std::process::ExitCode;

use scancad_pattern_core::DISPLAY_LOCKUP;

fn main() -> ExitCode {
    println!("{DISPLAY_LOCKUP} — native desktop shell (P0 scaffold)");
    println!("GUI feature 'gui-eframe' is not enabled yet (scheduled for P5-T03 after local eframe/egui audit).");
    println!("Run `cargo run -p scancad-cli -- doctor` for available P0/P1 core commands.");
    ExitCode::SUCCESS
}
