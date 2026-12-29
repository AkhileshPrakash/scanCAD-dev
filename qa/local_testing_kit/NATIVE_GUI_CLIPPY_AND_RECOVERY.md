# Native GUI-Feature Clippy & Camera Recovery Diagnostic
Run natively on Ubuntu (deferred because AI Studio sandbox froze on `wayland-backend`/`wayland-protocols` under `cargo clippy`):
```bash
cargo clippy --locked -p scancad-desktop --features gui-eframe --all-targets -- -D warnings
cargo test --locked -p scancad-desktop --features gui-eframe camera_live::tests::stream_recovers_from_transient_disconnect_and_saves_pgm -- --exact --test-threads=1 --nocapture
cargo test --locked -p scancad-desktop --features gui-eframe -- --test-threads=1 --nocapture
```
Record exact output, timing, and pass/fail counts.
