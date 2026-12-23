# 08 — Execution procedure and milestones (AI Studio first)
## General workflow for any agent
Before execution inspect repository and environment read-only: Git status/branch, available OS/RAM/disk, rustc/cargo toolchain, compiler and OpenCV availability, input fixture permissions. No filesystem assumptions. Use separate project directory and build caches on user-selected drive. Review uncommitted changes; stop conflicting edits. Read AGENTS and docs, compare requirement matrix and identify last incomplete gate. Plan current task with files and acceptance tests, implement small changes, run available tests, update artifacts and status, commit if Git available. Never create empty success-only stubs. If no shell or Git tools, generate source in platform workspace or complete file-by-file handoff; label unverified. Maintain working snapshots and exact commit for candidates. No remote publication unless authorized; default private repository. On failure preserve logs, reproduce smallest case, fix in focused commit, re-run relevant and regression tests, update status and resume. Do not erase failing tests. If changing thresholds/architecture ask owner and record reasoning. Test hardware/Optitex outside AI Studio; do not claim access.

| Phase | Work package (dependencies) | Deliverable/gate |
|---|---|---|
| P0 | Read docs; toolchain/OS and legal audit; create repository scaffold, manifests, requirement matrix, CI skeleton | Build minimal core on available native host; verified audit or blockers; pinned dependencies after testing |
| P1 | Core units/piece model, read JPEG/PNG, manual point-to-mm mapping, one foreground contour, simple DXF proof, CLI | Synthetic 100x200 and asymmetric shape; independent parse; actual Optitex sample test early or blocked |
| P2 | ChArUco intrinsics, per-image fiducials, quality/rejection, heldout validation, multi-piece segmentation, manual mask | Calibration report, synthetic perspective tests, real grid checks if available |
| P3 | Corner-aware fitting, topology, feature candidates, editor commands, measurement and seam semantics | Geometry tests, editable paths, repeatable project state, no notch loss |
| P4 | Complete separate AAMA and ASTM profiles, metadata, report and regression fixture pack | Independent DXF check, both dialect imports in real PDS or blocked; no unsupported feature claimed |
| P5 | Desktop UI, project/autosave/recovery, UVC Windows/Linux, phone import, camera capabilities, CLI batch | Actual GUI and device test, documented offline/manual fallback |
| P6 | Physical metrology, low-RAM optimization, performance and robustness | Physical fixture report, all capture conditions and accuracy; independent reviewer report |
| P7 | Release builds, clean OS installs, docs, licence notices, SBOM, manifest, final QA | Both OS installers verified; production gate or explicitly preview |
| P8 | Optional Android companion, DSLR tether, OCR/stitching | Separate gates; not part of V1 readiness unless owner reprioritizes |

Parallel work is not required: generate a working vertical slice before implementing the rest. For P1 include generic proof DXF AND initial AAMA adapter if feasible; no generic-file success claimed as apparel support. Native toolchain missing? continue producing code/docs but mark gate NOT_RUN and ask local operator to verify. Never make app preview the acceptance criterion.

## AI Studio user procedure
1. Start AI Studio Build or code-generation workspace. Upload complete Markdown specification (if attachment unsupported paste sections), include START prompt. Request Phase 0 audit then Phase 1 files; preserve existing generated files.
2. Ask to list tree, file paths, dependency versions, requirements and tests before generating further. If agent insists on web frontend, restate native Rust requirement. No Gemini API runtime.
3. Use available Code/Export ZIP or GitHub integration if present; Google documents GitHub import/sync and ZIP export but product UI may vary. Review privacy and repo permissions, no secrets. Keep a single canonical private repository; if direct integration unavailable download ZIP, inspect and copy changed sources into isolated local Git checkout. Do not overwrite .git or private data. Compare diffs and reconcile rather than silently taking newest export.
4. Local builder: read AGENTS.md, build the exact snapshot on Ubuntu and Windows using docs/10, generate machine-readable failure/evidence handoff (docs/11). Feed exact failing file/line/compiler and reproduction to AI Studio. Ask it to fix cause, not hide failure.
5. Independent Codex reviewer: checkout exact commit separately; read spec and run tests against actual outputs; report pass/fail/not-run and artifacts. Provide small failing fixtures where authorized. Owner executes physical SOP and Optitex test.
6. Repeat P2-P7. Ask AI Studio to continue from STATUS and latest Git snapshot, not rewrite project. Keep history via Git tags for accepted milestone; create release candidate only at P7. No public release/publish without owner.

## Suggested continuation messages
- "Read STATUS.md and all specs; implement only the next incomplete phase. Preserve previous features and tests. Output changed paths, real tests and blockers."
- "Fix the attached local build failures for this exact snapshot without changing architecture. Add regression tests and report what was not run."
- "Create AAMA and ASTM sample fixtures with independent measurement truth. Do not invent Optitex import results; generate the manual worksheet."
- "Perform an independent review against requirement IDs. Return actionable finding with file, reproduction, severity and recommended correction. Do not modify the candidate until owner permits."
