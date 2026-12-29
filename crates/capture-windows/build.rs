fn main() {
    println!("cargo:rerun-if-changed=csrc/win_mf_camera.c");
    println!("cargo:rerun-if-changed=csrc/win_wpd_mtp.c");

    // Check CARGO_CFG_TARGET_OS (not #[cfg(target_os = "windows")]) so Linux -> Windows
    // cross-compilation compiles and links the real Win32 Media Foundation and WPD adapters.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    cc::Build::new()
        .file("csrc/win_mf_camera.c")
        .file("csrc/win_wpd_mtp.c")
        .define("UNICODE", None)
        .define("_UNICODE", None)
        .define("COBJMACROS", None)
        .define("WIN32_LEAN_AND_MEAN", None)
        .flag_if_supported("-std=c11")
        .flag_if_supported("-Wall")
        .flag_if_supported("-Wextra")
        .warnings(true)
        .compile("scancad_win_capture");

    for lib in [
        "ole32",
        "oleaut32",
        "mfplat",
        "mf",
        "mfreadwrite",
        "mfuuid",
        "uuid",
        "portabledeviceguids",
    ] {
        println!("cargo:rustc-link-lib={lib}");
    }
}
