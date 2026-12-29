# Codex Complete Native Build & Verification Prompt — scanCAD by Nexvora

You are running on the owner's native Ubuntu desktop (Intel Core i3-10100, UHD 630, 16 GB RAM).
Extract `scanCAD-Complete-Source.zip` and work inside `scanCAD/`.

1. Verify Rust `1.100.1` (`rust-toolchain.toml`), `rustfmt`, `clippy`, `x86_64-pc-windows-gnullvm`, `makensis`, and `ezdxf` (isolated venv `.venv-qa`).
2. Run **native GUI-feature Clippy** (which was `BLOCKED BY ENVIRONMENT` in the AI Studio sandbox):
   `cargo clippy --locked -p scancad-desktop --features gui-eframe --all-targets -- -D warnings`
3. Run full test suites:
   - `cargo fmt --all --check`
   - `cargo test --locked --workspace`
   - `cargo test --locked -p scancad-desktop --features gui-eframe -- --test-threads=1 --nocapture`
   - Record all 7 checkpoints of `camera_live::tests::stream_recovers_from_transient_disconnect_and_saves_pgm`.
4. Run `corpus_and_bench` (`--corpus` and `--bench-res 2mp|8mp|12mp|batch`) and record actual i3-10100 timings and RSS.
5. Rebuild native Ubuntu release (`scancad`, `scancad-desktop --features gui-eframe`) and verify `ldd` and live GUI startup on X11 and Wayland.
6. Re-package `.deb` and `.tar.gz`, verify `dpkg -i`, launch app, test `scancad doctor`, and uninstall confirming user projects remain intact.
7. Report exact pass/fail counts, any warnings/errors, and hardware timings. Do NOT fabricate hardware camera or Optitex PDS 25 results.
