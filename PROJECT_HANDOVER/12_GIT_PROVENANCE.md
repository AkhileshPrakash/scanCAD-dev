# 12 — Git and Project Provenance (`scanCAD by Nexvora`)

Verified directly via `ls -la .git` and `git status` on `2026-12-28T03:47Z`.

## 1. Live Git Metadata Status

- **Is workspace a Git repository?**: **NO** (`NO .git` directory; `git status` returned `fatal: not a git repository (or any of the parent directories): .git`).
- **Current Branch**: **UNAVAILABLE** (no `.git`).
- **Latest Commit SHA**: **UNAVAILABLE** (no `.git`).
- **Uncommitted Modifications**: **UNAVAILABLE** (no `.git`).
- **Remotes**: **UNAVAILABLE** (no `.git` config).
- **Tags / Release Tags**: **UNAVAILABLE** (no `.git`).
- **Repository Visibility**: **UNVERIFIABLE** from sandbox (no network GitHub API auth or credentials).

## 2. Documented Target Repository Names (From Repo Files — Unverified Remotely)

- `Cargo.toml` / `AUTHORS`: `https://github.com/AkhileshPrakash/scanCAD` (designated **protected official repository** in `DEC-009` / `HANDOFF.md`).
- Ongoing development target: `scanCAD-dev` (private; URL pending owner confirmation in `OWN-02`).

## 3. Source Archive Provenance (Verified Live)

| Archive | Path | Size | SHA-256 | Verified |
|---|---|---:|---|---|
| Stage 11 Recovery Archive | `dist/archives/scancad-0.1.0-alpha.0-stage11-recovery-20261228T033717Z.tar.gz` | `593,206 B` | `224ecb9d6b3fd7bd57cf3b6d223f2c4631a17da8250778373a38be556730245b` | **`OK`** (`sha256sum -c`, 304 tar entries) |

- Note: Earlier pre-restart archives (`dist/scanCAD-0.1.0-alpha.0-source.tar.gz`, `dist/SOURCE_MANIFEST.sha256`) referenced in `STATUS.md` / `HANDOFF.md` are **NOT present** on disk.
- Recommendation: Initialize or synchronize the verified snapshot into a clean private `scanCAD-dev` Git checkout on the owner's local PC before creating any release candidate tag (`v0.1.0-alpha.0-rc1`). Never force-push over `scanCAD`.
