# scanCAD by Nexvora — AI engineering handoff v3 — brand revision
23 December 2026 | Documentation-only starter kit | No software or tests have been executed.
Mission: build an original offline Rust-first industrial textile pattern digitizer, with Optitex PDS 25 apparel DXF exchange and camera/phone capture.
This is a new expanded deliverable. The user intends Google AI Studio as primary source-generation tool and local machines for actual compilation, device tests and independent QA.

## Start here (human)
1. Upload the single AI_STUDIO_COMPLETE_SPEC.md to AI Studio or supply this documentation pack's Markdown files. If an upload format is not accepted, paste START_AI_STUDIO.md and supply the specification in sections. Do not assume the archive can be imported as a runnable project.
2. Ask AI Studio to create an original Rust workspace from the specification, initially completing Phase 0 and the first vertical slice. Require the agent to maintain files and status, then progress phase by phase. Export source ZIP or GitHub snapshot as available.
3. Create a private Git repository named scanCAD if needed, only with user authorization. Import generated sources into an isolated checkout. Keep docs in the repository; never replace working source with the documentation-only archive.
4. Compile/run on Windows and Ubuntu using local Antigravity/Codex; send exact failures back to AI Studio. Use independent Codex QA after each milestone. Repeat until required tests pass.
5. Use the physical station and licensed Optitex PDS 25 before claiming validated accuracy or compatibility.
6. Keep the Git repository as authoritative, inspect diffs when syncing, and use an explicit source commit for each build. No publication unless the owner requests it.

## Read order (AI)
START_AI_STUDIO.md -> BRANDING.md -> AGENTS.md -> docs/01_PRODUCT_REQUIREMENTS.md -> docs/02_ARCHITECTURE_CONTRACTS.md -> docs/03_CAPTURE_DRIVERS_PHONE.md -> docs/04_METROLOGY_VISION.md -> docs/05_APPAREL_DXF.md -> docs/06_UI_OPERATOR_WORKFLOW.md -> docs/07_REPOSITORIES_REFERENCES.md -> docs/08_EXECUTION_PHASES.md -> docs/09_TEST_ACCEPTANCE.md -> docs/10_BUILD_RELEASE.md -> docs/11_HANDOFF_TEMPLATES.md. docs/12_PREVIOUS_CORE_BLUEPRINT.md is supporting earlier research; newer documents override any conflicts. Phone file transfer is mandatory V1; native UVC phone capture only where supported; companion app is a separately gated optional extension. LAN transfer is optional and opt-in, never required by core. No cloud AI at runtime.
The single specification concatenates these documents for AI Studio; the ZIP is for humans and agents with filesystem access. Each contains the same content. templates are documentation, not completed results.
