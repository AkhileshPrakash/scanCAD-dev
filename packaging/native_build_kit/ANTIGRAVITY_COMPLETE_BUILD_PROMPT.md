# Antigravity Complete Verification Prompt — scanCAD by Nexvora

Continue from `scanCAD-Complete-Source.zip` and the distributed installers in `01-Windows/` and `02-Ubuntu/`.
Never restart or rewrite the repository.

1. Run `08-Local-Testing/UBUNTU_INSTALLATION_CHECKLIST.md` on the actual `.deb` and portable tarball.
2. Execute `cargo clippy --locked -p scancad-desktop --features gui-eframe --all-targets -- -D warnings` natively (deferred from sandbox).
3. Test physical USB webcam preview, resolution switch, disconnect/reconnect recovery, still capture, calibration, and digitization.
4. Test Samsung Galaxy M20 USB MTP folder import (confirm explicitly that MTP is folder import, NOT live phone streaming).
5. Print `charuco_DICT_4X4_50_board.svg` at 100% scale, verify the 100.0 mm check bar with a physical ruler/caliper, calibrate camera, and log reprojection error & drift check.
6. On Windows laptop (8 GB RAM), run `08-Local-Testing/WINDOWS_INSTALLATION_CHECKLIST.md`, test `scanCAD-Windows-x64-Setup.exe` and `scanCAD-Windows-x64-Portable.zip`, and test Media Foundation webcam capture.
7. Import `10-Optitex-Acceptance/` DXFs into licensed Optitex PDS 25 (if available) and fill out `OPTITEX_PDS25_WORKSHEET.md`.
8. Collect all logs, screenshots, and measured timings into a single QA verification report with honest PASS/FAIL/NOT VERIFIED labels.
