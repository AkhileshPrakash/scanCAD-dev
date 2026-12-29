# Ubuntu Packaging (22.04 / 24.04 amd64) — scanCAD by Nexvora

Status: **`SCRIPTS_READY_CI_QUALIFIED_TEMPLATE`** (clean OS install/launch smoke runs on local Ubuntu runner or GitHub Actions `ubuntu-22.04` / `ubuntu-24.04`).

## Artifacts
- `.deb` package: `dist/scancad_<version>_amd64.deb` (`packaging/linux/build_deb.sh`)
  - Declares universal `Depends: libc6, libgcc-s1`
  - Installs `/usr/local/bin/scancad`, `/usr/local/bin/scancad-desktop`, `/usr/share/applications/scancad.desktop`, and docs under `/usr/share/doc/scancad/`
  - Supports `TARGET_DIR` and `OUT_DIR` overrides
- Portable tarball: `dist/scanCAD-<version>-linux-x86_64-portable.tar.gz` (`packaging/linux/build_portable_tarball.sh`)
- Reproducible source bundle: `dist/scanCAD-<version>-source.tar.gz` (`scripts/export_source_bundle.sh`)
- Strictly excludes AI Studio container preview files (`package.json`, `scripts/preview_status.mjs`, `metadata.json`), `.git/`, `target/`, `dist/`, and `node_modules/`.

## Run Qualification Locally
```bash
# Full Ubuntu qualification (pinned Rust 1.100.1 from rust-toolchain.toml)
SCANCAD_VERSION=0.1.0-alpha.0 SCANCAD_RUN_DEB_SMOKE=1 bash scripts/qualify_local.sh
```
Check `dist/SHA256SUMS.txt` and `dist/qualification-evidence/`. Clean `.deb` install, X11/Wayland launch, OpenCV 4.x, and Optitex PDS 25 remain `NOT_RUN` until executed on a local Ubuntu host.
