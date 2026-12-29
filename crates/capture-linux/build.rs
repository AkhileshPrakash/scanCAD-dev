fn main() {
    println!("cargo:rerun-if-changed=csrc/linux_v4l2.c");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        cc::Build::new()
            .file("csrc/linux_v4l2.c")
            .flag_if_supported("-std=c11")
            .flag_if_supported("-Wall")
            .flag_if_supported("-Wextra")
            .compile("scancad_linux_v4l2");
    }
}
