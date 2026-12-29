# USB Camera Hardware Test Checklist (Linux V4L2 / Windows Media Foundation)
- [ ] Confirm camera appears in GUI **Camera/Import -> Discover**.
- [ ] Switch between 480p / 720p / 1080p supported modes.
- [ ] Start live preview, confirm smooth non-blocking UI and low CPU/RAM.
- [ ] Capture still image -> send to Calibration -> send to Digitize.
- [ ] Physically unplug & replug USB cable during preview -> verify Reconnecting status & recovery.
- [ ] Stop preview cleanly -> confirm LED turns off and camera is released for other apps.
