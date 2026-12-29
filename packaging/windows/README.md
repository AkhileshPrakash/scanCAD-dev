# Windows x64 Packaging (MSVC) — scanCAD by Nexvora

Status: **`SCRIPTS_FIXED_UNVERIFIED_ON_WINDOWS`** (`scancad-cli.exe` -> `scancad.exe` fixed in BUG-021; native Windows build, NSIS compile, and clean install/uninstall smoke remain `NOT_RUN` until run on Windows 10/11 or GitHub Actions `windows-latest`).

## Artifacts
- Portable ZIP: `dist/scanCAD-<version>-windows-x64-portable.zip` (`packaging/windows/package_portable.ps1`)
  - Includes `scancad.exe`, `scancad-desktop.exe` (when built with `--features gui-eframe`), `LICENSE`, `NOTICE`, `AUTHORS`, `TRADEMARKS.md`, `README.md`, `BRANDING.md`, and `qa\OPTITEX_PDS25_WORKSHEET.md`.
  - Automatically writes `<zip>.sha256`.
- NSIS Installer: `dist/scanCAD-<version>-x64-setup.exe` (`packaging/windows/scancad_setup.nsi.template`)
  - Supports `/DVERSION=...`, `/DOUT_DIR=...`, `/DTARGET_DIR=...`.
  - Registers Add/Remove Programs (`HKLM\...\Uninstall\Nexvora.scanCAD`).
  - Uninstall preserves user project folders, backups, and `%APPDATA%` settings.
- Strictly excludes AI Studio container preview files (`package.json`, `scripts/preview_status.mjs`, `metadata.json`).

## Run Qualification Locally (PowerShell)
```powershell
powershell -ExecutionPolicy Bypass -File scripts\qualify_local.ps1 -Version "0.1.0-alpha.0" -RunNsisSmoke
```
Check `dist\SHA256SUMS-windows.txt` and `dist\qualification-evidence-windows\`.
