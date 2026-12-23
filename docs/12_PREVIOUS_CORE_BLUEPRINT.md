# scanCAD by Nexvora — engineering blueprint and implementation master prompt

Date: 23 December 2026
Target: Windows 10/11 x64 and Ubuntu 22.04/24.04 x64 (confirm actual target distributions in Phase 0)
Target CAD: licensed Optitex PDS 25 installation
Status: design and documentation-level repository audit; no code compiled, no accuracy or Optitex import result claimed.

## Repository decisions and provenance

| Upstream | Licence reported by upstream | Role | Decision |
|---|---|---|---|
| https://github.com/opopina/fashioncraft | MIT | Apparel DXF AAMA/ASTM | Extract or adapt minimal exporter after inspecting coupling and notices |
| https://github.com/opencv/opencv | Apache-2.0 for 4.5+ | Camera, calibration, segmentation | Core native dependency; stable version only |
| https://github.com/twistedfall/opencv-rust | MIT | Rust bindings | Core; pin matching OpenCV and Rust baseline |
| https://github.com/linebender/kurbo | MIT OR Apache-2.0 | f64 curves, geometry operations | Core; build original contour fitter using tested library primitives |
| https://github.com/emilk/egui | MIT OR Apache-2.0 | eframe native desktop GUI | Core; prefer lightweight renderer, test integrated graphics |
| https://github.com/ixmilia/dxf-rs | MIT | Generic DXF | Optional fallback; not apparel-aware by itself |
| https://github.com/mozman/ezdxf | MIT | Independent parser/audit | QA-only Python environment |
| https://github.com/JinnZ2/PatternBridge | MIT for code; dataset terms vary | Geometry and grading concepts | Reference only; no assumption that vision pipeline is offline or metrically calibrated |
| https://github.com/nodemode-dev/formfabric | Apache-2.0 | Pattern editor concepts | Reference only; full Node/Python/3D stack is unnecessary |
| https://github.com/ksons/astm-parser | Unverified | Independent apparel parser concept | Do not copy or distribute code without affirmative licence |
| https://github.com/FashionFreedom/Seamly2D | GPLv3+ | Comparison application | Separate test application; avoid source integration in a permissive project unless licence strategy changes |
| https://github.com/ShakilDeep/Garment_Pattern_Maker_Latest_Final | Unverified | Rust/WASM garment editor reference | Do not reuse code until licence verified; native PDS support unnecessary |
| https://github.com/tesseract-ocr/tesseract | Apache-2.0 | OCR | Optional deferred feature; verify language data terms |

Key documentation:
- https://github.com/opopina/fashioncraft/blob/main/docs/dxf-aama-astm.md
- https://github.com/opopina/fashioncraft/blob/main/docs/interoperability.md
- https://github.com/opopina/fashioncraft/blob/main/docs/grading.md
- https://github.com/twistedfall/opencv-rust/blob/master/Cargo.toml
- https://opencv.org/license/
- https://legacy-docs.opencv.org/4.x/df/d4a/tutorial_charuco_detection.html
- https://optitex.com/support/
- https://optitex.com/automotive-interiors-furniture-solutions-bundles/
- https://github.com/mozman/ezdxf

FashionCraft documents Rust code at src/garment/dxf_aama/{read,write,template}.rs, R12 ASCII blocks/INSERT, apparel layers, units, and optional RUL grading. This is the first adapter candidate, not proof of its suitability as a standalone library. Its README documents that certain drill-hole data does not round-trip through its own importer; independently test these semantics. Optitex documents exchange-format support, not certification of this proposed writer.

# MASTER PROMPT — copy everything below to Antigravity or Codex

Act as a senior Rust architect, computer-vision/metrology engineer, apparel CAD specialist, native desktop UX engineer, cross-platform release engineer and test engineer. Build the complete original scanCAD by Nexvora application. This is a real product, not a mock-up, demo-only web page, or clone of proprietary NShot or Optitex interfaces.

## 1. Mission and constraints

Digitize flat physical textile patterns (paper, kraft, cardboard) from photographs or a fixed overhead camera into true-scale editable pieces, preserve textile markings, and export apparel DXF-AAMA and DXF-ASTM for Optitex PDS 25. Native PDS output is explicitly out of scope: the user imports the exchange file into licensed Optitex and saves there. No licensing circumvention or proprietary executable modification.

Target low-resource Intel x64 i3 3rd/10th/11th generation systems, 4 GB minimum target and 8 GB recommended. No dedicated GPU, paid service, account, Docker, Electron, web server, mandatory Python/Node runtime, model downloads or telemetry. Core operation must work offline after installation. Rust application with limited OpenCV C++ native dependencies is acceptable; do not misrepresent it as pure Rust. Use development builds and caches on an explicitly selected secondary drive if available; never assume a mount or perform destructive cleanup.

Do not implement 3D garments, automatic marker nesting, size grading or full drafting in V1; those are optional later features. Do not hallucinate patterns or infer missing measurements. Retain uncertainty and require review for low confidence. File inputs and outputs belong to user; no silent uploads. Choose an original product UI, with familiar CAD interactions.

## 2. Execution and repository control

Start with read-only discovery: inspect workspace, free disk/RAM, OS, architecture, Git state, existing user project if any, toolchains, and available authorized test fixtures. Never overwrite an unrelated project. Create an isolated repository and branch. Use Git commits at each milestone. Maintain PLAN.md, STATUS.md, DECISIONS.md, REPO_AUDIT.md, THIRD_PARTY_NOTICES, TEST_MATRIX.md, and RELEASE_CHECKLIST.md. Record all evidence and remaining blockers; do not fabricate tests.

For every proposed upstream inspect exact commit, licence and notices, manifest, dependency graph, release maintenance, source coupling, relevant tests, platform constraints, redistribution terms and any asset/model licences. Record URL, ref, SHA, paths, selected functionality, version, licence, changes, and fallback in a machine-readable upstream manifest. Prefer crates and modular adapters over monolithic forks. Pin rust-toolchain, Cargo.lock, OpenCV and native packages; keep dependency versions mutually compatible. Obtain approval before introducing restrictive or unlicensed code, changing project licence, purchasing anything, or publishing private data.

For FashionCraft inspect src/garment/dxf_aama/read.rs, write.rs, template.rs and actual current tests and type dependencies. Prove isolated import/export with a small spike. If coupled to 3D or app internals, adapt only reviewed MIT code with notices or implement a small independent writer using lawful specifications and fixtures. Never copy proprietary software. Compare with generic dxf-rs and use ezdxf for a separate validator. Do not bundle full FashionCraft, FormFabric, PatternBridge, Seamly2D, web frontend or its AI/physics components.

## 3. Workspace architecture

Create Cargo workspace:
- crates/pattern-core: units, f64 geometry, canonical model, validation, transactions.
- crates/calibration: camera profiles, intrinsics, distortion, planar homography, scale confidence, reference target generation.
- crates/capture: image import, EXIF orientation, webcam selection, frame capture.
- crates/vision: bounded image processing, segmentation, contour hierarchy, feature proposals.
- crates/geometry: robust contour normalization, fitting, self-intersection checks, measurements, optional seam offsets.
- crates/apparel-dxf: AAMA and ASTM dialect profiles; R12 writer/reader as needed.
- crates/project-store: versioned serialization, relative asset references, atomic saving, recovery.
- apps/desktop: eframe/egui native interface, command history, async worker jobs.
- apps/cli: same processing/export APIs, deterministic batch and diagnostics.
- tests/fixtures: synthetic vectors/images and user-authorized physical/reference images.
- qa/: independent Python DXF checks, metrology comparisons, negative tests, test reports.
- packaging/windows and packaging/linux: installers, scripts and manifests.
- docs/: user manual, capture station assembly, calibration SOP, import workflow, known limitations.

Use f64 mm and right-handed 2D Cartesian coordinates in core; image pixel coordinates are explicitly separate. Use tagged units; convert only at adapter boundaries. Use image transforms with documented orientation and EXIF handling. Never mix metres used in an upstream engine with millimetres in core.

Canonical PatternPiece data: stable ID, name, size, quantity, material, cut boundary, optional confirmed sewing boundary, holes/cutouts, tagged internal paths, notches (edge ID, edge arc-length position, kind/depth/width/orientation), drill points, grainline, fold line, annotations, confidence/provenance, original source contour, transform/calibration reference, and review status. Boundary consists of line and cubic segments with explicit joint/corner information. Preserve original contour and fitted version separately. Store unknown semantics rather than guessing. Font and image assets are original or properly licensed.

## 4. Capture and metrology

Support JPEG/PNG local import first; webcam capture via OpenCV videoio second (Windows MSMF/DirectShow or available tested backend, Linux V4L2). Phone and DSLR work through saved full-resolution images; live phone transfer is optional and not a V1 requirement. No requirement for live smartphone integration. Handle camera failure and unavailable device gracefully.

Provide printable ChArUco board and configurable measured fiducial layout; print at 100%, measure real dimensions with an appropriate ruler/caliper, and record actual coordinates rather than trusting paper size. Use a rigid, flat, high-contrast surface, diffuse lighting and fixed camera. All markers and patterns must share the same measurement plane. Document parallax and thickness limits. Do not trust EXIF for absolute scale. Calibrate intrinsic lens distortion using varied board poses and resolution/focus/zoom specific profiles. Per capture, detect four or more distributed non-collinear marker correspondences, solve robust homography after undistortion, check inliers/residuals and independently measured reference distances distributed across the field. Recalibrate after camera/resolution/focus/zoom/mount changes. Reject ambiguous, clipped, blurry or nonplanar captures where a trustworthy correction is unavailable. Allow four-point manual calibration with redundant check lengths; distinguish from full validated lens calibration and warn of uncertainty.

Use low-resolution previews and full-resolution metrology processing. Rectification may use bounded tiled/ROI processing rather than a huge image. Record px/mm, reprojection error, held-out check errors, capture resolution and scale uncertainty. Offer calibration profile export/import and a 100 mm reference-square report; never certify scale from a check used to fit the same transformation. When a single frame lacks adequate spatial resolution/coverage, block claimed 1 mm accuracy; use separate piece photographs or later separately validated multi-image stitching.

## 5. Automatic digitizing engine

Implement the processing pipeline: decode and normalize orientation; rectify; illumination normalization; select background contrast; threshold adaptively/segment foreground; use connected components and contour hierarchy; identify holes/cutouts; perform conservative morphology only if it does not erase textile markings; retain original contours and confidence; reject merged/overlapping pieces rather than silently inventing separation.

Provide thresholds, polarity selection, region selection, brush mask correction, contour overlay and manual trace fallback. Detect candidate corners before fitting; preserve notches and explicit vertices. Split curves at protected features; fit straight segments and cubic Béziers using bounded error and measured tangent continuity where appropriate; adaptively subdivide and sample for DXF at chosen chord-deviation. Test maximum bidirectional boundary deviation, curve length, closure, area and self-intersection. Do not oversmooth a sharp notch or sleeve corner. A fitted contour must be reversible to original and editable.

Feature detection: candidate V/U/slit notch detection by local edge geometry and the captured mask; manual notch confirmation and edge-relative positions. Detect drill holes only where visible and distinguish them from large cutouts. Candidate grainlines using line/orientation/arrow evidence (e.g. Hough-based proposals); do not confuse grainline with fold lines, text or dart legs. Candidate dart/internal line tracing with manual tagging. Optional local OCR for name/size, never authoritative on handwriting. Avoid automatic generation of invisible seam lines: preserve the photographed cut line, allow explicit user-confirmed sew line, never apply seam allowance twice. Optional controlled offset with join settings, collision and curvature checks; fail safely on invalid offsets.

## 6. Original operator workspace

Design a fast CAD-first UI: projects/open image/camera; calibration wizard; detected piece list; scalable grid with world-coordinate rulers; zoom/pan/fit; toggles for photo, mask, raw and fitted contour; snap and selectable points; add/move/delete nodes, corner/smooth and Bézier handles; notch, drill, grainline, fold and dart tools; properties panel for name, size, quantity, material; measure distance, arc length, perimeter and area; mm/cm/inch display without changing stored geometry; undo/redo; autosave/recovery; validation and export preview.

Show persistent calibration status, per-feature confidence and unresolved warnings. Keyboard and mouse workflows; accessible contrast and scalable text. Do not block UI: one heavy job at a time, bounded workers, progress and cancellation. On 4 GB system keep one full-res job at a time; release intermediate images. Store project JSON + relative images with checksummed calibration and source files. Atomic saves, recovery copies; never modify source photograph. CLI and desktop use same engine; headless tests must be real operations, not stubs.

## 7. Apparel DXF contract

AAMA and ASTM are apparel conventions in DXF files, not generic polylines and not separate proprietary .aama or .pds output. Use .dxf, distinctly named dialects; offer generic DXF reference export separately. Study legal normative specs and upstream docs and fixtures. FashionCraft documents R12 ASCII blocks per piece and INSERT, with cut border on layer 1, notches on 4, grain on 7, internal geometry on 8, sewing line on 14, plus metadata and dialect-specific mapping. These are starting points, not a complete standard; verify exact layers/entity types, notch direction/depth, drill, fold, text, units, closed flags, header/style fields and coordinate conventions against authorized Optitex exports. Do not invent unverified semantics or silently drop unsupported data.

Export millimetres at 1:1 by default, with explicit dialect-specific unit information; R12 compatibility must not depend solely on later DXF header variables. Include named unique piece blocks and correct placements; avoid duplicate geometry/mirrored duplicates and preserve quantity/fold semantics. Ensure axis orientation and units are correct. Adaptive tessellation default 0.25 mm chord deviation target, configurable and measured. Validate actual entity count/contours and report loss of semantics; block production export on unreviewed geometry or unsupported required data. Distinguish single size from graded set; never emit fabricated RUL rules. Optional SVG/PDF true scale with print calibration check, JSON project export.

First build a canonical gold reference: rectangle 100x200 mm, asymmetric shape with notch/drill/grain/internal path, then representative T-shirt front/back/sleeve/rib and one polo component. Create AAMA and ASTM separately. Test in licensed Optitex PDS 25 using its version-specific import dialog and matching dialect and working units; compare imported geometry, curve lengths, cut/sew lines and markings. Export the imported pieces back if available; independently compare normalized geometry and semantic features, ignoring entity ordering/placement where appropriate. Use screenshots and measurement ledger. Do not claim native PDS support or certified compatibility until evidence is recorded.

## 8. Performance budgets and dependency policy

Targets (not existing results): idle working set <=200 MiB; typical full-resolution 12 MP photo job peak process working set <=1 GiB; one job at a time by default; typical 12 MP result <=15 seconds on 10th-generation i3 with SSD and <=30 seconds on 3rd-gen i3/8-10 GB if tested; installer <=150 MB each when practical. Report measured process peak and system pressure, OS, exact CPU, storage, image sizes and stages. Adjust budgets only with documented approval; do not pretend they are achieved. A 12 MP 3-channel image is about 36 MB decimal before copies/other buffers. Bound decoded pixels, contours, vertices, files, queues and temporary rectification canvas; no unbounded image or DXF allocation. Use limited OpenCV feature modules (core, imgproc, imgcodecs, calib3d, compatible aruco/objdetect, optional videoio) after version validation; disable unrelated DNN, 3D and GPU paths. Use one worker by default or small configurable pool, profile before optimization. On integrated graphics test eframe glow/OpenGL path and fallback/error handling. Keep runtime free of Python, compiler, LLVM/Clang, Cargo and Node. Native libraries and OS prerequisites must be documented and appropriately bundled/licensed.

## 9. Independent QA and acceptance

Before implementation define fixtures and pass/fail thresholds, consistent units, and test conditions; preserve original truth separately from generated outputs. Independent Codex QA or separate reviewer must run tests against clean candidate commit without relying on developer claims; ask for explicit permission to delegate if external agents or services needed. No fabricated pass results, no deleting tests or loosening thresholds to pass. Report exact commands, exit codes, logs, OS and artifact SHA256.

Automated tests:
- unit: transforms, mm/cm/inch round-trip, orientation, closed boundaries, topology, path length, fitted deviation, feature mapping, serialization, undo/redo.
- property tests: random rigid transforms/scales, nondegenerate contours, export coordinate invariants; reject NaN/infinite/invalid shapes.
- synthetic image integration: rectangles, circles, asymmetric sleeves, notch/fold/drill features and multi-piece scene; known true geometry rendered independently; simulation of perspective, lens distortion, blur, shadows, clutter, low contrast and occlusions; verify rejection as well as success.
- file robustness: corrupt/truncated images and DXFs, EXIF orientation, giant sizes, ambiguous metadata, non-ASCII piece names, read-only directories, cancel, insufficient disk, invalid calibration.
- export: independent ezdxf parse/audit, block/layer/entity and metadata assertion, point/curve and unit comparison; validate every dialect using known reference files.
- UI: file import, wizard, edit, undo, measurement, export, cancel and reopen; no crash, dropped data or UI freeze.
- offline: clean installed system disconnected from network, verify all advertised core features, no download or login.
- release: build Windows and Linux on appropriate OS runners, installer/install/launch/reopen/uninstall/reinstall, correct file associations only if opt-in, preserve user projects, no compiler/runtime prerequisites beyond supported OS and documented bundled dependencies.

Physical metrology test plan:
Use verified rigid reference lengths and independently measured pieces; document reference uncertainty. Capture a grid covering center/corners and at least ten different real pieces including front/back/sleeve/collar/rib/trouser samples where available. Repeat at least 3 captures per piece, vary positions and orientations within supported station limits. Split calibration and independent check distances. Measure real straight lengths, curve samples against trusted reference traces, notch and drill positions, area/perimeter and grain orientation. Compare raw rectified, fitted and imported Optitex versions independently. Record max absolute and RMS error, per-feature failures and repeatability spread. Target for declared supported setup: max straight-distance, bidirectional contour deviation and notch/drill position error <=1 mm after import; repeat capture spread <=1 mm; grainline angle error <=1 degree; known 100mm test within 1mm. Do not claim universal 1mm or factory approval from synthetic-only QA. If reference truth uncertainty is too high, mark inconclusive. If physical station/Optitex unavailable, release as preview with explicit gates, not production-ready.

## 10. Milestones (each ends with evidence and review)

M0: audit and architecture, pin toolchains, verify upstream licences and isolate dependencies, establish fixture/provenance ledger.
M1: vertical slice: image import + manual four-point scale + one contour + minimal validated 1:1 apparel DXF. Obtain Optitex 25 sample import early; do not wait until UI completion.
M2: intrinsic/per-capture calibration, multi-piece segmentation, reliability/error gating.
M3: geometry and protected feature detection, edit/measure/undo/metadata, project files.
M4: AAMA/ASTM profiles, validation and export previews, regression and physical metrology.
M5: polish native UI, webcam, offline batch CLI, performance and compatibility testing.
M6: clean installs, documentation, licence notices, release artifact manifests and independent QA. Optional OCR/advanced stitching only after core acceptance.

At each gate output changed paths, commit, exact tests, results, evidence paths, known failures, resources consumed, and next step. Resume after failure from recorded last valid milestone. Ask before substantial scope changes. If no Optitex access, generate a compact sample DXF pack, measurement table and operator test worksheet so the user can validate on Windows. Do not report the gate passed until completed.

## 11. Packaging and release

Build native x86_64 packages. Windows: MSVC release binary and required redistributable DLLs, installer via NSIS or WiX/MSI plus portable ZIP; include licence notices, uninstall and opt-in shortcuts, avoid admin unless required. Ubuntu: target specified LTS baselines and glibc compatibility, .deb with desktop entry, icons, dependencies plus portable tar.gz where practical; document any dependencies that must be preinstalled for an offline installation and provide a lawful offline bundle if needed. No need for a dedicated GPU, optional hardware drivers supplied by camera vendor. Test actual target OS versions; do not imply one build works on every Ubuntu distribution.

Release layout:
scanCAD-v0.1.0-preview/
  Windows/scanCAD-Setup-x64.exe
  Windows/scanCAD-Portable-x64.zip
  Ubuntu/scancad_0.1.0_amd64.deb
  Ubuntu/scancad-linux-x64.tar.gz
  Samples/ (authorized synthetic/physical and Optitex sample outputs)
  Documentation/ (install, user guide, calibration SOP, Optitex import and troubleshooting)
  QA/ (independent reports, metrics and release gate checklist)
  Source/ (source snapshot, commit, lockfile, rebuild instructions)
  THIRD_PARTY_NOTICES
  SBOM (SPDX or CycloneDX, native and Rust dependencies)
  SHA256SUMS
  RELEASE_MANIFEST.json

Use cargo fmt --check, cargo clippy with reviewed warnings, cargo test --workspace --locked and release build, plus QA tooling, cargo audit/deny on pinned dependencies and native dependency inventory; network for build-time package retrieval only when allowed. Document dependency vulnerabilities with mitigation and unresolved results. Record provenance and SHA256 on installers and bundle. Signed releases only if legitimate signing credentials available; otherwise clearly identify unsigned artifacts, do not tell users to disable OS security. Test clean offline installation. Never claim release ready unless requirements and evidence actually pass.

## 12. Final deliverable

Provide complete runnable source, documented actual build and install commands, tested installers, portable packages if successful, architecture, upstream provenance and notices, exact fixture licences, sample AAMA/ASTM files, QA evidence, physical accuracy report and Optitex import report, resource measurements and limitations. Keep one clean final distributable folder, separate build and raw test logs, and no private factory photos in public repository. Do not publish or push externally without authorization. Start now with Phase 0 audit and the smallest vertical slice. Finish the full scope iteratively; never substitute placeholders, pretend outputs, or claim unperformed validation.
