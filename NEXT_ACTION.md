# NEXT_ACTION.md — scanCAD by Nexvora

All three engineering tracks requested in the latest priority directive are **implemented, tested, benchmarked, cross-compiled, and packaged as a checkpoint** (NOT production-accepted):

1. **Windows UVC/Media Foundation & Android USB MTP acquisition**: `crates/capture-windows/` (`win_mf_camera.c` + `win_wpd_mtp.c`), `crates/capture/src/mtp.rs` (immutable SHA-256 folder import + Samsung Galaxy M20 guide, no ADB/APK), CLI commands (`list-cameras`, `list-mtp-devices`, `import-mtp-folder`, `m20-guide`), and desktop Camera probe UI. `clippy -D warnings` PASS on `x86_64-pc-windows-gnullvm`; live camera & M20 hardware remain `NOT_RUN`.
2. **14-Case Realistic Garment Pattern Corpus E2E**: `crates/pipeline/examples/corpus_and_bench.rs` — **14/14 PASSED**, **28/28** AAMA/ASTM DXFs passed pure-Rust `scancad audit-dxf` (`errors=0, warnings=0`). Fixed `BUG-031` (`illumination.rs` hollow interior on large solid dark garment pieces).
3. **Measured Performance & Memory Optimization**: Coarse-grid percentile illumination normalizer (`<= 4 KiB`), `u32` + bbox-scoped hole labeling, zero-copy `Cow` in `digitize.rs`, and decode buffer reuse cut 12 MP median time by **-39%** (`1462.9 -> 894.55 ms`) and peak RSS by **-57%** (`271.7 -> 115.53 MiB`) on the 4-vCPU / 4.0 GiB container (`dist/qualification-evidence/perf_{baseline,after}.json`).

**Do NOT treat this checkpoint as final delivery yet** — the owner explicitly requested no download/install prompt until real Windows/camera/M20/Optitex validation is ready.

## Next Unblocked Engineering & Hardware Gates (`NOT_RUN` outside this container)
1. **Windows 10/11 hardware verification** (when owner is ready): run native MSVC + `qualify_local.ps1`, test live UVC camera preview/still/disconnect/permission errors, and connect a physical Samsung Galaxy M20 in USB File Transfer (MTP) mode (no ADB/developer mode).
2. **Physical Intel i3 / 8 GB laptop benchmark**: re-run `corpus_and_bench --bench-res 2mp|8mp|12mp|batch` on real laptop storage/CPU and record alongside container numbers.
3. **Independent `ezdxf` + Optitex PDS 25**: run `qa/dxf/verify_dxf.py --strict` on the 28 corpus DXFs in a host with `ezdxf`, and import into licensed Optitex PDS 25 using `qa/manual/OPTITEX_PDS25_WORKSHEET.md`.
4. **Legal & Git Remote**: confirm `OWN-01` copyright holder and `OWN-02` private `scanCAD-dev` remote URL.
