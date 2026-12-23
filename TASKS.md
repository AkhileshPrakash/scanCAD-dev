# TASKS.md — scanCAD by Nexvora

Status legend: `TODO` | `IN_PROGRESS` | `BLOCKED` | `DONE_UNVERIFIED` | `DONE_VERIFIED` | `DEFERRED`

## Phase P0 — Requirements, Architecture, Repo & Dependency Audit
| Task ID | Module | Description | Depends On | Status | Verification |
|---|---|---|---|---|---|
| P0-T01 | `MOD-GOV` | Align branding to `scanCAD by Nexvora`, create `AUTHORS`, `NOTICE`, `TRADEMARKS.md`, and complete tracking files | — | `DONE_VERIFIED` | `bash scripts/check_branding.sh` PASS |
| P0-T02 | `MOD-GOV` | Remove quarantined Turn 1 Vite/React web preview scaffold after plan approval | Owner approval | `DONE_VERIFIED` | `src/`, `package.json`, `vite.config.ts`, `tsconfig.json`, `index.html`, `bun.lock` removed (`BUG-002`) |
| P0-T03 | `MOD-GOV` | Create full Rust Cargo workspace skeleton (`Cargo.toml`, `rust-toolchain.toml` template, `.gitignore`, `crates/*`, `apps/*`, `scripts/*`, `packaging/*`, `.github/workflows/*`) | P0-T02 | `DONE_UNVERIFIED` | 12 TOML manifests validated via `tomllib`; `cargo check` `NOT_RUN` in container |
| P0-T04 | `MOD-GOV` | Add branding consistency CI script (verifies `scanCAD` / `Nexvora`, no stale `Nexvor`, no fabricated logo, notices present) | P0-T03 | `DONE_VERIFIED` | `bash scripts/check_branding.sh` PASS (fixed `BUG-003`) |
| P0-T05 | `MOD-GOV` | Complete local upstream audit (`opencv-rust`, `OpenCV 4.x`, `kurbo`, `egui`/`eframe`, `fashioncraft`, `ezdxf`, `dxf-rs`) and populate `UPSTREAM_LOCK.json` with verified SHAs & licences | Local network host | `BLOCKED` | Actual Git SHA & licence header inspection required locally |
| P0-T06 | `MOD-APP-CLI` | Implement pure-Rust `pattern-core` + core crate slices + `apps/cli` (`doctor`, `inspect-image`, `generate-target`, `demo-export`) | P0-T03 | `DONE_UNVERIFIED` | 46 `.rs` files written; `cargo test --workspace` `NOT_RUN` in container |
| P0-T07 | `MOD-PKG` | Write Windows PowerShell and Ubuntu bash bootstrap/build/test scripts + CI workflow skeletons | P0-T03 | `DONE_UNVERIFIED` | Scripts & `.github/workflows/ci.yml` created; native run `NOT_RUN` |

## Phase P1 — First Functional Digitizer & Apparel DXF Proof
| Task ID | Module | Description | Depends On | Status | Verification |
|---|---|---|---|---|---|
| P1-T01 | `MOD-CORE` | `Mm`, `PixelPoint`, `WorldPointMm`, canonical `Project`/`PatternPiece`/`Path`/`Notch`/`Feature`, validation | P0-T06 | `TODO` | Unit + property tests |
| P1-T02 | `MOD-CAP` | `CaptureSource` trait + immutable JPEG/PNG import, SHA-256, EXIF 1–8 normalization, pixel-limit guard, mock source | P1-T01 | `TODO` | `T01` |
| P1-T03 | `MOD-CAL` | Manual 4-point planar homography solver (`PROVISIONAL` status, degeneracy/orientation reject, held-out checks) | P1-T01 | `TODO` | `T04` (synthetic subset) |
| P1-T04 | `MOD-VIS` | Single-piece foreground threshold + outer contour extraction mapped through homography | P1-T02, P1-T03 | `TODO` | Synthetic 100×200 & asymmetric tests |
| P1-T05 | `MOD-DXF` | Minimal 1:1 mm generic DXF proof + initial AAMA/ASTM R12 writer spike (after FashionCraft audit decision) | P1-T01, P0-T05 | `TODO` | `T11` (`ezdxf` QA) |
| P1-T06 | `MOD-PIPE` | Wire `inspect-image`, `calibrate`, `digitize`, `export` into `pipeline` & `apps/cli` | P1-T02..P1-T05 | `TODO` | `T13` subset + CLI exit codes |
| P1-T07 | `MOD-QA` | Generate synthetic gold truth fixtures (`100×200` rect + asymmetric) and Optitex PDS 25 worksheet | P1-T05 | `TODO` | `T11`, `T12` (local Optitex) |

## Phase P2 — Calibration & Automatic Pattern Detection
| Task ID | Module | Description | Depends On | Status | Verification |
|---|---|---|---|---|---|
| P2-T01 | `MOD-CAL` | Configurable ChArUco board & fiducial target generator (printable SVG/PDF) | P1-T03 | `TODO` | Printed scale check |
| P2-T02 | `MOD-CAL` | OpenCV intrinsic camera calibration & versioned camera profiles (device/lens/res/focus/zoom) | P0-T05, P2-T01 | `TODO` | `T04`, `T05` |
| P2-T03 | `MOD-CAL` | Per-capture fiducial detection, undistortion, robust homography, uncertainty budget, `VERIFIED_SETUP` / `REJECTED` gating | P2-T02 | `TODO` | `T04`, `T05` |
| P2-T04 | `MOD-VIS` | Multi-piece segmentation, nested holes, illumination norm, overlap/border rejection, manual mask/ROI edits | P1-T04 | `TODO` | `T06` |

## Phase P3 — Textile Geometry & Pattern Editing
| Task ID | Module | Description | Depends On | Status | Verification |
|---|---|---|---|---|---|
| P3-T01 | `MOD-GEO` | Protected-anchor corner/notch detection & `kurbo` line/cubic Bézier fitter with bidirectional deviation check | P1-T01 | `TODO` | `T07` |
| P3-T02 | `MOD-GEO` | Topology checks (closure, winding, self-intersection, holes-inside-outer), measurements, optional explicit offset | P3-T01 | `TODO` | `T07`, `T09` |
| P3-T03 | `MOD-VIS` | Feature candidate proposals (V/U/slit notch, drill, grain, fold, dart, internal) with honest confidence/review states | P2-T04, P3-T01 | `TODO` | `T08` |
| P3-T04 | `MOD-CORE` | Reversible command stack (undo/redo), edge-anchored notch relocation/invalidation, cut/sew explicit semantics | P3-T02 | `TODO` | `T08`, `T09` |

## Phase P4 — Complete AAMA/ASTM Export & Optitex Integration
| Task ID | Module | Description | Depends On | Status | Verification |
|---|---|---|---|---|---|
| P4-T01 | `MOD-DXF` | Complete separate versioned AAMA and ASTM R12 profiles, unique sanitized block names + mapping sidecar, unicode test | P3-T02, P3-T04 | `TODO` | `T11` |
| P4-T02 | `MOD-DXF` | Adaptive chord tessellation (`0.25 mm` default), export validator, draft vs reviewed disposition, JSON sidecar report | P4-T01 | `TODO` | `T11`, `T18` |
| P4-T03 | `MOD-QA` | Full fixture pack (front/back/sleeve/rib/collar/placket/trouser) + independent `ezdxf` suite | P4-T02 | `TODO` | `T11` |
| P4-T04 | `MOD-QA` | Local licensed Optitex PDS 25 import verification for both AAMA and ASTM + evidence worksheet | P4-T03 | `TODO` | `T12` |

## Phase P5 — Complete Desktop Application & Camera Support
| Task ID | Module | Description | Depends On | Status | Verification |
|---|---|---|---|---|---|
| P5-T01 | `MOD-STORE` | Versioned JSON project persistence, safe relative paths, atomic sibling replace, backup/migration, recovery | P1-T01 | `TODO` | `T10` |
| P5-T02 | `MOD-CAP` | Feature-gated UVC camera backend (Windows MSMF/DirectShow, Linux V4L2), mode enum, preview/still, disconnect recovery | P1-T02 | `TODO` | `T02` |
| P5-T03 | `MOD-APP-GUI` | `eframe`/`egui` workspace: Home, Camera/Samsung M20 MTP guide, Calibration wizard, Digitize/mask, CAD canvas, Textile tools, Measure, Export, Recovery, About (`scanCAD by Nexvora`) | P2–P4, P5-T01 | `TODO` | `T01`–`T10`, `T18` |
| P5-T04 | `MOD-APP-CLI` | Complete deterministic batch CLI parity (`list-cameras`, `validate`, `batch`) + local diagnostics export | P4-T02, P5-T02 | `TODO` | `T13`, `T14` |

## Phase P6 — Accuracy, Performance, Robustness & Independent QA
| Task ID | Module | Description | Depends On | Status | Verification |
|---|---|---|---|---|---|
| P6-T01 | `MOD-QA` | Physical metrology SOP execution (10+ pieces × 3 captures, independent held-out checks, Optitex import comparison) | P4-T04, P5-T03 | `TODO` | `T16` |
| P6-T02 | `MOD-QA` | 12 MP cold/warm RAM & timing benchmarks on i3 10th-gen Ubuntu/Windows, i3 11th-gen, i3 3rd-gen | P5-T03, P5-T04 | `TODO` | `T17` |
| P6-T03 | `MOD-QA` | Offline, privacy, corruption, huge-image, cancel, and permission negative test suites | P5-T03, P5-T04 | `TODO` | `T01`, `T10`, `T14` |
| P6-T04 | `MOD-QA` | Independent reviewer QA report on exact candidate SHA | P6-T01..P6-T03 | `TODO` | `RELEASE_GATE.md` |

## Phase P7 — Windows/Ubuntu Packaging & Release
| Task ID | Module | Description | Depends On | Status | Verification |
|---|---|---|---|---|---|
| P7-T01 | `MOD-PKG` | Windows MSVC x64 installer (NSIS/WiX) + portable ZIP + redistributable audit | P6-T04 | `TODO` | `T15` |
| P7-T02 | `MOD-PKG` | Ubuntu 22.04 baseline `.deb` + portable `tar.gz` (verify on 24.04) | P6-T04 | `TODO` | `T15` |
| P7-T03 | `MOD-PKG` | Manuals (install, camera/phone, calibration SOP, Optitex SOP), `SBOM.json`, `THIRD_PARTY_NOTICES`, `SHA256SUMS`, `RELEASE_MANIFEST.json` | P7-T01, P7-T02 | `TODO` | `RELEASE_GATE.md` |

## Phase P8 — Optional Extensions (Post-V1 Only)
| Task ID | Module | Description | Depends On | Status | Verification |
|---|---|---|---|---|---|
| P8-T01 | `MOD-EXT` | Optional Android CameraX companion + opt-in local TLS LAN (`EXT-01`) | P7 release | `DEFERRED` | `T19` |
| P8-T02 | `MOD-EXT` | Optional direct DSLR tethering (`EXT-02`) | P7 release | `DEFERRED` | `T20` |
| P8-T03 | `MOD-EXT` | Optional local OCR & multi-image stitching (`EXT-03`) | P7 release | `DEFERRED` | Separate gate |
| P8-T04 | `MOD-EXT` | Optional native CAD comparison import & seam offset (`EXT-04`) | P7 release | `DEFERRED` | Separate gate |
