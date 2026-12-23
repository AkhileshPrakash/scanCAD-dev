# 10 — Native build, OS requirements, packaging and release
## Toolchain
Select pinned stable Rust after compatibility checks; record rustc/cargo -V, MSRV and exact native OpenCV version, build flags/checksums, compiler and LLVM/Clang version. OpenCV Rust bindings need native OpenCV and Clang for build. Do not mix incompatible ABI builds. Evaluate limited OpenCV core/imgproc/imgcodecs/calib3d/aruco or objdetect (version-dependent)/videoio, disable unrelated DNN/3D modules. Verify LGPL/GPL/etc obligations of all native multimedia dependencies before bundling; prefer minimal licensed features. Rust release binary must not need build toolchain. Choose renderer eframe glow if suitable on older integrated graphics; test actual Windows and Linux drivers. Never force CPU features unsupported by 3rd-gen i3; baseline x86-64, no target-cpu=native for distributed builds. Profile LTO/size settings, do not reduce correctness. Build caches on selected secondary drive (CARGO_TARGET_DIR, CARGO_HOME optionally), only after confirming user path exists and permissions/space. Do not move/delete files automatically.

## Ubuntu local developer procedure
Confirm Ubuntu version, architecture amd64, free RAM/disk, selected project directory. Use supported distro compiler/build tools, pkg-config, CMake, clang/libclang, OpenCV dev libs and desktop GL/X11/Wayland dev dependencies required by chosen eframe renderer. Example candidate package names build-essential pkg-config cmake clang libclang-dev libopencv-dev libgl1-mesa-dev libxkbcommon-dev; verify availability and version before installing. v4l-utils optional support. Rustup toolchain pinned from manifest. If system OpenCV misses necessary aruco or incompatible API, build pinned compatible release in isolated prefix, not overwrite system packages. Record CMake flags and distribution baseline. Prefer Ubuntu 22.04 build baseline for supported glibc if dependencies allow, then verify 24.04; separate packages if necessary.
## Windows local developer procedure
Use MSVC x64 Visual Studio Build Tools with C++ workload and Windows SDK, Rust x86_64-pc-windows-msvc, compatible LLVM/Clang, CMake and pinned OpenCV native build via audited vcpkg/official source. Confirm architecture, runtime linkage and actual paths; avoid arbitrary DLL downloads. Set discovery variables only per upstream documented requirements, scope to build process. Inspect native dependencies; include permitted redistributable DLLs/VC runtime or documented offline installer if required. Use OS UVC driver; camera vendor SDK separate optional. Build on native Windows or appropriate hosted Windows runner, not claim compatibility from Linux cross compile.
## Commands expected (agent writes platform-correct scripts after validation)
```
rustc --version
cargo --version
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
```
Feature-matrix tests: base pure/model, image/camera, desktop, CLI, export; optional features by platform. Don't blindly enable all incompatible features. Dependency audit and licence inventory (cargo audit/deny or equivalent) with locked manifests and known advisory snapshot date. Missing tool or network not a fake clean result. QA Python virtualenv only for independent ezdxf tests; pin version, keep out of runtime. Actual CLI commands must match implemented flags; suggested interface: doctor, list-cameras, inspect-image, calibrate, digitize, validate, export, batch. Implement --help and examples, documented exit codes. Build scripts fail with clear missing-prerequisite error; no system modification without user consent.

## Offline and installers
Runtime requires only OS-supported graphical/device libraries and lawful shipped native dependencies. No application cloud/paid API. Build dependency fetch can require internet; cache/vendor where licence allows, document build prerequisites separately from runtime. Supply reproducible source archive with lockfile, dependency setup and optionally checksummed offline source dependencies; if offline build not validated, don't claim it. Windows NSIS/WiX x64 setup EXE/MSI and portable ZIP, uninstall preserves user projects, opt-in shortcuts/associations, no unnecessary privilege. Ubuntu .deb with desktop entry/icon and declared dependencies; portable tar.gz where supported; offline dependency bundle or list and verify actual clean offline install. Do not include arbitrary OS drivers. Android optional APK with debug/testing build or owner-managed signing; clearly state signed release status. No instructions to bypass OS warnings or disable antivirus; if unsigned disclose it. Keep project data under user-selected path, settings/logs OS per-user app data.
## Deliverable layout
```
scanCAD-vX.Y.Z/
 Windows/Setup-x64.exe
 Windows/Portable-x64.zip
 Ubuntu/scancad_X.Y.Z_amd64.deb
 Ubuntu/Portable-linux-x64.tar.gz
 Android/ (optional, if validated)
 Samples/AAMA/ and Samples/ASTM/
 Source/ (snapshot + exact commit/lockfile/rebuild guide)
 Documentation/ (operator SOP, install, troubleshooting, Optitex)
 QA/ (test results, physical report, screenshots if authorized, benchmarks)
 SBOM.json THIRD_PARTY_NOTICES SHA256SUMS RELEASE_MANIFEST.json
```
Version preview until release gate passed, not certified industrial software. Verify archive integrity and exact executable paths. Release manifest must map each artifact to platform/version, SHA256, bytes, source SHA, compiler, licence file and test report. Generate checksums from actual bytes. No invented installers. Keep one clean final distribution, private data and development caches excluded. Backup user data separately if requested. GitHub release private unless owner authorizes.
