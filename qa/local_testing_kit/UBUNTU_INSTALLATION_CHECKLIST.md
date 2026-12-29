# Ubuntu Installation Checklist (i3-10100, UHD 630, 16 GB RAM)
- [ ] Verify SHA-256 of `scanCAD-Ubuntu-amd64.deb` and `scanCAD-Ubuntu-x86_64-Portable.tar.gz`.
- [ ] Install with `sudo apt install ./scanCAD-Ubuntu-amd64.deb`.
- [ ] Verify `scancad doctor` and `scancad version` work from terminal.
- [ ] Launch `scanCAD` from desktop launcher on BOTH **X11** and **Wayland** sessions.
- [ ] Verify all 11 GUI screens open and respond smoothly.
- [ ] Verify portable tarball runs via `./run_scancad.sh`.
- [ ] Remove with `sudo apt remove scancad` and confirm user project folders remain intact.
