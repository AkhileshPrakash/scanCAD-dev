# 02 — Repository, architecture and contracts

## Files to create in actual Git repository
```
scanCAD/
 README.md AGENTS.md LICENSE (owner decision) THIRD_PARTY_NOTICES
 Cargo.toml Cargo.lock rust-toolchain.toml .gitignore
 STATUS.md DECISIONS.md UPSTREAM_LOCK.json REQUIREMENTS_TRACE.csv TEST_RESULTS.json RELEASE_GATE.md
 docs/ (all supplied numbered documents, plus operator/developer manuals)
 crates/
   pattern-core/src/{lib,units,model,validation,commands}.rs
   calibration/src/{lib,profile,homography,quality,targets}.rs
   capture/src/{lib,file,device,backend_windows,backend_linux}.rs
   vision/src/{lib,segment,contours,feature_proposals}.rs
   geometry/src/{lib,fit,topology,measurement,offset}.rs
   apparel-dxf/src/{lib,aama,astm,writer,validation}.rs
   project-store/src/{lib,schema,atomic,recovery}.rs
   pipeline/src/{lib,jobs,workflow,report}.rs
 apps/desktop/src/{main,workspace,canvas,calibration,properties,export}.rs
 apps/cli/src/main.rs
 apps/android-companion/ (optional separate Gradle project; no desktop dependency)
 assets/ (licensed icons, printable calibration targets)
 tests/fixtures/{synthetic,expected,authorized_local}/
 qa/{dxf,metrology,offline,performance,manual}/
 scripts/{bootstrap,build,test,package}.{sh,ps1} (appropriate platform scripts)
 packaging/{windows,linux}/
 .github/workflows/{ci,release}.yml
```
Paths illustrative but preserve stable module ownership; use directories/modules consistent with Rust rules. Cargo application workspace uses edition/toolchain compatible with chosen library releases; use Rust stable pinned after actual dependency audit, avoid guessing latest versions. Cargo.lock committed. Project licence pending owner decision; recommend Apache-2.0 for original code, subject to owner approval and compatibility, keep all upstream notices.

Dependencies: pattern-core has no OpenCV/GUI/OS calls. geometry depends on core and Kurbo. calibration/capture/vision can depend on limited OpenCV (thin adapter); capture does not depend on GUI. project-store owns schema and migrations. apparel-dxf depends on core/geometry, not capture. pipeline orchestrates these, GUI and CLI use pipeline. No dependency cycle. Optional camera and companion features must be separately testable; baseline file import cannot depend on network/server/phone. Use a mock CaptureSource for tests and a real source for operation.

## Core model (conceptual fields; implementation must serialize deterministically)
Mm(f64 finite), PixelPoint, WorldPointMm; do not alias unit types. World x right, y up, pixel x right y down; transform exactly once. Transform matrices direction named in field names; include orientation and covariance/uncertainty where measured. All distances stored mm, display conversion only. Origin is explicit board/world origin. Piece local origin/placement separate from contour coordinates.
- Project v1: schema_version, project_id, title, created_at, revision, sources, profiles, captures, pieces, approved_export_history, warnings. Stable IDs; relative paths only, reject path traversal. Unknown newer versions fail safely, backup before migrations.
- SourceImage: id, relative immutable path, SHA256, mime, byte count, original dimensions, EXIF orientation, normalized dimensions. Avoid copying GPS/device personal info into exports; source file retained locally.
- CalibrationProfile: id, camera/lens/resolution identity, focus/zoom mode, intrinsic matrix/distortion, calibration board dimensions and marker coordinates, per-view errors, profile timestamp, version, status; immutable revision.
- CaptureTransform: source_id/profile_id, oriented pixel-to-undistorted mapping, world homography, world limits, inliers/residuals, independent check measurements, sampling px/mm, quality flags, uncertainty budget. Unknown metrics stored null, not zero. 
- PatternPiece: id, source_id, transform_id, piece_name, size (optional), quantity, material (optional), handedness, on_fold status, raw_contour, closed CutBoundary, optional confirmed SewBoundary, internal_paths, holes, notches, drill_points, optional grain/fold lines, annotations, confidence, provenance and review_state.
- Path: ordered segments Line(start,end) or Cubic(start,c1,c2,end), stable segment IDs, joint type corner/smooth, closed flag. Validate positive lengths, closure, finite coordinates, non-crossing where required, winding consistent (outer and hole opposite), holes inside outer. Store raw contour separately; edited path never overwrites capture.
- Notch: type V/U/slit/unknown, edge_id + arc-length offset in mm, depth/width/inward direction if known, anchor world point, source and review. Relocate by stable edge mapping or invalidate after edits instead of attaching blindly.
- Feature: typed geometry, evidence source (automatic/manual/imported), status proposed/confirmed/rejected/unknown; no made-up certainty. Grain = directed line with known orientation if arrow visible, otherwise undirected; role explicit.
- ExportReport: profile (AAMA/ASTM/generic), units, source project revision and hash, piece/feature count, tessellation settings, validation flags, warnings/losses, output hash and disposition DRAFT/REVIEWED (not a substitute for factory acceptance).

## Interface contracts
CaptureSource: list capabilities -> open selected device+mode -> preview latest bounded frame -> still capture returns bytes+metadata -> close, cancel. Frame carries width,height,pixel format,timestamp, source ID and mode; camera API readbacks actual values. Use Result with typed errors and retry only if safe. Do not require Send for platform handles if unsupported; keep owner thread.
CalibrationEngine: fit_intrinsics(board, observations)->profile; solve_capture(profile, detected_marker_coords, measured_world_coords, heldout_refs)->transform+report; manual transform marks limited confidence. Never use heldout data for fitting.
VisionEngine: detect(rectified image, ROI, parameters, cancellation)->raw contours, masks, proposals, diagnostics.
GeometryEngine: fit(raw contours, protected anchors, tolerance)->path+residuals; validate; measure; apply reversible edits.
Exporter: validate(snapshot, dialect)->errors/warnings; export(snapshot, options, writer)->report; independent verifier never calls same writer for validation.
Job manager: bounded queue, progress, cancel token, discard stale results by project revision. UI rendering never blocks on full-resolution work. Capture/processing owns buffers, drop after use. No remote network by default.
Persistence: save to sibling temporary file, flush and replace atomically with platform-appropriate method; preserve previous valid version, verify load. Original source copied only with permission and immutable hash. Avoid following unsafe paths; recovery UI has clear choice and provenance.

Workflow state: EMPTY -> SOURCE_SELECTED -> CALIBRATION_UNVERIFIED -> CALIBRATED or REJECTED -> SEGMENTED -> EDITING -> REVIEWED -> EXPORT_VALIDATED -> EXPORTED. Draft can be exported only explicitly with warning manifest, not as accepted production. Editing calibration/geometry invalidates downstream review/export status. On failure retain last valid snapshot, log error code, show recovery action. CLI nonzero exit for invalid, unsupported, cancelled, I/O or unmet production gate; document exact codes in implementation.
