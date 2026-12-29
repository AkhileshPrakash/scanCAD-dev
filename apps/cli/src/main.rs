//! Full V1 CLI (`scancad`) sharing exact core/store/export logic with `apps/desktop`.
//!
//! Exit codes:
//! - 0: success
//! - 1: invalid arguments or usage error
//! - 2: validation or I/O failure
//! - 3: unsupported/feature-gated capability (e.g., UVC camera not compiled in)

#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use scancad_apparel_dxf::{
    audit_dxf_ascii, build_loss_report, export_draft_dxf, export_project_csv, export_project_pdf,
    export_project_png, export_project_svg, export_separate_pieces_dxf, format_qc_report_json,
    format_qc_report_md, DxfDialect, PdfPageMode,
};
use scancad_calibration::{
    check_measurement_drift, detect_aruco_markers_in_gray, detect_charuco_corners_in_gray,
    generate_charuco_board_svg, generate_fiducial_board_svg, generate_genuine_charuco_board_svg,
    solve_homography_from_four_fiducials, solve_homography_least_squares, CharucoBoardConfig,
    FiducialBoardConfig, ARUCO_DICT_NAME, DEFAULT_MAX_HAMMING,
};
use scancad_capture::{
    decode_image_file_to_grayscale, import_folder_immutably, inspect_image_header,
    parse_jpeg_exif_orientation, samsung_m20_mtp_guide, scan_image_import_folder, sha256_hex,
    MtpImportOptions,
};
use scancad_geometry::{apply_grade_spec, evaluate_piece_qc, GradePointRule, SizeGradeSpec};
use scancad_pattern_core::{
    CanvasBackground, GeometryPalette, PixelPoint, WorldPointMm, DISPLAY_LOCKUP, LICENSE_SPDX,
    PACKAGE_NAME, PUBLISHER,
};
use scancad_pipeline::{
    build_synthetic_demo_project, digitize_grayscale_buffer, digitize_image_file,
    report::format_export_summary, run_batch_sequential, BatchJobPlan, CancelToken,
    DigitizeOptions, Polarity, RoiRectPx,
};
use scancad_project_store::{
    export_folder_archive, import_folder_archive, scan_library, write_atomic, ProjectDirs,
};

fn print_help() {
    println!("{DISPLAY_LOCKUP} ({PACKAGE_NAME} CLI)");
    println!("License: {LICENSE_SPDX}");
    println!();
    println!("Commands:");
    println!(
        "  doctor                               Print environment & enabled feature diagnostics"
    );
    println!("  version                              Print official brand and version metadata");
    println!("  check-contrast                       Audit geometry palette WCAG contrast on Black/Grey/White");
    println!("  inspect-image <path>                 Validate JPEG/PNG header & pixel limits");
    println!(
        "  generate-target <out.svg>            Write configurable provisional fiducial board SVG"
    );
    println!("  demo-export <dialect> <out>          Export synthetic 100x200 mm DXF (aama|astm|generic)");
    println!(
        "  demo-svg <out.svg>                   Export synthetic 1:1 mm SVG preview + 100 mm bar"
    );
    println!(
        "  demo-pdf <full|a4|a3> <out.pdf>      Export synthetic 1:1 PDF (full/tiled + 100 mm bar)"
    );
    println!(
        "  demo-csv <out.csv>                   Export synthetic piece metadata/measurements CSV"
    );
    println!("  demo-png <out.png>                   Export synthetic PNG preview raster");
    println!(
        "  backup-zip <project_dir> <out.zip>   Create CRC-32 verified ZIP/.scancad backup archive"
    );
    println!(
        "  restore-zip <in.zip> <dest_dir>      Safely extract CRC-32 verified backup archive"
    );
    println!("  library-scan <root_dir>              List local projects under storage root");
    println!("  sha256 <file>                        Compute FIPS 180-4 SHA-256 checksum of file");
    println!("  batch-scan <folder>                  List & validate JPEG/PNG images for MTP/batch import");
    println!(
        "  generate-charuco <out.svg>           Write configurable ChArUco board SVG + 100 mm bar"
    );
    println!(
        "  save-load-demo <project_dir>         Save demo project losslessly & verify JSON reload"
    );
    println!("  digitize-demo <out.json>             Run end-to-end pure-Rust digitization on synthetic buffer");
    println!("  digitize-image <in> <out_dir> [...]  Decode & digitize JPEG/PNG/PGM photo to project/DXF/QC");
    println!("                                       Flags: [--dialect aama|astm|generic] [--mm-per-px <v>]");
    println!(
        "                                              [--correspondences \"px,py=wx,wy;...\"] [--board-mm WxH]"
    );
    println!(
        "                                              [--polarity auto|dark-on-light|light-on-dark] [--roi x,y,w,h]"
    );
    println!("  audit-dxf <file.dxf> [...]           Pure-Rust R12 ASCII DXF structural & scale self-audit");
    println!(
        "                                       Flags: [--dialect aama|astm|generic] [--json]"
    );
    println!("  qc-report <md|json> <out_file>       Write export QC & loss audit report for demo project");
    println!("  export-separate <dialect> <out_dir>  Export each demo piece as its own DXF file");
    println!(
        "  list-cameras                         Enumerate cameras (Media Foundation / Linux V4L2)"
    );
    println!("  list-mtp-devices                     Enumerate USB MTP phones (WPD on Windows)");
    println!("  import-mtp-folder <src> <dest>       Immutable SHA-256-verified Android MTP folder import");
    println!(
        "  batch-digitize <in_dir> <out_dir>    Sequential low-RAM batch digitization of JPEG/PNG/PGM"
    );
    println!(
        "                                       Flags: [--dialect aama|astm|generic] [--mm-per-px <v>]"
    );
    println!(
        "                                              [--polarity auto|dark-on-light|light-on-dark] [--no-norm]"
    );
    println!(
        "  detect-aruco <image>                 Detect genuine OpenCV DICT_4X4_50 markers & ChArUco corners"
    );
    println!("  check-drift <exp> <meas> <tol>       Check calibration scale drift in millimetres");
    println!(
        "  piece-qc <project.json>              Run geometry QC diagnostics on every piece in a project"
    );
    println!("  grade-pattern <out_dir> <base> <sizes_csv> <dx_mm> <dy_mm>");
    println!(
        "                                       Grade demo garment explicitly (no auto-invented rules) & export DXF"
    );
    println!(
        "  m20-guide                            Print Samsung Galaxy M20 USB MTP guide (no ADB)"
    );
}

fn cmd_doctor() -> ExitCode {
    println!("{DISPLAY_LOCKUP} — doctor");
    println!("publisher: {PUBLISHER}");
    println!("os: {} ({})", env::consts::OS, env::consts::ARCH);
    println!(
        "image_decode: BUILTIN_PURE_RUST (PNG 0.18.1, JPEG zune-jpeg 0.5.19, PGM P5/P2; EXIF 1-8)"
    );
    println!(
        "dxf_self_audit: BUILTIN_PURE_RUST (R12 ASCII group-code, section/block/insert/scale/bounds audit)"
    );
    println!("opencv_calib: NOT_ENABLED (enable feature in P2 after local audit)");
    println!("opencv_vision: NOT_ENABLED (enable feature in P2 after local audit)");
    if cfg!(target_os = "windows") {
        println!("uvc_camera: COMPILED_WIN32_MEDIA_FOUNDATION (live hardware UNVERIFIED)");
        println!("android_mtp: COMPILED_WIN32_WPD_AND_FOLDER_IMPORT (live M20 UNVERIFIED)");
    } else if cfg!(target_os = "linux") {
        println!("uvc_camera: COMPILED_LINUX_V4L2 (live hardware UNVERIFIED)");
        println!("android_mtp: IMMUTABLE_FOLDER_IMPORT (no ADB required; WPD discovery compiled on Windows)");
    } else {
        println!("uvc_camera: NOT_ENABLED_ON_THIS_OS");
        println!("android_mtp: IMMUTABLE_FOLDER_IMPORT (no ADB required)");
    }
    println!("gui_shell: separate binary (apps/desktop)");
    println!("optitex_status: UNVERIFIED (run local SOP in qa/manual/OPTITEX_PDS25_WORKSHEET.md)");
    ExitCode::SUCCESS
}

fn cmd_check_contrast() -> ExitCode {
    let mut all_ok = true;
    for bg in [
        CanvasBackground::Black,
        CanvasBackground::Grey,
        CanvasBackground::White,
    ] {
        let bg_rgb = bg.rgb();
        let pal = GeometryPalette::for_background(bg);
        println!("Background: {} ({})", bg.label(), bg_rgb.hex());
        for (name, fg) in pal.named_colors() {
            let ratio = fg.contrast_ratio(bg_rgb);
            let min = if name == "ruler_text" { 4.5 } else { 3.0 };
            let status = if ratio >= min {
                "PASS"
            } else {
                all_ok = false;
                "FAIL"
            };
            println!(
                "  [{status}] {name:<18} {} ratio={ratio:.2}:1 (min {min:.1}:1)",
                fg.hex()
            );
        }
    }
    if all_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    }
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
                "ok: wrote provisional {}x{} mm fiducial SVG to '{out_path}'",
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
            println!(
                "ok: wrote {} DXF to '{out_path}' (NOT Optitex-verified)",
                result.report.export_label.as_str()
            );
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
        Some("check-contrast") => cmd_check_contrast(),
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
        Some("demo-svg") => match args.get(2) {
            Some(out) => {
                let p = build_synthetic_demo_project();
                match export_project_svg(&p).and_then(|(s, l)| {
                    write_atomic(Path::new(out), s.as_bytes())
                        .map(|_| l)
                        .map_err(|e| e.to_string())
                }) {
                    Ok(label) => {
                        println!("ok: wrote {} SVG to '{out}'", label.as_str());
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        ExitCode::from(2)
                    }
                }
            }
            None => {
                eprintln!("usage: scancad demo-svg <out.svg>");
                ExitCode::from(1)
            }
        },
        Some("demo-pdf") => match (args.get(2), args.get(3)) {
            (Some(mode_s), Some(out)) => {
                let mode = match mode_s.to_ascii_lowercase().as_str() {
                    "full" => PdfPageMode::FullSize { margin_mm: 20.0 },
                    "a4" => PdfPageMode::TiledA4 { margin_mm: 10.0 },
                    "a3" => PdfPageMode::TiledA3 { margin_mm: 10.0 },
                    other => {
                        eprintln!("error: unknown PDF mode '{other}' (expected full, a4, or a3)");
                        return ExitCode::from(1);
                    }
                };
                let p = build_synthetic_demo_project();
                match export_project_pdf(&p, mode).and_then(|(b, pages, label)| {
                    write_atomic(Path::new(out), &b)
                        .map(|_| (pages, label))
                        .map_err(|e| e.to_string())
                }) {
                    Ok((pages, label)) => {
                        println!("ok: wrote {pages}-page {} PDF to '{out}'", label.as_str());
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        ExitCode::from(2)
                    }
                }
            }
            _ => {
                eprintln!("usage: scancad demo-pdf <full|a4|a3> <out.pdf>");
                ExitCode::from(1)
            }
        },
        Some("demo-csv") => match args.get(2) {
            Some(out) => {
                let csv = export_project_csv(&build_synthetic_demo_project());
                match write_atomic(Path::new(out), csv.as_bytes()) {
                    Ok(()) => {
                        println!("ok: wrote CSV to '{out}'");
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        ExitCode::from(2)
                    }
                }
            }
            None => {
                eprintln!("usage: scancad demo-csv <out.csv>");
                ExitCode::from(1)
            }
        },
        Some("demo-png") => match args.get(2) {
            Some(out) => {
                let p = build_synthetic_demo_project();
                match export_project_png(&p, 800, 600, true)
                    .and_then(|b| write_atomic(Path::new(out), &b).map_err(|e| e.to_string()))
                {
                    Ok(()) => {
                        println!("ok: wrote PNG preview to '{out}'");
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        ExitCode::from(2)
                    }
                }
            }
            None => {
                eprintln!("usage: scancad demo-png <out.png>");
                ExitCode::from(1)
            }
        },
        Some("backup-zip") => match (args.get(2), args.get(3)) {
            (Some(src), Some(dst)) => match export_folder_archive(Path::new(src), Path::new(dst)) {
                Ok(n) => {
                    println!("ok: archived {n} file(s) into '{dst}'");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::from(2)
                }
            },
            _ => {
                eprintln!("usage: scancad backup-zip <project_dir> <out.zip|.scancad>");
                ExitCode::from(1)
            }
        },
        Some("restore-zip") => match (args.get(2), args.get(3)) {
            (Some(src), Some(dst)) => match import_folder_archive(Path::new(src), Path::new(dst)) {
                Ok(n) => {
                    println!("ok: restored {n} file(s) into '{dst}'");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::from(2)
                }
            },
            _ => {
                eprintln!("usage: scancad restore-zip <in.zip|.scancad> <dest_dir>");
                ExitCode::from(1)
            }
        },
        Some("library-scan") => match args.get(2) {
            Some(root) => {
                let entries = scan_library(Path::new(root));
                for e in &entries {
                    println!(
                        "{} | style={} | state={} | pieces={} | recovery={}",
                        e.title,
                        e.style_code,
                        e.workflow_state,
                        e.piece_count,
                        e.has_recovery_marker
                    );
                }
                println!("total: {}", entries.len());
                ExitCode::SUCCESS
            }
            None => {
                eprintln!("usage: scancad library-scan <root_dir>");
                ExitCode::from(1)
            }
        },
        Some("sha256") => match args.get(2) {
            Some(path) => match fs::read(path) {
                Ok(bytes) => {
                    println!("{}  {path}", sha256_hex(&bytes));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: failed to hash '{path}': {e}");
                    ExitCode::from(2)
                }
            },
            None => {
                eprintln!("usage: scancad sha256 <file>");
                ExitCode::from(1)
            }
        },
        Some("batch-scan") => match args.get(2) {
            Some(folder) => {
                let paths = scan_image_import_folder(Path::new(folder));
                let mut valid = 0usize;
                for p in &paths {
                    match fs::read(p) {
                        Ok(bytes) => match inspect_image_header(&bytes) {
                            Ok(hdr) => {
                                let orient = parse_jpeg_exif_orientation(&bytes);
                                println!(
                                    "{} | {:?} {}x{} | orient={} | {} bytes",
                                    p.display(),
                                    hdr.format,
                                    hdr.width_px,
                                    hdr.height_px,
                                    orient,
                                    bytes.len()
                                );
                                valid += 1;
                            }
                            Err(msg) => {
                                eprintln!("skip '{}': {msg}", p.display());
                            }
                        },
                        Err(e) => eprintln!("skip '{}': {e}", p.display()),
                    }
                }
                println!("valid_images: {valid}/{}", paths.len());
                ExitCode::SUCCESS
            }
            None => {
                eprintln!("usage: scancad batch-scan <folder>");
                ExitCode::from(1)
            }
        },
        Some("generate-charuco") => match args.get(2) {
            Some(out) => {
                let svg = generate_genuine_charuco_board_svg(&CharucoBoardConfig::default());
                let _ = generate_charuco_board_svg;
                match write_atomic(Path::new(out), svg.as_bytes()).map_err(|e| e.to_string()) {
                    Ok(()) => {
                        println!(
                            "ok: wrote genuine OpenCV {ARUCO_DICT_NAME} ChArUco board SVG (with 100.0 mm check bar) to '{out}'"
                        );
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        ExitCode::from(2)
                    }
                }
            }
            None => {
                eprintln!("usage: scancad generate-charuco <out.svg>");
                ExitCode::from(1)
            }
        },
        Some("save-load-demo") => match args.get(2) {
            Some(dir) => {
                let dirs = ProjectDirs::from_root(dir);
                let orig = build_synthetic_demo_project();
                if let Err(e) = dirs.save_project_json(&orig) {
                    eprintln!("error: save failed: {e}");
                    return ExitCode::from(2);
                }
                match dirs.load_project_json() {
                    Ok(reloaded) => {
                        println!(
                            "ok: round-trip saved & loaded '{}' (pieces={}, warnings={})",
                            reloaded.title,
                            reloaded.pieces.len(),
                            reloaded.warnings.len()
                        );
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("error: reload failed: {e}");
                        ExitCode::from(2)
                    }
                }
            }
            None => {
                eprintln!("usage: scancad save-load-demo <project_dir>");
                ExitCode::from(1)
            }
        },
        Some("digitize-demo") => match args.get(2) {
            Some(out) => {
                let w = 80usize;
                let h = 60usize;
                let mut gray = vec![235u8; w * h];
                for y in 10..50 {
                    for x in 15..65 {
                        if !((36..44).contains(&x) && (26..34).contains(&y)) {
                            gray[y * w + x] = 30;
                        }
                    }
                }
                let opts = DigitizeOptions {
                    apply_illumination_norm: false,
                    fallback_mm_per_px: 2.0,
                    ..DigitizeOptions::default()
                };
                match digitize_grayscale_buffer(
                    "dig_demo",
                    "Synthetic Digitized Panel",
                    &gray,
                    w,
                    h,
                    None,
                    &opts,
                ) {
                    Ok(res) => {
                        let json = scancad_project_store::serialize_project_full(&res.project);
                        match write_atomic(Path::new(out), json.as_bytes()) {
                            Ok(()) => {
                                println!(
                                    "ok: digitized {} piece(s), threshold={}, noise_rejected={}, quality_pass={} -> '{out}'",
                                    res.project.pieces.len(),
                                    res.threshold_used,
                                    res.rejected_noise_count,
                                    res.quality_report.overall_pass
                                );
                                ExitCode::SUCCESS
                            }
                            Err(e) => {
                                eprintln!("error: {e}");
                                ExitCode::from(2)
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        ExitCode::from(2)
                    }
                }
            }
            None => {
                eprintln!("usage: scancad digitize-demo <out.json>");
                ExitCode::from(1)
            }
        },
        Some("digitize-image") => cmd_digitize_image(&args[2..]),
        Some("qc-report") => match (args.get(2), args.get(3)) {
            (Some(fmt), Some(out)) => {
                let p = build_synthetic_demo_project();
                let res = match export_draft_dxf(&p, DxfDialect::Aama) {
                    Ok(r) => r,
                    Err(e) => {
                        eprintln!("error: {e}");
                        return ExitCode::from(2);
                    }
                };
                let loss = build_loss_report(&p, &res.report, &res.findings);
                let text = match fmt.to_ascii_lowercase().as_str() {
                    "json" => format_qc_report_json(&loss),
                    "md" => format_qc_report_md(&loss),
                    other => {
                        eprintln!("error: unknown report format '{other}' (expected json or md)");
                        return ExitCode::from(1);
                    }
                };
                match write_atomic(Path::new(out), text.as_bytes()) {
                    Ok(()) => {
                        println!("ok: wrote QC report ({fmt}) to '{out}'");
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        ExitCode::from(2)
                    }
                }
            }
            _ => {
                eprintln!("usage: scancad qc-report <md|json> <out_file>");
                ExitCode::from(1)
            }
        },
        Some("export-separate") => {
            match (args.get(2), args.get(3)) {
                (Some(dialect_str), Some(out_dir)) => {
                    let dialect = match dialect_str.to_ascii_lowercase().as_str() {
                        "aama" => DxfDialect::Aama,
                        "astm" => DxfDialect::Astm,
                        "generic" => DxfDialect::Generic,
                        other => {
                            eprintln!("error: unknown dialect '{other}' (expected aama, astm, or generic)");
                            return ExitCode::from(1);
                        }
                    };
                    if let Err(e) = fs::create_dir_all(out_dir) {
                        eprintln!("error: failed to create '{out_dir}': {e}");
                        return ExitCode::from(2);
                    }
                    let p = build_synthetic_demo_project();
                    match export_separate_pieces_dxf(&p, dialect) {
                        Ok(files) => {
                            for (name, res) in &files {
                                let target = Path::new(out_dir).join(name);
                                if let Err(e) = write_atomic(&target, res.dxf_ascii.as_bytes()) {
                                    eprintln!("error: failed writing '{}': {e}", target.display());
                                    return ExitCode::from(2);
                                }
                            }
                            println!(
                                "ok: exported {} separate {} DXF file(s) to '{out_dir}'",
                                files.len(),
                                dialect.as_str()
                            );
                            ExitCode::SUCCESS
                        }
                        Err(e) => {
                            eprintln!("error: {e}");
                            ExitCode::from(2)
                        }
                    }
                }
                _ => {
                    eprintln!("usage: scancad export-separate <aama|astm|generic> <out_dir>");
                    ExitCode::from(1)
                }
            }
        }
        Some("audit-dxf") => cmd_audit_dxf(&args[2..]),
        Some("list-cameras") => cmd_list_cameras(),
        Some("list-mtp-devices") => cmd_list_mtp_devices(),
        Some("import-mtp-folder") => match (args.get(2), args.get(3)) {
            (Some(src), Some(dst)) => cmd_import_mtp_folder(src, dst),
            _ => {
                eprintln!("usage: scancad import-mtp-folder <src_dir> <dest_originals_dir>");
                ExitCode::from(1)
            }
        },
        Some("batch-digitize") => cmd_batch_digitize(&args[2..]),
        Some("m20-guide") => {
            println!("{DISPLAY_LOCKUP} — Samsung Galaxy M20 USB MTP Guide (No ADB / No APK)");
            for (idx, step) in samsung_m20_mtp_guide().iter().enumerate() {
                println!("  {}. {step}", idx + 1);
            }
            ExitCode::SUCCESS
        }
        Some("detect-aruco") => match args.get(2) {
            Some(img_path) => match decode_image_file_to_grayscale(Path::new(img_path)) {
                Ok(img) => {
                    let w = img.width as usize;
                    let h = img.height as usize;
                    let markers =
                        detect_aruco_markers_in_gray(&img.gray, w, h, DEFAULT_MAX_HAMMING);
                    let corners = detect_charuco_corners_in_gray(
                        &img.gray,
                        w,
                        h,
                        &CharucoBoardConfig::default(),
                    );
                    println!(
                        "dictionary: {ARUCO_DICT_NAME} | markers_detected: {} | charuco_corners: {}",
                        markers.len(),
                        corners.len()
                    );
                    for m in &markers {
                        println!(
                            "  marker id={} rot_ccw={} hamming={} tl=({:.1},{:.1})",
                            m.id,
                            m.rotation_ccw,
                            m.hamming_distance,
                            m.corners_px[0].x,
                            m.corners_px[0].y
                        );
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: failed decoding '{img_path}': {e}");
                    ExitCode::from(2)
                }
            },
            None => {
                eprintln!("usage: scancad detect-aruco <image>");
                ExitCode::from(1)
            }
        },
        Some("check-drift") => match (args.get(2), args.get(3), args.get(4)) {
            (Some(exp_s), Some(meas_s), Some(tol_s)) => {
                let (Ok(exp), Ok(meas), Ok(tol)) = (
                    exp_s.parse::<f64>(),
                    meas_s.parse::<f64>(),
                    tol_s.parse::<f64>(),
                ) else {
                    eprintln!("error: expected numeric <expected_mm> <measured_mm> <tol_mm>");
                    return ExitCode::from(1);
                };
                let (ok, err_mm, msg) = check_measurement_drift(exp, meas, tol);
                println!(
                    "status: {} | abs_error_mm: {err_mm:.4} | {msg}",
                    if ok { "PASS" } else { "DRIFT_ALERT" }
                );
                if ok {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(2)
                }
            }
            _ => {
                eprintln!("usage: scancad check-drift <expected_mm> <measured_mm> <tol_mm>");
                ExitCode::from(1)
            }
        },
        Some("piece-qc") => match args.get(2) {
            Some(path_s) => {
                let p = Path::new(path_s);
                let dir = if p.is_file() {
                    p.parent().unwrap_or_else(|| Path::new("."))
                } else {
                    p
                };
                let proj_res = ProjectDirs::from_root(dir)
                    .load_project_json()
                    .map_err(|e| e.to_string());
                match proj_res {
                    Ok(proj) => {
                        let mut all_valid = true;
                        for piece in &proj.pieces {
                            let qc = evaluate_piece_qc(piece);
                            println!(
                            "piece: {} | closed={} segs={} curves={} bbox={:.2}x{:.2}mm area={:.1}mm2 self_int={} valid={}",
                            qc.piece_name,
                            qc.is_closed,
                            qc.segment_count,
                            qc.curve_segment_count,
                            qc.bbox_width_mm,
                            qc.bbox_height_mm,
                            qc.area_mm2,
                            qc.self_intersecting,
                            qc.valid_for_draft_export
                        );
                            for w in &qc.warnings {
                                println!("  warning: {w}");
                            }
                            if !qc.valid_for_draft_export {
                                all_valid = false;
                            }
                        }
                        if all_valid {
                            ExitCode::SUCCESS
                        } else {
                            ExitCode::from(2)
                        }
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        ExitCode::from(2)
                    }
                }
            }
            None => {
                eprintln!("usage: scancad piece-qc <project.json>");
                ExitCode::from(1)
            }
        },
        Some("grade-pattern") => match (
            args.get(2),
            args.get(3),
            args.get(4),
            args.get(5),
            args.get(6),
        ) {
            (Some(out_dir), Some(base_sz), Some(sizes_csv), Some(dx_s), Some(dy_s)) => {
                let (Ok(dx_mm), Ok(dy_mm)) = (dx_s.parse::<f64>(), dy_s.parse::<f64>()) else {
                    eprintln!("error: dx_mm and dy_mm must be finite decimal numbers");
                    return ExitCode::from(1);
                };
                if !dx_mm.is_finite() || !dy_mm.is_finite() {
                    eprintln!("error: dx_mm and dy_mm must be finite");
                    return ExitCode::from(1);
                }
                let sizes: Vec<String> = sizes_csv
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                let Some(base_idx) = sizes.iter().position(|s| s.eq_ignore_ascii_case(base_sz))
                else {
                    eprintln!("error: base size '{base_sz}' must appear in '{sizes_csv}'");
                    return ExitCode::from(1);
                };
                let demo = build_synthetic_demo_project();
                let base_piece = &demo.pieces[0];
                let base_verts: Vec<WorldPointMm> = base_piece
                    .cut_boundary
                    .segments
                    .iter()
                    .map(|s| match s {
                        scancad_pattern_core::Segment::Line { start, .. }
                        | scancad_pattern_core::Segment::Cubic { start, .. } => *start,
                    })
                    .collect();
                if base_verts.len() < 3 {
                    eprintln!("error: base contour too small");
                    return ExitCode::from(2);
                }
                let dir = Path::new(out_dir);
                if let Err(e) = fs::create_dir_all(dir) {
                    eprintln!("error: cannot create '{out_dir}': {e}");
                    return ExitCode::from(2);
                }
                for (i, sz) in sizes.iter().enumerate() {
                    let step = i as f64 - base_idx as f64;
                    let spec = SizeGradeSpec {
                        base_size: base_sz.clone(),
                        target_size: sz.clone(),
                        rules: vec![
                            GradePointRule {
                                vertex_index: 1,
                                dx_mm: dx_mm * step,
                                dy_mm: 0.0,
                            },
                            GradePointRule {
                                vertex_index: 2,
                                dx_mm: dx_mm * step,
                                dy_mm: dy_mm * step,
                            },
                            GradePointRule {
                                vertex_index: 3,
                                dx_mm: 0.0,
                                dy_mm: dy_mm * step,
                            },
                        ],
                    };
                    let graded_verts = match apply_grade_spec(&base_verts, &spec) {
                        Ok(v) => v,
                        Err(e) => {
                            eprintln!("error: {e}");
                            return ExitCode::from(2);
                        }
                    };
                    let mut piece = base_piece.clone();
                    piece.id = format!("{}_{}", base_piece.id, sz);
                    piece.name = format!("{}_{}", base_piece.name, sz);
                    piece.size = sz.clone();
                    piece.cut_boundary =
                        scancad_pattern_core::ContourPath::from_polyline(&graded_verts, true);
                    let qc = evaluate_piece_qc(&piece);
                    if !qc.valid_for_draft_export {
                        eprintln!("error: graded size {sz} failed QC");
                        return ExitCode::from(2);
                    }
                    let mut proj = scancad_pattern_core::Project::new(
                        format!("graded_{sz}"),
                        format!("{} {sz}", base_piece.name),
                    );
                    proj.pieces.push(piece);
                    match export_draft_dxf(&proj, DxfDialect::Aama).and_then(|d| {
                        write_atomic(
                            &dir.join(format!("{}_{sz}.dxf", base_piece.name)),
                            d.dxf_ascii.as_bytes(),
                        )
                        .map_err(|e| e.to_string())
                    }) {
                        Ok(()) => println!(
                            "ok: size={sz} bbox={:.2}x{:.2}mm area={:.1}mm2 -> {}/{}_{sz}.dxf",
                            qc.bbox_width_mm,
                            qc.bbox_height_mm,
                            qc.area_mm2,
                            out_dir,
                            base_piece.name
                        ),
                        Err(e) => {
                            eprintln!("error: {e}");
                            return ExitCode::from(2);
                        }
                    }
                }
                ExitCode::SUCCESS
            }
            _ => {
                eprintln!("usage: scancad grade-pattern <out_dir> <base_size> <sizes_csv> <dx_mm> <dy_mm>");
                ExitCode::from(1)
            }
        },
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

fn cmd_list_cameras() -> ExitCode {
    #[cfg(target_os = "windows")]
    {
        match scancad_capture_windows::list_windows_uvc_cameras() {
            Ok(devs) => {
                if devs.is_empty() {
                    println!("uvc_cameras: 0 (no UVC camera connected)");
                } else {
                    for d in &devs {
                        println!("{} | {} | {}", d.id, d.display_name, d.backend);
                    }
                    println!("uvc_cameras: {}", devs.len());
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: UVC camera enumeration failed: {e:?}");
                ExitCode::from(2)
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        match scancad_capture_linux::list_linux_v4l2_cameras() {
            Ok(devs) => {
                if devs.is_empty() {
                    println!("v4l2_cameras: 0 (no V4L2 capture device connected)");
                } else {
                    for d in &devs {
                        println!("{} | {} | {}", d.id, d.display_name, d.backend);
                    }
                    println!("v4l2_cameras: {}", devs.len());
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: V4L2 camera enumeration failed: {e:?}");
                ExitCode::from(2)
            }
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        eprintln!(
            "unsupported: live camera enumeration is compiled for Windows/Linux targets. Use JPEG/PNG/MTP folder import."
        );
        ExitCode::from(3)
    }
}

fn cmd_batch_digitize(args: &[String]) -> ExitCode {
    let (Some(in_dir_str), Some(out_dir_str)) = (args.first(), args.get(1)) else {
        eprintln!(
            "usage: scancad batch-digitize <in_dir> <out_dir> [--dialect aama|astm|generic] [--mm-per-px <v>] [--polarity auto|dark-on-light|light-on-dark] [--no-norm]"
        );
        return ExitCode::from(1);
    };
    let in_dir = Path::new(in_dir_str);
    let out_dir = Path::new(out_dir_str);
    if !in_dir.is_dir() {
        eprintln!(
            "error: input directory '{}' does not exist",
            in_dir.display()
        );
        return ExitCode::from(2);
    }
    let mut dialect = DxfDialect::Aama;
    let mut options = DigitizeOptions::default();
    let mut i = 2usize;
    while i < args.len() {
        match args[i].as_str() {
            "--dialect" => {
                let Some(val) = args.get(i + 1) else {
                    eprintln!("error: missing value for --dialect");
                    return ExitCode::from(1);
                };
                dialect = match val.to_ascii_lowercase().as_str() {
                    "aama" => DxfDialect::Aama,
                    "astm" => DxfDialect::Astm,
                    "generic" => DxfDialect::Generic,
                    other => {
                        eprintln!("error: unknown dialect '{other}'");
                        return ExitCode::from(1);
                    }
                };
                i += 2;
            }
            "--mm-per-px" => {
                let Some(val) = args.get(i + 1) else {
                    eprintln!("error: missing value for --mm-per-px");
                    return ExitCode::from(1);
                };
                match val.parse::<f64>() {
                    Ok(v) if v.is_finite() && v > 0.0 => options.fallback_mm_per_px = v,
                    _ => {
                        eprintln!("error: invalid --mm-per-px '{val}'");
                        return ExitCode::from(1);
                    }
                }
                i += 2;
            }
            "--polarity" => {
                let Some(val) = args.get(i + 1) else {
                    eprintln!("error: missing value for --polarity");
                    return ExitCode::from(1);
                };
                match val.to_ascii_lowercase().as_str() {
                    "auto" => options.auto_polarity = true,
                    "dark-on-light" | "dark" => {
                        options.auto_polarity = false;
                        options.polarity = Polarity::DarkOnLight;
                    }
                    "light-on-dark" | "light" => {
                        options.auto_polarity = false;
                        options.polarity = Polarity::LightOnDark;
                    }
                    other => {
                        eprintln!("error: invalid --polarity '{other}'");
                        return ExitCode::from(1);
                    }
                }
                i += 2;
            }
            "--no-norm" => {
                options.apply_illumination_norm = false;
                i += 1;
            }
            other => {
                eprintln!("error: unknown flag '{other}'");
                return ExitCode::from(1);
            }
        }
    }
    if let Err(e) = fs::create_dir_all(out_dir) {
        eprintln!("error: failed to create '{}': {e}", out_dir.display());
        return ExitCode::from(2);
    }

    let entries = scan_image_import_folder(in_dir);
    let mut plan = BatchJobPlan::default();
    for (idx, ent) in entries.iter().enumerate() {
        let name = ent
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("item_{idx}"));
        plan.push(format!("batch_{}", idx + 1), name, ent.clone());
    }

    let cancel = CancelToken::new();
    let mut item_json = Vec::new();
    let done = run_batch_sequential(&mut plan, &cancel, |item| {
        let stem = item
            .source_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| item.id.clone());
        let res = digitize_image_file(&item.id, &stem, &item.source_path, None, &options)?;
        let item_dir = out_dir.join(&stem);
        fs::create_dir_all(&item_dir).map_err(|e| e.to_string())?;
        let dxf = export_draft_dxf(&res.project, dialect)?;
        let audit = audit_dxf_ascii(&dxf.dxf_ascii, Some(dialect));
        let proj_json = scancad_project_store::serialize_project_full(&res.project);
        write_atomic(&item_dir.join("project.json"), proj_json.as_bytes())
            .map_err(|e| e.to_string())?;
        let dxf_name = format!("pattern_{}.dxf", dialect.as_str().to_ascii_lowercase());
        write_atomic(&item_dir.join(&dxf_name), dxf.dxf_ascii.as_bytes())
            .map_err(|e| e.to_string())?;
        item_json.push(format!(
            "    {{\"file\":\"{}\",\"pieces\":{},\"dxf_audit_valid\":{}}}",
            item.label.replace('"', "\\\""),
            res.project.pieces.len(),
            audit.valid
        ));
        Ok(())
    });

    let failed = plan.failed_count();
    let summary = format!(
        "{{\n  \"total\": {},\n  \"completed\": {},\n  \"failed\": {},\n  \"dialect\": \"{}\",\n  \"results\": [\n{}\n  ]\n}}\n",
        plan.items.len(),
        done,
        failed,
        dialect.as_str(),
        item_json.join(",\n")
    );
    if let Err(e) = write_atomic(&out_dir.join("batch_summary.json"), summary.as_bytes()) {
        eprintln!("error: failed writing batch_summary.json: {e}");
        return ExitCode::from(2);
    }
    println!(
        "ok: batch-digitize completed {done}/{} file(s) ({failed} failed) -> '{}'",
        plan.items.len(),
        out_dir.display()
    );
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    }
}

fn cmd_list_mtp_devices() -> ExitCode {
    #[cfg(target_os = "windows")]
    {
        match scancad_capture_windows::list_windows_mtp_devices() {
            Ok(devs) => {
                if devs.is_empty() {
                    println!(
                        "mtp_devices: 0 (connect Samsung Galaxy M20 via USB and choose File transfer / MTP)"
                    );
                } else {
                    for d in &devs {
                        println!(
                            "{} | {} | {} | {} | samsung={}",
                            d.id,
                            d.friendly_name,
                            d.manufacturer,
                            d.description,
                            d.is_samsung_galaxy
                        );
                    }
                    println!("mtp_devices: {}", devs.len());
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: WPD/MTP enumeration failed: {e:?}");
                ExitCode::from(2)
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        eprintln!(
            "unsupported: Windows Portable Devices (WPD/MTP) discovery is compiled for Windows targets. Use 'scancad import-mtp-folder <src> <dest>' on a mounted folder."
        );
        ExitCode::from(3)
    }
}

fn cmd_import_mtp_folder(src: &str, dest: &str) -> ExitCode {
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let report = match import_folder_immutably(
        Path::new(src),
        Path::new(dest),
        &MtpImportOptions::default(),
        &cancel,
    ) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: MTP folder import failed: {e}");
            return ExitCode::from(2);
        }
    };
    for rec in &report.imported {
        println!(
            "COPIED | {} -> {} | {} bytes | sha256={}",
            rec.source_path.display(),
            rec.dest_path.display(),
            rec.byte_count,
            rec.sha256_hex
        );
    }
    for dup in &report.skipped_duplicates {
        println!("DUPLICATE | {}", dup.display());
    }
    for (p, reason) in &report.rejected {
        println!("REJECTED | {} ({reason})", p.display());
    }
    println!(
        "summary: imported={} duplicates={} rejected={} cancelled={}",
        report.imported.len(),
        report.skipped_duplicates.len(),
        report.rejected.len(),
        report.cancelled
    );
    ExitCode::SUCCESS
}

fn parse_correspondences_arg(raw: &str) -> Result<Vec<(PixelPoint, WorldPointMm)>, String> {
    let mut pairs = Vec::new();
    for entry in raw.split(';') {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let (lhs, rhs) = entry
            .split_once('=')
            .ok_or_else(|| format!("Invalid correspondence '{entry}' (expected px,py=wx,wy)."))?;
        let (px_s, py_s) = lhs
            .split_once(',')
            .ok_or_else(|| format!("Invalid pixel pair '{lhs}' (expected px,py)."))?;
        let (wx_s, wy_s) = rhs
            .split_once(',')
            .ok_or_else(|| format!("Invalid world pair '{rhs}' (expected wx,wy)."))?;
        let px: f64 = px_s
            .trim()
            .parse()
            .map_err(|_| format!("Invalid px '{px_s}'."))?;
        let py: f64 = py_s
            .trim()
            .parse()
            .map_err(|_| format!("Invalid py '{py_s}'."))?;
        let wx: f64 = wx_s
            .trim()
            .parse()
            .map_err(|_| format!("Invalid wx '{wx_s}'."))?;
        let wy: f64 = wy_s
            .trim()
            .parse()
            .map_err(|_| format!("Invalid wy '{wy_s}'."))?;
        let pp = PixelPoint::new(px, py).ok_or("Non-finite pixel coordinate.")?;
        let wp = WorldPointMm::new(wx, wy).ok_or("Non-finite world coordinate.")?;
        pairs.push((pp, wp));
    }
    if pairs.len() < 4 {
        return Err(format!(
            "Need at least 4 correspondence pairs for planar homography (got {}).",
            pairs.len()
        ));
    }
    Ok(pairs)
}

fn cmd_audit_dxf(args: &[String]) -> ExitCode {
    let Some(path_str) = args.first() else {
        eprintln!("usage: scancad audit-dxf <file.dxf> [--dialect aama|astm|generic] [--json]");
        return ExitCode::from(1);
    };
    let mut dialect: Option<DxfDialect> = None;
    let mut as_json = false;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--dialect" => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("error: missing value for --dialect");
                    return ExitCode::from(1);
                };
                dialect = match v.to_ascii_lowercase().as_str() {
                    "aama" => Some(DxfDialect::Aama),
                    "astm" => Some(DxfDialect::Astm),
                    "generic" => Some(DxfDialect::Generic),
                    other => {
                        eprintln!("error: unknown dialect '{other}' (expected aama|astm|generic)");
                        return ExitCode::from(1);
                    }
                };
                i += 2;
            }
            "--json" => {
                as_json = true;
                i += 1;
            }
            other => {
                eprintln!("error: unknown flag '{other}'");
                return ExitCode::from(1);
            }
        }
    }
    let content = match fs::read_to_string(path_str) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: failed to read '{path_str}': {e}");
            return ExitCode::from(2);
        }
    };
    let report = audit_dxf_ascii(&content, dialect);
    if as_json {
        println!("{}", report.to_json());
    } else {
        println!(
            "{}: valid={} acadver={:?} insunits={:?} blocks={} inserts={} closed_polylines={} lines={} circles={} text={} errors={} warnings={}",
            path_str,
            report.valid,
            report.acadver,
            report.insunits,
            report.blocks.len(),
            report.inserts.len(),
            report.closed_polyline_count,
            report.line_count,
            report.circle_count,
            report.text_count,
            report.errors.len(),
            report.warnings.len(),
        );
        if let Some((mnx, mny, mxx, mxy)) = report.world_bounds_mm {
            println!(
                "world_bounds_mm: [{mnx:.4}, {mny:.4}] .. [{mxx:.4}, {mxy:.4}] ({:.4} x {:.4} mm)",
                mxx - mnx,
                mxy - mny
            );
        }
        for e in &report.errors {
            eprintln!("  ERROR: {e}");
        }
        for w in &report.warnings {
            println!("  WARN: {w}");
        }
        println!("note: {}", report.note);
    }
    if report.valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    }
}

fn parse_roi_arg(raw: &str) -> Result<RoiRectPx, String> {
    let parts: Vec<&str> = raw.split(',').map(|s| s.trim()).collect();
    if parts.len() != 4 {
        return Err(format!("Invalid --roi '{raw}' (expected x,y,w,h)."));
    }
    let parse_u = |s: &str, name: &str| {
        s.parse::<usize>()
            .map_err(|_| format!("Invalid ROI {name} '{s}'."))
    };
    Ok(RoiRectPx {
        x: parse_u(parts[0], "x")?,
        y: parse_u(parts[1], "y")?,
        width: parse_u(parts[2], "width")?,
        height: parse_u(parts[3], "height")?,
    })
}

fn parse_board_mm_arg(raw: &str) -> Result<(f64, f64), String> {
    let (w_s, h_s) = raw
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("Invalid --board-mm '{raw}' (expected WxH, e.g. 600x400)."))?;
    let w: f64 = w_s
        .trim()
        .parse()
        .map_err(|_| format!("Invalid board width '{w_s}'."))?;
    let h: f64 = h_s
        .trim()
        .parse()
        .map_err(|_| format!("Invalid board height '{h_s}'."))?;
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return Err("Board dimensions must be positive finite millimetres.".to_string());
    }
    Ok((w, h))
}

fn cmd_digitize_image(args: &[String]) -> ExitCode {
    if args.len() < 2 {
        eprintln!(
            "usage: scancad digitize-image <input.jpg|png|pgm> <out_dir> [--dialect aama|astm|generic] [--mm-per-px <val>] [--correspondences \"px,py=wx,wy;...\"] [--board-mm WxH] [--polarity auto|dark-on-light|light-on-dark] [--roi x,y,w,h] [--no-norm]"
        );
        return ExitCode::from(1);
    }
    let in_path = Path::new(&args[0]);
    let out_dir = Path::new(&args[1]);
    let mut dialect = DxfDialect::Aama;
    let mut options = DigitizeOptions::default();
    let mut corr_arg: Option<String> = None;
    let mut board_mm: Option<(f64, f64)> = None;

    let mut i = 2usize;
    while i < args.len() {
        match args[i].as_str() {
            "--dialect" => {
                let Some(val) = args.get(i + 1) else {
                    eprintln!("error: missing value for --dialect");
                    return ExitCode::from(1);
                };
                dialect = match val.to_ascii_lowercase().as_str() {
                    "aama" => DxfDialect::Aama,
                    "astm" => DxfDialect::Astm,
                    "generic" => DxfDialect::Generic,
                    other => {
                        eprintln!("error: unknown dialect '{other}' (expected aama|astm|generic)");
                        return ExitCode::from(1);
                    }
                };
                i += 2;
            }
            "--mm-per-px" => {
                let Some(val) = args.get(i + 1) else {
                    eprintln!("error: missing value for --mm-per-px");
                    return ExitCode::from(1);
                };
                match val.parse::<f64>() {
                    Ok(v) if v.is_finite() && v > 0.0 => options.fallback_mm_per_px = v,
                    _ => {
                        eprintln!("error: invalid --mm-per-px value '{val}' (must be > 0)");
                        return ExitCode::from(1);
                    }
                }
                i += 2;
            }
            "--correspondences" => {
                let Some(val) = args.get(i + 1) else {
                    eprintln!("error: missing value for --correspondences");
                    return ExitCode::from(1);
                };
                corr_arg = Some(val.clone());
                i += 2;
            }
            "--board-mm" => {
                let Some(val) = args.get(i + 1) else {
                    eprintln!("error: missing value for --board-mm");
                    return ExitCode::from(1);
                };
                match parse_board_mm_arg(val) {
                    Ok(dims) => board_mm = Some(dims),
                    Err(e) => {
                        eprintln!("error: {e}");
                        return ExitCode::from(1);
                    }
                }
                i += 2;
            }
            "--polarity" => {
                let Some(val) = args.get(i + 1) else {
                    eprintln!("error: missing value for --polarity");
                    return ExitCode::from(1);
                };
                match val.to_ascii_lowercase().as_str() {
                    "auto" => options.auto_polarity = true,
                    "dark-on-light" | "dark" => {
                        options.auto_polarity = false;
                        options.polarity = Polarity::DarkOnLight;
                    }
                    "light-on-dark" | "light" => {
                        options.auto_polarity = false;
                        options.polarity = Polarity::LightOnDark;
                    }
                    other => {
                        eprintln!("error: invalid --polarity '{other}' (expected auto|dark-on-light|light-on-dark)");
                        return ExitCode::from(1);
                    }
                }
                i += 2;
            }
            "--roi" => {
                let Some(val) = args.get(i + 1) else {
                    eprintln!("error: missing value for --roi");
                    return ExitCode::from(1);
                };
                match parse_roi_arg(val) {
                    Ok(r) => options.roi = Some(r),
                    Err(e) => {
                        eprintln!("error: {e}");
                        return ExitCode::from(1);
                    }
                }
                i += 2;
            }
            "--no-norm" => {
                options.apply_illumination_norm = false;
                i += 1;
            }
            other => {
                eprintln!("error: unknown flag '{other}'");
                return ExitCode::from(1);
            }
        }
    }

    let transform = match (corr_arg, board_mm) {
        (Some(raw), _) => match parse_correspondences_arg(&raw) {
            Ok(pairs) => {
                let tr = solve_homography_least_squares(
                    "cli_homog_1",
                    Some("src_1".into()),
                    &pairs,
                    &[],
                );
                if tr.homography_pixel_to_world.is_none() {
                    eprintln!("error: homography solve failed: {}", tr.reason);
                    return ExitCode::from(2);
                }
                Some(tr)
            }
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(1);
            }
        },
        (None, Some((bw, bh))) => {
            let decoded = match decode_image_file_to_grayscale(in_path) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            };
            match solve_homography_from_four_fiducials(
                "cli_auto_fid_1",
                Some("src_1".into()),
                &decoded.gray,
                decoded.width as usize,
                decoded.height as usize,
                bw,
                bh,
                70,
                12,
                4000,
                &[],
            ) {
                Ok(tr) => Some(tr),
                Err(e) => {
                    eprintln!("error: auto-fiducial calibration failed: {e}");
                    return ExitCode::from(2);
                }
            }
        }
        (None, None) => None,
    };

    let stem = in_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "digitized_photo".to_string());

    let res = match digitize_image_file(format!("img_{stem}"), &stem, in_path, transform, &options)
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };

    if let Err(e) = fs::create_dir_all(out_dir) {
        eprintln!("error: failed to create '{}': {e}", out_dir.display());
        return ExitCode::from(2);
    }

    let dxf = match export_draft_dxf(&res.project, dialect) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: DXF export failed: {e}");
            return ExitCode::from(2);
        }
    };
    let dxf_audit = audit_dxf_ascii(&dxf.dxf_ascii, Some(dialect));
    let loss = build_loss_report(&res.project, &dxf.report, &dxf.findings);
    let proj_json = scancad_project_store::serialize_project_full(&res.project);
    let dxf_name = format!("pattern_{}.dxf", dialect.as_str().to_ascii_lowercase());

    let max_fit_err = res
        .curve_fit_reports
        .iter()
        .map(|r| r.max_error_mm)
        .fold(0.0_f64, f64::max);
    let max_rms_err = res
        .curve_fit_reports
        .iter()
        .map(|r| r.rms_error_mm)
        .fold(0.0_f64, f64::max);
    let total_holes: usize = res.project.pieces.iter().map(|p| p.holes.len()).sum();
    let total_notches: usize = res.project.pieces.iter().map(|p| p.notches.len()).sum();
    let total_drills: usize = res
        .project
        .pieces
        .iter()
        .map(|p| p.drill_points.len())
        .sum();
    let total_grains: usize = res
        .project
        .pieces
        .iter()
        .filter(|p| p.grain_line.is_some())
        .count();
    let src = res.project.sources.first();
    let summary_json = format!(
        "{{\n  \"mime_type\": \"{}\",\n  \"raw_width_px\": {},\n  \"raw_height_px\": {},\n  \"oriented_width_px\": {},\n  \"oriented_height_px\": {},\n  \"exif_orientation\": {},\n  \"sha256_hex\": \"{}\",\n  \"threshold_used\": {},\n  \"polarity_used\": \"{:?}\",\n  \"quality_overall_pass\": {},\n  \"detected_fiducials_px\": {},\n  \"rejected_noise_count\": {},\n  \"piece_count\": {},\n  \"hole_count\": {},\n  \"notch_proposals\": {},\n  \"drill_proposals\": {},\n  \"grainline_proposals\": {},\n  \"curve_fit_max_error_mm\": {:.4},\n  \"curve_fit_max_rms_mm\": {:.4},\n  \"export_label\": \"{}\",\n  \"dxf_dialect\": \"{}\",\n  \"dxf_audit_valid\": {},\n  \"workflow_state\": \"{:?}\",\n  \"warnings_count\": {}\n}}\n",
        src.map(|s| s.mime_type.as_str()).unwrap_or("unknown"),
        src.map(|s| s.original_width_px).unwrap_or(0),
        src.map(|s| s.original_height_px).unwrap_or(0),
        src.map(|s| s.normalized_width_px).unwrap_or(0),
        src.map(|s| s.normalized_height_px).unwrap_or(0),
        src.map(|s| s.exif_orientation).unwrap_or(1),
        src.map(|s| s.sha256_hex.as_str()).unwrap_or(""),
        res.threshold_used,
        res.polarity_used,
        res.quality_report.overall_pass,
        res.detected_fiducials_px,
        res.rejected_noise_count,
        res.project.pieces.len(),
        total_holes,
        total_notches,
        total_drills,
        total_grains,
        max_fit_err,
        max_rms_err,
        dxf.report.export_label.as_str(),
        dialect.as_str(),
        dxf_audit.valid,
        res.project.workflow_state,
        res.project.warnings.len(),
    );

    let qc_json = format_qc_report_json(&loss);
    let qc_md = format_qc_report_md(&loss);
    let audit_json = dxf_audit.to_json();
    let outputs = [
        ("project.json", proj_json.as_bytes()),
        (dxf_name.as_str(), dxf.dxf_ascii.as_bytes()),
        ("dxf_audit.json", audit_json.as_bytes()),
        ("qc_report.json", qc_json.as_bytes()),
        ("qc_report.md", qc_md.as_bytes()),
        ("digitize_summary.json", summary_json.as_bytes()),
    ];
    for (fname, bytes) in outputs {
        let dst = out_dir.join(fname);
        if let Err(e) = write_atomic(&dst, bytes) {
            eprintln!("error: failed writing '{}': {e}", dst.display());
            return ExitCode::from(2);
        }
    }

    println!(
        "ok: digitized {} piece(s) (polarity={:?}, holes={total_holes}, notches={total_notches}, drills={total_drills}, grains={total_grains}, max_fit={max_fit_err:.3}mm, rms={max_rms_err:.3}mm, dxf_audit={}, label={}) -> '{}'",
        res.project.pieces.len(),
        res.polarity_used,
        dxf_audit.valid,
        dxf.report.export_label.as_str(),
        out_dir.display()
    );
    if dxf_audit.valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    }
}
