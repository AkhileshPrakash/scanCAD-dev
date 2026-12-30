# Camera Simulator QA Laboratory (12 Synthetic Profiles)

`scancad-camera-quality::simulator` models **12 synthetic camera profiles** (clearly synthetic — NEVER physical camera proof):
1. `samsung_galaxy_m20` (rear 13MP scaled proxy, EXIF 6)
2. `older_android_phone` (8MP proxy, higher noise/blur)
3. `modern_android_phone` (12MP binned proxy)
4. `dslr_camera` (APS-C 3:2)
5. `mirrorless_camera` (Full-frame 3:2)
6. `usb_webcam` (720p UVC fixed-focus)
7. `small_board_camera` (M12 wide-angle lens, strong barrel `k1 = -0.14`)
8. `fixed_focus_camera` (soft edges, 2 blur passes)
9. `wide_angle_camera` (strong barrel `k1 = -0.18`)
10. `high_resolution_camera` (crisp studio reference)
11. `document_camera` (overhead 4:3 fixed stand)
12. `industrial_camera` (global shutter machine-vision proxy)

Degradations simulated deterministically: blur passes, Gaussian-like noise, directional shadow gradient, under/overexposure & glare, perspective skew, radial barrel & tangential distortion, quantization artifacts, 90° rotation/EXIF, missing markers (`UNCALIBRATED`), and border clipping.

Run on a native host with Rust:
```bash
cargo test -p scancad-camera-quality
```
