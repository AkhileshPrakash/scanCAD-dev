#![forbid(unsafe_code)]
//! `scancad` deterministic CLI sharing the exact `pipeline` core as the desktop GUI.
//!
//! Exit codes:
//! - 0: success
//! - 1: invalid arguments or usage error
//! - 2: validation or I/O failure
//! - 3: unsupported/feature-gated capability (e.g., UVC camera not compiled in)

use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use scancad_apparel_dxf::{DxfDialect, export_draft_dxf};
use scancad_calibration::{FiducialBoardConfig, generate_fiducial_board_svg};
use scancad_capture::inspect_image_header;
use scancad_pattern_core::{DISPLAY_LOCKUP, LICENSE_SPDX, PACKAGE_NAME, PUBLISHER};
use scancad_pipeline::{build_synthetic_demo_project, report::format_export_summary};
use scancad_project_store::write_atomic;

fn print_help() {
    println!("{DISPLAY_LOCKUP} ({PACKAGE_NAME} CLI)");
    println!("License: {LICENSE_SPDX}");
    println!();
    println!("Commands:");
    println!("  doctor                       Print environment & enabled feature diagnostics");
    println!("  version                      Print official brand and version metadata");
    println!("  inspect-image <path>         Validate JPEG/PNG header & pixel limits");
    println!("  generate-target <out.svg>    Write configurable provisional fiducial board SVG");
    println!("  demo-export <dialect> <out>  Export synthetic 100x200 mm DRAFT DXF (aama|astm|generic)");
    println!("  list-cameras                 Report camera backend availability");
}

fn cmd_doctor() -> ExitCode {
    println!("{DISPLAY_LOCKUP} — doctor");
    println!("publisher: {PUBLISHER}");
    println!("os: {} ({})", env::consts::OS, env::consts::ARCH);
    println!("opencv_calib: NOT_ENABLED (enable feature in P2 after local audit)");
    println!("opencv_vision: NOT_ENABLED (enable feature in P2 after local audit)");
    println!("uvc_camera: NOT_ENABLED (use JPEG/PNG file import; enable in P5)");
    println!("gui_shell: separate binary (apps/desktop)");
    println!("optitex_status: UNVERIFIED (run local SOP in qa/manual/OPTITEX_PDS25_WORKSHEET.md)");
    ExitCode::SUCCESS
}

fn cmd_inspect_image(path: &str) -> ExitCode {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error: failed to read '{path}': {e}");
            return ExitCode::from(2);
        }
    };
    match inspect_image_header(&bytes) {
        Ok(hdr) => {
            println!(
                "ok: format={:?} width_px={} height_px={} bytes={}",
                hdr.format,
                hdr.width_px,
                hdr.height_px,
                bytes.len()
            );
            ExitCode::SUCCESS
        }
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::from(2)
        }
    }
}

fn cmd_generate_target(out_path: &str) -> ExitCode {
    let cfg = FiducialBoardConfig::provisional_table_default();
    let svg = generate_fiducial_board_svg(&cfg);
    match write_atomic(Path::new(out_path), svg.as_bytes()) {
        Ok(()) => {
            println!(
                "ok: wrote provisional {}x{} mm fiducial SVG to '{out_path}' (print at 100% and MEASURE actual distances)",
                cfg.width_mm, cfg.height_mm
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: failed to write '{out_path}': {e}");
            ExitCode::from(2)
        }
    }
}

fn cmd_demo_export(dialect_str: &str, out_path: &str) -> ExitCode {
    let dialect = match dialect_str.to_ascii_lowercase().as_str() {
        "aama" => DxfDialect::Aama,
        "astm" => DxfDialect::Astm,
        "generic" => DxfDialect::Generic,
        other => {
            eprintln!("error: unknown dialect '{other}' (expected aama, astm, or generic)");
            return ExitCode::from(1);
        }
    };
    let project = build_synthetic_demo_project();
    let result = match export_draft_dxf(&project, dialect) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    match write_atomic(Path::new(out_path), result.dxf_ascii.as_bytes()) {
        Ok(()) => {
            println!("{}", format_export_summary(&result.report));
            println!("ok: wrote DRAFT DXF to '{out_path}' (NOT Optitex-verified)");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: failed to write '{out_path}': {e}");
            ExitCode::from(2)
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("doctor") => cmd_doctor(),
        Some("version") => {
            println!("{DISPLAY_LOCKUP} {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("inspect-image") => match args.get(2) {
            Some(path) => cmd_inspect_image(path),
            None => {
                eprintln!("usage: scancad inspect-image <path>");
                ExitCode::from(1)
            }
        },
        Some("generate-target") => match args.get(2) {
            Some(out) => cmd_generate_target(out),
            None => {
                eprintln!("usage: scancad generate-target <out.svg>");
                ExitCode::from(1)
            }
        },
        Some("demo-export") => match (args.get(2), args.get(3)) {
            (Some(dialect), Some(out)) => cmd_demo_export(dialect, out),
            _ => {
                eprintln!("usage: scancad demo-export <aama|astm|generic> <out.dxf>");
                ExitCode::from(1)
            }
        },
        Some("list-cameras") => {
            eprintln!("unsupported: native UVC camera enumeration is not enabled in P0 (scheduled P5-T02). Use Android MTP/SD JPEG/PNG import.");
            ExitCode::from(3)
        }
        Some("--help" | "-h" | "help") | None => {
            print_help();
            ExitCode::SUCCESS
        }
        Some(unknown) => {
            eprintln!("error: unknown command '{unknown}'");
            print_help();
            ExitCode::from(1)
        }
    }
}
