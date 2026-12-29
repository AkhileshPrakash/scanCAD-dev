# Windows Native Build Instructions (MSVC)

1. Install **Visual Studio Build Tools** with "Desktop development with C++".
2. Install Rust `1.100.1`:
   ```powershell
   rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy
   rustup default 1.100.1
   ```
3. Build release binaries:
   ```powershell
   cargo build --locked --release -p scancad-cli -p scancad-desktop --features gui-eframe
   ```
4. Verify tests (incl. camera recovery and headless GUI):
   ```powershell
   cargo test --locked --workspace
   cargo test --locked -p scancad-desktop --features gui-eframe -- --test-threads=1 --nocapture
   ```
5. Build NSIS installer (install NSIS 3.08+ first):
   ```powershell
   makensis /DVERSION=0.1.0-alpha.0 /DOUT_DIR=dist /DTARGET_DIR=target\release packaging\windows\scancad_setup.nsi.template
   ```
6. Package portable zip using `packaging\windows\package_portable.ps1`.
