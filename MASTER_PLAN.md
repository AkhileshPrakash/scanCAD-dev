# MASTER_PLAN.md — scanCAD by Nexvora

**Status**: Awaiting Owner Approval (NO Rust implementation started)
**Authoritative Schedule**: P0–P8 per `docs/08_EXECUTION_PHASES.md` (`M0`–`M6` in `docs/12` are historical reference only)
**Official Branding**: `scanCAD by Nexvora` (exact product name: `scanCAD`, publisher/credit: `Nexvora`, Apache License 2.0)
**Repository (Single Source of Truth)**: `https://github.com/AkhileshPrakash/scanCAD` (currently public per owner note — keep secrets, credentials, and private factory photos out)
**Legal Copyright Holder**: `<LEGAL_COPYRIGHT_HOLDER_PENDING_CONFIRMATION>`

---

## 1. Mission & Non-Negotiable Constraints

Deliver an offline-first, low-resource, native Windows/Ubuntu desktop textile pattern digitizer in **Rust** (with thin audited **OpenCV C++** bindings via `opencv-rust` and **`eframe`/`egui`** GUI) that converts flat physical patterns photographed via Android phone (USB file transfer), DSLR (SD/file import), or USB UVC webcam into calibrated true-scale 1:1 mm geometry and apparel DXF (**AAMA** / **ASTM**) for licensed **Optitex PDS 25**.

- **No browser/JS product replacement**: React/Vite/Firebase/Electron are NOT the deliverable product. The Turn 1 Vite/React preview scaffold is quarantined for cleanup during P0 upon plan approval.
- **No fabricated claims**: Never invent crate versions, commit SHAs, test results, driver support, or `≤ 1 mm` accuracy claims. Keep `proposed`, `implemented`, `automated-tested`, `hardware-tested`, and `accepted` strictly separated.
- **No silent mutations**: Input images are immutable (SHA-256 recorded), exports are atomic, seam allowances are never inferred, unknown features are never dropped, and calibration uncertainty blocks production-designated export.
- **Configurable hardware**: No hardcoded camera model, board dimension, or capture area. Samsung Galaxy M20 uses ordinary USB File Transfer (MTP) — native UVC webcam mode is NOT assumed.
- **Offline core**: Zero mandatory cloud, accounts, telemetry, Python/Node/Docker runtime, or background AI downloads. `ezdxf` is Python **QA-only** (never bundled into runtime).
- **Configurable storage**: Support secondary/external SSD paths on Ubuntu and separate drives on Windows via user-selected project dirs and optional build cache env vars (`CARGO_TARGET_DIR`, `CARGO_HOME`).

---

## 2. Target Hardware & OS Matrix

| Role | Hardware | OS Target | Notes |
|---|---|---|---|
| Primary Linux dev/operator | Intel Core i3 10th-gen, 8 GB RAM, integrated graphics | Ubuntu 22.04 build baseline; verify 24.04 | Exact installed version confirmed locally |
| Primary Windows laptop | Intel Core i3 10th-gen, 8 GB RAM, integrated graphics | Windows 10/11 x64 | MSVC toolchain target |
| Secondary Windows laptop | Intel Core i3 11th-gen, 8 GB RAM, integrated graphics | Windows 10/11 x64 | Optitex PDS 25 test candidate |
| Low-spec legacy PC | Intel Core i3 3rd-gen, ~10 GB RAM, integrated graphics | Windows/Ubuntu x64 | Verify no AVX2/target-cpu=native crashes; OpenGL fallback |
| Phone capture (V1) | Samsung Galaxy M20 | Android (verify exact firmware locally) | Rear main camera, native full-res JPEG via USB MTP |
| Target CAD | Licensed Optitex PDS 25 | Windows x64 | Exact build & import settings recorded locally |

**Provisional Performance Targets** (unverified until measured on target hardware):
- Idle working set: `≤ 200 MiB`
- 12 MP single-job peak working set: `≤ 1 GiB` (one full-res job at a time)
- 12 MP typical processing time: `≤ 15 s` (i3 10th-gen SSD) / `≤ 30 s` (i3 3rd-gen)
- Installer size aim: `≤ 150 MB` each platform
- Metrology target (declared supported setup only): `≤ 1 mm` max abs straight/contour/notch/drill error, `≤ 1 mm` repeat spread, `≤ 1°` grain angle error

---

## 3. Architecture & Crate Dependency Graph

```text
┌──────────────────────────────────────────────────────────────────────┐
│                         APPLICATION SHELLS                           │
│   MOD-APP-GUI: apps/desktop (eframe/egui, glow + fallback)           │
│   MOD-APP-CLI: apps/cli (clap batch/diagnostics/parity CLI)          │
└──────────────────────────┬───────────────────────────────────────────┘
                           │
                           ▼
┌──────────────────────────────────────────────────────────────────────┐
│   MOD-PIPE: crates/pipeline (bounded jobs, cancel, workflow, report) │
└───┬──────────┬───────────┬──────────┬───────────┬───────────┬────────┘
    │          │           │          │           │           │
    ▼          ▼           ▼          ▼           ▼           ▼
┌────────┐ ┌────────┐ ┌─────────┐ ┌────────┐ ┌──────────┐ ┌───────────┐
│MOD-CAP │ │MOD-CAL │ │MOD-VIS  │ │MOD-GEO │ │MOD-DXF   │ │MOD-STORE  │
│capture │ │calibr. │ │vision   │ │geometry│ │apparel-  │ │project-   │
│(UVC/   │ │(ChArUco│ │(segment/│ │(Kurbo/ │ │dxf       │ │store      │
│file/   │ │/homog./│ │contours/│ │fit/    │ │(AAMA/ASTM│ │(atomic/   │
│EXIF)   │ │quality)│ │propose) │ │measure)│ │R12/audit)│ │recovery)  │
└───┬────┘ └───┬────┘ └────┬────┘ └───┬────┘ └────┬─────┘ └─────┬─────┘
    │          │           │          │           │             │
    └──────────┴───────────┴──────────┴───────────┴─────────────┘
                           │
                           ▼
┌──────────────────────────────────────────────────────────────────────┐
│   MOD-CORE: crates/pattern-core (pure Rust, zero OS/OpenCV/GUI deps) │
│   Mm/Pixel/World types, canonical model, validation, undo commands   │
└──────────────────────────────────────────────────────────────────────┘

QA-only sidecar (NEVER shipped in runtime):
   qa/dxf/ (Python ezdxf independent verifier) · qa/metrology/ · tests/fixtures/
Optional P8 extension (separate Gradle project, zero desktop deps):
   apps/android-companion/ (Kotlin CameraX)
```

Strict acyclic rules:
- `pattern-core` has **zero** OpenCV, GUI, or OS calls.
- `geometry` depends only on `pattern-core` + `kurbo`.
- `apparel-dxf` depends only on `pattern-core` + `geometry` (no capture/OpenCV).
- `calibration`, `capture`, and `vision` isolate OpenCV C++ behind thin feature-gated adapters.
- `capture` has **zero** GUI dependencies.
- `apps/desktop` and `apps/cli` both call `crates/pipeline` (parity guaranteed).

---

## 4. Module Breakdown & Unique Identifiers

| Module ID | Crate / Path | Owner Scope | Depends On | Key Reqs | Current Status |
|---|---|---|---|---|---|
| `MOD-GOV` | Root docs, `BRANDING.md`, `AUTHORS`, `NOTICE`, `TRADEMARKS.md`, CI branding checks | Branding, licensing, handoff governance | — | `REQ-13`, `REQ-16` | `IN_PROGRESS` (docs ready; CI pending) |
| `MOD-CORE` | `crates/pattern-core` | Units (`Mm`, `PixelPoint`, `WorldPointMm`), canonical `Project`/`PatternPiece`/`Path`/`Notch`/`Feature`, validation, reversible commands | — | `REQ-06`–`REQ-09`, `REQ-15` | `NOT_STARTED` |
| `MOD-STORE` | `crates/project-store` | Versioned JSON schema, relative safe paths, atomic temp-file swap, backup/migration, recovery | `MOD-CORE` | `REQ-09`, `REQ-16` | `NOT_STARTED` |
| `MOD-CAP` | `crates/capture` | Modular `CaptureSource` trait: immutable JPEG/PNG + EXIF 1–8 + pixel limit, mock source, Windows/Linux UVC (`videoio`/MF/V4L2 feature-gated) | `MOD-CORE` | `REQ-01`–`REQ-03` | `NOT_STARTED` |
| `MOD-CAL` | `crates/calibration` | Configurable board & ChArUco target generator, camera profiles, intrinsics, 4+ point planar homography, held-out checks, uncertainty budget, status gating | `MOD-CORE`, OpenCV | `REQ-04`, `REQ-14` | `NOT_STARTED` |
| `MOD-VIS` | `crates/vision` | Illumination norm, Otsu/adaptive threshold, conservative mm morphology, connected components, hierarchy/holes, overlap/border rejection, raw proposals | `MOD-CORE`, `MOD-CAL`, OpenCV | `REQ-05`, `REQ-06`, `REQ-07` | `NOT_STARTED` |
| `MOD-GEO` | `crates/geometry` | Protected-anchor corner detection, Kurbo line/cubic Bézier fitter, chord deviation check, topology/winding/self-intersection checks, measurements, optional explicit offset | `MOD-CORE`, `kurbo` | `REQ-06`–`REQ-08`, `REQ-14` | `NOT_STARTED` |
| `MOD-DXF` | `crates/apparel-dxf` | Separate versioned AAMA and ASTM R12 ASCII profiles (`BLOCK`/`INSERT`, units, layers, metadata), generic reference DXF, structural validator, draft labeling & report | `MOD-CORE`, `MOD-GEO` | `REQ-10`, `REQ-15` | `NOT_STARTED` |
| `MOD-PIPE` | `crates/pipeline` | Bounded single-job worker queue, cancellation token, revision staleness drop, batch execution, diagnostic report & export orchestrator | All core crates | `REQ-11`, `REQ-14`–`REQ-16` | `NOT_STARTED` |
| `MOD-APP-CLI` | `apps/cli` | `doctor`, `list-cameras`, `inspect-image`, `calibrate`, `digitize`, `validate`, `export`, `batch` with deterministic exit codes | `MOD-PIPE` | `REQ-11`, `REQ-12`, `REQ-16` | `NOT_STARTED` |
| `MOD-APP-GUI` | `apps/desktop` | `eframe`/`egui` native UI: Home, Camera/Phone guide, Calibration wizard, Digitize/mask editor, CAD canvas (zoom/pan/rulers/snaps/undo/redo), Textile tools, Measure, Export, Recovery, About (`scanCAD by Nexvora`) | `MOD-PIPE` | `REQ-01`–`REQ-10`, `REQ-15`, `REQ-16` | `NOT_STARTED` |
| `MOD-QA` | `qa/`, `tests/fixtures/` | Synthetic ground-truth generators, Python `ezdxf` independent verifier, Optitex PDS 25 operator worksheet, physical metrology worksheets, negative suites | All crates | `REQ-10`, `REQ-14`, `T01`–`T20` | `NOT_STARTED` |
| `MOD-PKG` | `packaging/`, `scripts/`, `.github/workflows/` | Windows MSVC NSIS/WiX + portable ZIP, Ubuntu 22.04 `.deb` + portable tar.gz, CI matrix, SBOM, `THIRD_PARTY_NOTICES`, `SHA256SUMS`, `RELEASE_MANIFEST.json` | `MOD-APP-GUI`, `MOD-APP-CLI` | `REQ-12`, `REQ-13` | `NOT_STARTED` |
| `MOD-EXT` | `apps/android-companion/` etc. | P8 optional extensions: Android CameraX companion (`EXT-01`), DSLR tether (`EXT-02`), OCR/stitching (`EXT-03`), native CAD import (`EXT-04`) | V1 complete | `EXT-01`–`EXT-04` | `DEFERRED_P8` |

---

## 5. Toolchain Compatibility & Upstream Audit Matrix

*(All versions and commit SHAs are intentionally `UNVERIFIED` until observed on an actual native Windows/Ubuntu runner. Zero fabricated pins.)*

| Dependency / Upstream | Role | Reported Licence | Pin / SHA Status | Key Integration Risk & Fallback |
|---|---|---|---|---|
| Rust toolchain (stable) | Core language | MIT OR Apache-2.0 | `UNVERIFIED` | Must pin exact tested stable in `rust-toolchain.toml` + `Cargo.lock` on native host |
| OpenCV 4.x | Calibration, vision, optional capture | Apache-2.0 (4.5+) | `UNVERIFIED` | OpenCV 4.7+ moved ChArUco from `aruco` to `objdetect`; minimize modules (no DNN/3D/GPU) |
| `opencv-rust` (`twistedfall/opencv-rust`) | Rust OpenCV bindings | MIT | `UNVERIFIED` | Requires matching Clang/LLVM + MSVC/vcpkg (Windows) or `libopencv-dev` (Ubuntu) |
| `kurbo` (`linebender/kurbo`) | f64 geometry & Bézier primitives | MIT OR Apache-2.0 | `UNVERIFIED` | Custom protected-anchor corner/notch fitter required on top |
| `egui` / `eframe` | Native desktop UI | MIT OR Apache-2.0 | `UNVERIFIED` | Test `glow` OpenGL on Intel 3rd-gen i3 HD Graphics; document software fallback |
| `opopina/fashioncraft` | Apparel DXF reference/candidate | MIT | `UNVERIFIED` | Audit `src/garment/dxf_aama/{read,write,template}.rs`; known drill-hole round-trip gap — fallback to clean-room writer in `MOD-DXF` |
| `ixmilia/dxf-rs` | Generic DXF fallback | MIT | `UNVERIFIED` | Generic only — NOT sufficient alone for apparel AAMA/ASTM |
| `mozman/ezdxf` | Independent DXF QA | MIT | `UNVERIFIED` | QA-only Python virtualenv; NEVER a desktop runtime dependency |
| `l1npengtul/nokhwa` / `windows-rs` | Optional camera enum | MIT OR Apache-2.0 | `UNVERIFIED` | Use only if OpenCV `videoio` mode enum/controls prove insufficient |
| `libgphoto2` | Optional Unix DSLR tether (P8) | Verify exact distro | `UNVERIFIED` | Unix-only; Windows uses vendor save-folder fallback |
| `Seamly2D` | Interop comparison app | GPLv3+ | `REFERENCE_ONLY` | Do NOT link or copy source under Apache-2.0 strategy |
| `ksons/astm-parser`, `PatternForge` | Concept reference | Unverified | `NO_REUSE` | No code reuse without affirmative licence |
| `PatternBridge`, `FormFabric` | Research reference | MIT / Apache-2.0 | `REFERENCE_ONLY` | Avoid heavy Python/Node/3D coupling |
| `tesseract` | Optional OCR (P8) | Apache-2.0 | `DEFERRED_P8` | Audit tessdata licences before any future use |

---

## 6. Provisional Configurable Calibration Defaults

*(All values below are configurable starting defaults — NOT hardcoded hardware locks and NOT certified accuracy guarantees.)*

- **Fiducial Table Layout**: Configurable rectangular perimeter (provisional default example: `600 × 400 mm` for collars/pockets/small panels, `1200 × 900 mm` for shirts/trousers), operator enters **actual caliper/ruler-measured** coordinates.
- **ChArUco Intrinsic Target**: Configurable squares X/Y, square length (mm), marker length (mm), dictionary (`DICT_4X4_50` / `DICT_5X5_100` selectable at runtime), printed at **100% scale** and verified physically.
- **Target Workflow Count**: 15–25 diverse sharp views recommended for initial intrinsic profile; independent held-out views separate from fit.
- **Sampling Guidance**: Target `≤ 0.5 mm/px` nominal sampling (flag warning/block 1 mm claim if coarser; e.g., 12 MP `4000×3000` over `1200×900 mm` ≈ `0.30 mm/px` before optical losses).
- **Internal Budgets (provisional)**: Fit residual `≤ 0.5 mm`, curve fit `≤ 0.25 mm`, DXF chord deviation `≤ 0.25 mm`, final independent target `≤ 1.0 mm` max abs.

---

## 7. Authoritative Phase Plan (P0–P8) & Acceptance Criteria

### P0 — Requirements, Architecture, Repo & Dependency Audit
- **Scope**: Quarantine/remove Turn 1 Vite/React web preview scaffold (only after plan approval), initialize real Rust Cargo workspace scaffold (`crates/*`, `apps/*`, `scripts/*`, `packaging/*`, `.github/workflows/*`), branding check script, legal files (`AUTHORS`, `NOTICE`, `TRADEMARKS.md`), initial synthetic fixture spec, and local toolchain/upstream audit runbook.
- **Exit Gate**: Native workspace builds minimal `pattern-core` + `apps/cli` (`doctor`) on at least one local Windows/Ubuntu host; `UPSTREAM_LOCK.json` populated from real local audits (or explicit blockers logged); Turn 1 web scaffold disposition finalized.

### P1 — First Functional Digitizer & Apparel DXF Proof
- **Scope**: `MOD-CORE` units/model/validation, `MOD-CAP` immutable JPEG/PNG import + EXIF 1–8 + SHA-256, `MOD-CAL` manual 4-point planar homography (labelled `PROVISIONAL`), `MOD-VIS` single foreground contour extraction, `MOD-DXF` minimal 1:1 mm generic proof DXF + initial AAMA/ASTM spike, `MOD-APP-CLI` (`inspect-image`, `calibrate`, `digitize`, `export`).
- **Exit Gate**: Synthetic `100×200 mm` rectangle and asymmetric shape pass unit tests & independent `ezdxf` parse; early **Optitex PDS 25** sample worksheet executed (or honestly marked `BLOCKED`).

### P2 — Calibration & Automatic Pattern Detection
- **Scope**: ChArUco target generator, camera intrinsic profiles (keyed by device/lens/resolution/focus/zoom), per-image fiducial detection + undistortion + robust homography, held-out independent check validation, quality/rejection gates, multi-piece segmentation with nested holes, overlap/border rejection, manual mask/ROI editor hooks.
- **Exit Gate**: Synthetic perspective/distortion/noise/blur/shadow test suite passes including negative rejections; calibration report generated; physical grid check run if board available.

### P3 — Textile Geometry & Pattern Editing
- **Scope**: Protected-anchor corner/notch detection, `kurbo` line/cubic Bézier fitter with bidirectional error bounds, topology/self-intersection/winding checks, notch (`V`/`U`/`slit`)/drill/hole/grain/fold/dart/internal line candidate ledger & manual confirmation, cut vs sew explicit semantics (zero inferred allowance), undo/redo command stack, measurement engine.
- **Exit Gate**: Geometry & property tests pass; notch positions remain anchored or explicitly invalidated after edits; raw vs fitted comparison preserved.

### P4 — Complete AAMA/ASTM Export & Optitex PDS 25 Integration
- **Scope**: Separate versioned AAMA and ASTM profiles, unique block naming & unicode sanitization with sidecar mapping, adaptive chord tessellation (`0.25 mm` default), export validator + draft vs reviewed disposition, JSON sidecar report, full gold fixture pack (rectangle, asymmetric, shirt front/back/sleeve/rib, collar, placket, trouser).
- **Exit Gate**: Independent Python `ezdxf` audit passes both dialects; **Optitex PDS 25** operator SOP executed with screenshots & measurement table for both dialects (or explicitly `BLOCKED` / `PREVIEW`).

### P5 — Complete Native Desktop App & Camera Support
- **Scope**: Complete `eframe`/`egui` desktop UI (`apps/desktop`) across all 9 workflows in `docs/06`, `MOD-STORE` atomic sibling temp-file save/backup/recovery, native UVC webcam capture (Windows MSMF/DirectShow + Ubuntu V4L2, feature-gated) with reconnect/cancel, Samsung M20 MTP import UX, DSLR file import UX, CLI batch parity, local diagnostics bundle.
- **Exit Gate**: Real GUI smoke on Ubuntu/Windows (including integrated Intel graphics fallback check); physical UVC test if camera connected; crash-free atomic save/recovery test; offline network-disconnected check.

### P6 — Accuracy, Performance, Robustness & Independent QA
- **Scope**: Full physical metrology SOP (10+ pieces × 3 captures each, held-out checks, Optitex imported measurements), 12 MP cold/warm RAM & timing benchmarks on all available i3 machines (4 GB/8 GB/10 GB pressure), corruption/huge-image/permission/cancel negative tests, independent reviewer QA pass on exact candidate commit SHA.
- **Exit Gate**: Signed-off QA report on exact candidate SHA; all required metrics measured against budgets (deviations documented with owner disposition).

### P7 — Packaging, Clean Offline Installs & Release
- **Scope**: Windows MSVC x64 installer (NSIS or WiX/MSI) + portable ZIP, Ubuntu 22.04 baseline `.deb` + portable `tar.gz` (verified on 24.04), clean offline install/uninstall smoke preserving user data, user/camera/calibration/Optitex manuals, `SBOM.json`, `THIRD_PARTY_NOTICES`, `SHA256SUMS`, `RELEASE_MANIFEST.json`, branding CI check.
- **Exit Gate**: All `RELEASE_GATE.md` items checked with observed evidence — otherwise release strictly labelled `PREVIEW`.

### P8 — Optional Extensions (Post-V1 Only)
- **Scope**: `EXT-01` Android CameraX companion + opt-in local TLS LAN transfer, `EXT-02` direct DSLR tethering (`libgphoto2` Unix / vendor folder Windows), `EXT-03` local OCR & multi-image stitching, `EXT-04` native CAD comparison import & advanced seam offset.
- **Exit Gate**: Each extension separately scoped, security-audited, and accepted without regressing V1.

---

## 8. Test Matrix Coverage (`T01`–`T20`)

Every requirement maps cleanly to `docs/09_TEST_ACCEPTANCE.md`:
- `T01` (REQ-01): JPEG/PNG + EXIF 1–8 + SHA-256 + corrupt/huge reject
- `T02` (REQ-02): UVC enum/mode/still/busy/disconnect recovery
- `T03` (REQ-03): Android M20 MTP original file copy (UVC conditional)
- `T04`–`T05` (REQ-04/14): ChArUco + fiducial + held-out checks + synthetic perspective/noise
- `T06` (REQ-05): Multi-piece + holes + touching/overlap/clipped reject
- `T07` (REQ-06): Corner/curve/V-notch fitting + bidirectional deviation
- `T08` (REQ-07): Notch/drill/hole/grain/fold/dart ledger & invalidation
- `T09` (REQ-08): CAD zoom/pan/snap/units/edit/undo/redo/measures
- `T10` (REQ-09): Atomic save/reopen/corruption/interruption recovery
- `T11`–`T12` (REQ-10): Independent `ezdxf` audit + licensed Optitex PDS 25 import (AAMA & ASTM)
- `T13` (REQ-11): CLI/GUI parity, deterministic batch, nonzero exit codes
- `T14` (REQ-12/16): Network-disconnected offline operation & privacy check
- `T15` (REQ-13): Windows & Ubuntu clean install/uninstall & portable smoke
- `T16`–`T17` (REQ-14): Physical metrology SOP + 12 MP RAM/time benchmarks on target i3 hardware
- `T18` (REQ-15): Draft vs reviewed export gating & explicit warnings
- `T19`–`T20` (EXT-01/02): Optional Android companion & DSLR tether (P8)

---

## 9. Turn 1 Web Scaffold Quarantine & Removal Plan

During initial GitHub import migration (prior to your native-Rust clarification), the following browser-preview scaffold files were generated in the repo root:
- `package.json`, `package-lock.json` (if present), `vite.config.ts`, `tsconfig.json`, `index.html`, `metadata.json`, `src/`

None of the imported `AkhileshPrakash/scanCAD` docs (`AGENTS.md`, `BRANDING.md`, `LICENSE`, `README.md`, `START_AI_STUDIO.md`, `docs/01`–`12`) depend on them. Upon your approval of this plan:
1. Move/remove the unnecessary web-only scaffold in P0 (preserving any pure docs/tracking files).
2. Confirm with a directory & `git status` check that only the Rust workspace, docs, scripts, tests, QA, packaging, and project-management files remain.
3. Keep all progress/handoff tracking inside plain Markdown/CSV/JSON files readable directly on GitHub by any human or AI agent.

---

## 10. GitHub Checkpoint & AI Handoff Protocol

After every completed task/module checkpoint:
1. Update `TASKS.md`, `STATUS.md`, `BUILD_STATUS.md`, `TEST_RESULTS.json`, `BUGS.md`, `CHANGELOG.md`, `NEXT_ACTION.md`, and `HANDOFF.md`.
2. Verify zero secrets, API keys, private paths, or personal photos in changed files.
3. Synchronize reviewed changes to `https://github.com/AkhileshPrakash/scanCAD` via AI Studio GitHub sync or local Git export/push.
4. **Never claim a push succeeded unless explicitly verified.**

---

## 11. Pending Non-Blocking Confirmations (Tracked in `QUESTIONS.md`)

These do NOT block starting P0 once this plan is approved:
1. Exact legal copyright holder name for `LICENSE` Appendix, `AUTHORS`, and `NOTICE`.
2. Exact installed Ubuntu version(s) (e.g., 22.04.x / 24.04.x) and Windows 10/11 editions.
3. Whether licensed **Optitex PDS 25** is currently accessible on one of your Windows laptops for early P1 sample import.
4. Whether a printed fiducial board / ruler / caliper and any UVC webcam are currently on hand for P2/P5 testing.
5. Official logo SVG/PNG artwork when ready (`assets/branding/logo.svg` or `logo.png`).
