# Samsung Galaxy M20 USB MTP Test Checklist
**Note:** USB MTP provides **folder image import**, NOT live phone camera streaming.
- [ ] Connect Galaxy M20 via USB cable, unlock screen, select **File transfer (MTP)**.
- [ ] Confirm DCIM/Camera folder mounts on OS.
- [ ] Run `scancad list-mtp-devices` (Windows WPD) or import mounted folder via GUI / `scancad import-mtp-folder`.
- [ ] Verify imported photos are immutable copies with SHA-256 verification and EXIF orientation restored.
- [ ] Confirm original photos on phone are never modified or deleted.
