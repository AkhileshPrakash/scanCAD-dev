# BUGS.md — scanCAD by Nexvora

Status legend: `OPEN` | `IN_PROGRESS` | `FIXED_UNVERIFIED` | `VERIFIED` | `WONT_FIX`

| Bug ID | Severity | Area | Description | Repro / Evidence | Status | Resolution |
|---|---|---|---|---|---|---|
| BUG-001 | Minor | Branding | Stale draft publisher spelling `Nexvor` across imported docs and Turn 1 scaffold instead of owner-finalized `Nexvora` | `grep -rnI 'Nexvor\|nexvor' .` matched 11 files | `VERIFIED` | Replaced all stale `Nexvor` references with `Nexvora`; `scripts/check_branding.sh` passes |
| BUG-002 | Major | Repo Hygiene | Auto-generated Turn 1 Vite/React browser scaffold existed in root alongside native Rust specification repo | Root contained `src/`, `package.json`, `vite.config.ts`, `tsconfig.json`, `index.html`, `bun.lock` | `VERIFIED` | Removed all web preview source/build files per `DEC-004` upon plan approval; only `metadata.json` retained for AI Studio applet metadata |
| BUG-003 | Minor | Branding CI | Initial `scripts/check_branding.sh` self-matched its own regex and a test string literal in `brand.rs` | First run exited `1` | `VERIFIED` | Excluded `check_branding.*` from grep and updated `brand.rs` test; re-run passes |
