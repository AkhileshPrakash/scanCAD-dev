# Windows Installation Checklist (x64, 8 GB RAM Laptop)
- [ ] Verify SHA-256 of `scanCAD-Windows-x64-Setup.exe` and `scanCAD-Windows-x64-Portable.zip` against `SHA256SUMS.txt`.
- [ ] Run `scanCAD-Windows-x64-Setup.exe` (note SmartScreen status; unsigned preview binary expected).
- [ ] Verify Start Menu (`Nexvora -> scanCAD`) and optional Desktop shortcut launch `scancad-desktop.exe`.
- [ ] Verify `scancad.exe --help` and `scancad.exe doctor` run in PowerShell with zero missing DLL errors.
- [ ] Verify portable zip launches cleanly without installation and without Rust/Python/Node installed.
- [ ] Create a sample project, then uninstall via Settings -> Apps; confirm user project files & settings remain untouched.
