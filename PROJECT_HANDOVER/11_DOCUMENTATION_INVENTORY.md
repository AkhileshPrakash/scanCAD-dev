# 11 — Documentation Inventory (`scanCAD by Nexvora`)

Verified live: **44 `.md` files** + **1 `.txt` checksum file** (`qa/acceptance_kit/SHA256SUMS.txt`) + **6 `reports/*.csv`** + **3 root JSON/CSV trackers** (`REQUIREMENTS_TRACE.csv`, `TEST_RESULTS.json`, `UPSTREAM_LOCK.json`) + **4 legal extensionless files** (`LICENSE`, `AUTHORS`, `NOTICE`, `.gitignore`) — **excluding** this new `PROJECT_HANDOVER/` directory.

**PDF Documentation Files**: **0** currently exist in the repository.

---

## 1. Root Governance, Status & Legal Documents

| File | Bytes | Contents | Freshness / Audit Finding |
|---|---:|---|---|
| `README.md` | 2,215 | Project overview, quickstart, doc read order | **OUTDATED**: says 23 CLI cmds (actual: 27), 94/94 tests (actual: 112+1 fail), 302 pkgs (actual: 304), cites missing `dist/*.deb` & `ezdxf` live |
| `AGENTS.md` | 2,652 | Operating instructions, roles, done definition | Current |
| `BRANDING.md` | 3,240 | `scanCAD by Nexvora` branding & trademark policy | Current (`check_branding.sh` PASS) |
| `START_AI_STUDIO.md` | 3,228 | Initial AI Studio onboarding prompt | Historical / slightly outdated |
| `MASTER_PLAN.md` | 23,682 | Full P0–P8 master plan & scope | Reference baseline |
| `STATUS.md` | 4,362 | Checkpoint summary (Windows MF/WPD, corpus, perf) | **OUTDATED**: cites 96 tests (actual 112 default + 6/7 gui), cites missing `dist/` artifacts & `perf_*.json` |
| `BUILD_STATUS.md` | 2,182 | Very early pre-Rust container build matrix | **VERY OUTDATED**: claims `rustc`/`cargo` missing, 59 `.rs` files (actual: 86) |
| `MODULE_STATUS.md` | 4,483 | Per-module status table (`MOD-GOV`..`MOD-EXT`) | **OUTDATED**: says 23 CLI cmds, 94 tests, `7/7` GUI pass |
| `INTEGRATION_REPORT.md` | 2,198 | Early cross-crate interface audit | **VERY OUTDATED**: claims `rustc`/`cargo` unavailable |
| `DEADLINE_STATUS.md` | 2,704 | Schedule tracking vs 2026-12-26 23:59 IST | **OUTDATED**: dated 2026-12-23, 59 `.rs` files, 14 CLI cmds |
| `HANDOFF.md` | 6,605 | Self-contained AI resumption guide | **OUTDATED**: dated 2026-12-24, 77 `.rs` files, 94 tests, cites missing `dist/` files |
| `NEXT_ACTION.md` | 2,407 | Post-checkpoint next gates | Partially outdated (pre-Stage 11/12) |
| `BUGS.md` | 15,369 | `BUG-001`–`BUG-032` tracker | **Missing `BUG-033`** (live Stage 12 `TexturesDelta` test failure) |
| `CHANGELOG.md` | 5,241 | Unreleased changelog (2026-12-23) | **OUTDATED**: misses Stage 7–12 additions (`capture-linux`, `capture-windows`, `checkerboard.rs`, `qc.rs`, `BUG-010..032`) |
| `DECISIONS.md` | 8,506 | `DEC-001`–`DEC-015` architectural decisions | Current (note `DEC-004` still reads `PENDING_PLAN_APPROVAL` though Vite removal happened) |
| `RELEASE_GATE.md` | 873 | 13-item production release gate checklist | Current (`PREVIEW — NOT PRODUCTION-READY`, 0/13 checked) |
| `TASKS.md` | 8,824 | Task list | Slightly outdated |
| `TEAM_ROLES.md` | 3,015 | Multi-role operating definitions | Current |
| `QUESTIONS.md` | 1,522 | `Q-01`–`Q-08` owner confirmations | Current (all still pending) |
| `WORK_LOG.md` | 3,741 | Chronological log (stops at 2026-12-23) | **OUTDATED**: missing 2026-12-24..28 entries |
| `LOCAL_BUILD_AUDIT_REPORT.md` | 6,908 | Early sandbox probe & Ubuntu SSD runbook | **VERY OUTDATED**: claims `rustc` missing & 59 `.rs` files |
| `INSTALL.md` | 3,793 | Ubuntu `.deb`/portable & Windows quickstart | Mostly valid; references `scancad_0.1.0-alpha.0_amd64.deb` (currently missing on disk) |
| `THIRD_PARTY_NOTICES.md` | 28,491 | Auto-generated SPDX SBOM for 292 external crates | Current for external crates (says `302` total w/ 10 ws vs actual `304` w/ 12 ws) |
| `TRADEMARKS.md` | 1,354 | Draft trademark/brand policy | Current (pending legal review) |
| `LICENSE` | 11,357 | Apache License 2.0 full text | Current |
| `AUTHORS` | 348 | Creator/publisher credit | Placeholder legal copyright holder |
| `NOTICE` | 981 | Apache-2.0 NOTICE + dual-license crate notes | Says 10 workspace crates / 302 pkgs (actual: 12 / 304) |

## 2. Specification Documents (`docs/01`–`12`)

| File | Bytes | Contents |
|---|---:|---|
| `docs/01_PRODUCT_REQUIREMENTS.md` | 5,180 | Product requirements (`REQ-01`–`REQ-16`, `EXT-01`–`EXT-04`) |
| `docs/02_ARCHITECTURE_CONTRACTS.md` | 7,322 | Crate boundaries & architecture contracts |
| `docs/03_CAPTURE_DRIVERS_PHONE.md` | 7,210 | Camera, drivers, and phone capture workflow |
| `docs/04_METROLOGY_VISION.md` | 6,936 | Calibration, physical setup, CV & geometry |
| `docs/05_APPAREL_DXF.md` | 4,149 | Apparel DXF profiles & Optitex acceptance |
| `docs/06_UI_OPERATOR_WORKFLOW.md` | 3,571 | Desktop UI & operator workflow spec |
| `docs/07_REPOSITORIES_REFERENCES.md` | 4,755 | Upstream repo audit & references |
| `docs/08_EXECUTION_PHASES.md` | 5,741 | Authoritative P0–P8 phase plan |
| `docs/09_TEST_ACCEPTANCE.md` | 7,323 | Test matrix, QA & acceptance |
| `docs/10_BUILD_RELEASE.md` | 5,778 | Native build, OS reqs, packaging & release |
| `docs/11_HANDOFF_TEMPLATES.md` | 4,520 | Agent handoff templates & traceability |
| `docs/12_PREVIOUS_CORE_BLUEPRINT.md` | 24,954 | Historical engineering blueprint (superseded where noted) |

## 3. QA, Packaging, Asset Docs & Structured Trackers

- `assets/branding/README.md` (519 B) — Reserved logo path (`logo.svg`/`logo.png`).
- `packaging/linux/README.md` (1,372 B) — Ubuntu 22.04/24.04 packaging notes.
- `packaging/windows/README.md` (1,375 B) — Windows x64 MSVC packaging notes.
- `qa/HANDOFF_ANTIGRAVITY_CODEX.md` (4,986 B) — Native runner instructions.
- `qa/acceptance_kit/README.md` (5,431 B) + `SHA256SUMS.txt` (464 B) — Physical QA kit guide & verified checksums.
- `qa/manual/CAPTURE_AND_SMOKE_CHECKLIST.md` (9,811 B) — Capture/M20/OS smoke checklist.
- `qa/manual/OPTITEX_PDS25_WORKSHEET.md` (6,535 B) — Blank Optitex PDS 25 acceptance worksheet.
- `qa/manual/PHYSICAL_METROLOGY_WORKSHEET.md` (3,946 B) — Blank physical metrology worksheet.
- `reports/BUG_TRACKER.csv` (lags `BUGS.md` — stops at `BUG-030`), `DASHBOARD.json` (dated `2026-12-24`), `DEVELOPMENT_TRACKER.csv` (dated `2026-12-23`), `MODULE_TRACKER.csv` (dated `2026-12-24`), `OWNER_TASKS.csv`, `TEST_RESULTS.csv`.
- `REQUIREMENTS_TRACE.csv`, `TEST_RESULTS.json`, `UPSTREAM_LOCK.json`.

## 4. Duplicate / Conflicting / Missing Documentation

- **Overlapping / Conflicting Status Docs** (6 files report *different* test counts & file counts from different days): `STATUS.md` (96 tests), `HANDOFF.md` (94 tests, 77 `.rs`), `MODULE_STATUS.md` (94 tests, 23 CLI), `BUILD_STATUS.md` (0 cargo runs, 59 `.rs`), `DEADLINE_STATUS.md` (14 CLI, 59 `.rs`), `reports/DASHBOARD.json` (94 tests, 23 CLI, 77 `.rs`). **Ground truth as of `2026-12-28`**: **86 `.rs` files**, **12 workspace members**, **27 CLI cmds**, **304 locked pkgs**, **112/112 default tests + 6/7 `gui-eframe` tests**.
- **Missing User Documentation**: No end-user illustrated User Manual, no Optitex PDS 25 import walkthrough guide with screenshots, no full Troubleshooting Guide, no complete CLI man-page/reference doc covering all 27 commands.
- **Missing Developer Documentation**: No generated `rustdoc` API documentation, no C11 FFI ABI safety guide covering `linux_v4l2.c` / `win_mf_camera.c` / `win_wpd_mtp.c`.
- **Missing Stage Reports**: Zero `STAGE_01_*.md`..`STAGE_16_*.md` files exist in root.
- **Missing Local-Testing Bundle**: `08-Local-Testing/` (with Antigravity/Codex prompts and 6 checklists) has not been created yet.
