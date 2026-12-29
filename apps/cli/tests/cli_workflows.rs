use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin_path() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_scancad"))
}

fn temp_dir(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("scancad_cli_test_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).expect("create temp dir");
    p
}

#[test]
fn version_doctor_contrast_and_m20_guide_succeed() {
    for sub in ["version", "doctor", "check-contrast", "m20-guide"] {
        let out = Command::new(bin_path()).arg(sub).output().expect("run");
        assert!(out.status.success(), "{sub} failed: {:?}", out);
    }
}

#[test]
fn demo_exports_and_audit_dxf_roundtrip() {
    let dir = temp_dir("exports");
    let dxf_aama = dir.join("demo_aama.dxf");
    let dxf_astm = dir.join("demo_astm.dxf");
    let dxf_gen = dir.join("demo_generic.dxf");
    let svg = dir.join("demo.svg");
    let pdf = dir.join("demo.pdf");
    let png = dir.join("demo.png");
    let csv = dir.join("demo.csv");
    let qc_json = dir.join("qc.json");
    let digitize = dir.join("dig.json");
    let charuco = dir.join("charuco.svg");
    let target = dir.join("target.svg");

    let cases: Vec<Vec<String>> = vec![
        vec!["demo-export", "aama", dxf_aama.to_str().unwrap()],
        vec!["demo-export", "astm", dxf_astm.to_str().unwrap()],
        vec!["demo-export", "generic", dxf_gen.to_str().unwrap()],
        vec!["demo-svg", svg.to_str().unwrap()],
        vec!["demo-pdf", "full", pdf.to_str().unwrap()],
        vec!["demo-png", png.to_str().unwrap()],
        vec!["demo-csv", csv.to_str().unwrap()],
        vec!["qc-report", "json", qc_json.to_str().unwrap()],
        vec!["digitize-demo", digitize.to_str().unwrap()],
        vec!["generate-charuco", charuco.to_str().unwrap()],
        vec!["generate-target", target.to_str().unwrap()],
    ]
    .into_iter()
    .map(|v| v.into_iter().map(String::from).collect())
    .collect();

    for args in cases {
        let out = Command::new(bin_path()).args(&args).output().expect("run");
        assert!(
            out.status.success(),
            "args={args:?} stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    // Valid DXF passes audit-dxf
    let audit_ok = Command::new(bin_path())
        .args(["audit-dxf", dxf_aama.to_str().unwrap(), "--dialect", "aama"])
        .output()
        .expect("audit ok");
    assert!(audit_ok.status.success());

    // Corrupt DXF exits with code 2
    let bad = dir.join("bad.dxf");
    fs::write(&bad, "NOT_A_VALID_DXF\n").unwrap();
    let audit_bad = Command::new(bin_path())
        .args(["audit-dxf", bad.to_str().unwrap()])
        .output()
        .expect("audit bad");
    assert_eq!(audit_bad.status.code(), Some(2));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn batch_digitize_and_mtp_import_work_on_synthetic_pgm_and_png() {
    let dir = temp_dir("batch");
    let src = dir.join("src");
    let out_dir = dir.join("out");
    let mtp_dst = dir.join("mtp_dest");
    fs::create_dir_all(&src).unwrap();

    // Write valid P5 PGM synthetic pattern rectangle
    let w = 80usize;
    let h = 60usize;
    let mut pgm = format!("P5\n{w} {h}\n255\n").into_bytes();
    for y in 0..h {
        for x in 0..w {
            let inside = (15..65).contains(&x) && (10..50).contains(&y);
            pgm.push(if inside { 25 } else { 235 });
        }
    }
    fs::write(src.join("sample_panel.pgm"), &pgm).unwrap();

    let batch_out = Command::new(bin_path())
        .args([
            "batch-digitize",
            src.to_str().unwrap(),
            out_dir.to_str().unwrap(),
            "--dialect",
            "aama",
            "--no-norm",
        ])
        .output()
        .expect("batch run");
    assert!(
        batch_out.status.success(),
        "batch failed: {}",
        String::from_utf8_lossy(&batch_out.stderr)
    );
    assert!(out_dir.join("batch_summary.json").exists());

    let mtp_out = Command::new(bin_path())
        .args([
            "import-mtp-folder",
            src.to_str().unwrap(),
            mtp_dst.to_str().unwrap(),
        ])
        .output()
        .expect("mtp run");
    assert!(mtp_out.status.success());

    // Unknown command returns exit code 1
    let unk = Command::new(bin_path())
        .arg("no-such-command")
        .output()
        .expect("unk");
    assert_eq!(unk.status.code(), Some(1));

    let _ = fs::remove_dir_all(&dir);
}
