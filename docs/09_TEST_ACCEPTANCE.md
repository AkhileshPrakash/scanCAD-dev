# 09 — Test matrix, QA and release acceptance

## Evidence principles
Test exact candidate SHA on separate clean checkout, record UTC timestamp, OS/version, CPU/RAM, camera/model/resolution, toolchain/lockfile hash, command, exit code, fixture hash, metrics and evidence locations. PASS only observed success. FAIL means observed failure; NOT_RUN means no execution; BLOCKED means prerequisite missing; INCONCLUSIVE means measurement confidence inadequate. Independent reviewer cannot treat writer self-reader as independent. Prioritize positive and negative cases. Tests should be deterministic with seeded random inputs when needed. Never claim completion from code generation or screenshots alone.

| Test ID | Requirements | Procedure / expected |
|---|---|---|
| T01 | R01 | valid JPEG/PNG with rotations 1-8; normalized dimensions/coordinates correct, original hash unchanged; corrupted and huge images rejected |
| T02 | R02 | native UVC enumeration, select actual mode, preview/still; unsupported mode, device busy, permission denied, disconnect and reconnect; no crash |
| T03 | R03 | older Android USB file copy; original resolution and orientation; unplug/failed transfer leads to clear message; UVC phone conditional, not fail V1 if device lacks feature |
| T04 | R04 | grid and fiducials with known independent distances; verify corners and center, homography/inverse, wrong markers, missing points, degenerate fit, changed zoom/resolution invalidated |
| T05 | R04/R14 | lens and perspective synthetic rendering from independent vector truth; image noise/blur/shadow; false confidence prevented |
| T06 | R05 | multiple separated outlines and holes; touching/overlap/clipped components rejected or manual review; no invented geometry |
| T07 | R06 | asymmetric outline, straight, arcs, sharpV notch, closed shape, no intersections; bidirectional error bounded, corner/notch preserved |
| T08 | R07 | add/change/reject notch, drill, cutout, grain, fold, dart; no double representation; edit invalidates feature if anchor invalid |
| T09 | R08 | zoom/pan/snap, unit toggles, edit, undo/redo, arc length/area/perimeter and path closure; state equals reference |
| T10 | R09 | save/reopen, corrupt/unsupported schema, permission denied, insufficient disk, forced interruption; old valid project remains |
| T11 | R10 | independent ezdxf parse/audit both dialects, block/layer/entity closure, units, unique names, placement, metadata and losses; source truth compare |
| T12 | R10 | licensed Optitex 25 actual import both profiles; piece count, names, units and all supported semantic features, measure and save |
| T13 | R11 | CLI/GUI same output geometry, deterministic run, bounded batch, invalid input exit codes, cancel |
| T14 | R12/R16 | disconnect network after fresh install; file calibration/edit/export works, no required external services, no hidden upload |
| T15 | R13 | Windows and Ubuntu clean install, run without compiler/Node/Python, save/reopen/export, uninstall retains user data; portable smoke |
| T16 | R14 | physical metrology below; error maxima and repeat spread within supported limits |
| T17 | R14 | 12MP cold/warm jobs idle/peak memory and duration, no UI lock; benchmark exact hardware |
| T18 | R15 | draft vs reviewed export, warnings for missing calibration/markings, explicit unsupported loss, no silent changes |
| T19 | EXT01 | Android device camera permissions, actual still dimensions, QR/pairing expiry if optional LAN, no public exposure, local cancellation/unplug, full-res checksum |
| T20 | EXT02 | supported DSLR models: PTP/file route, mode and transfer, device busy/unplug; unsupported safe fallback |

Rxx denotes REQ-xx. Add property tests for unit conversions, random rigid transformations, closure/orientation, topology, transform roundtrip, finite numbers, out-of-range geometry, collision names, unicode, duplicate IDs. Use synthetic vector truth generated separately from fitter/exporter. Keep fixture provenance/licence (synthetic original, owner authorized, public licence verified); no third-party copyrighted patterns without permission. Include rectangles/circle/polygon and asymmetric garment-like front/back/sleeve/collar/rib/placket, notches, drill, holes and grain. Independently generated warped/rasterized scenes, blur/shadow/occlusion, random seeds. Build parser checks independent of writer and calculate original expected measurements. Inspect actual DXF units/dialect entities not only successful parse.

## Physical metrology SOP
Use independently measured rigid references (record instrument accuracy), trusted reference digitization/traces for curves or mark inconclusive if unavailable. Measure grid center/corners/check lengths along x/y/diagonal; 10 or more pieces, each at least 3 captures, orientations/positions vary within declared station. Include shortest/smallest and largest supported piece, curves and notches. Capture source original; record profile and settings; compare source truth vs rectified raw, fitted and imported CAD geometry. Use maximum absolute deviation and RMS, direction of bias, repeat range, confidence, failure count. Independent checks not used to solve H. Required conditions for validated setup: last-stage straight dimensions <=1mm max abs, bidirectional contour <=1mm, notch/drill position <=1mm, repeat spread <=1mm, grain <=1 degree, 100mm fixture within 1mm. Reference uncertainty must support claims. Report per-feature failures, no averaging-away large error. Industrial certification not claimed; if absent physical tests preview only. Photograph must be flat under supported lighting/resolution and camera geometry. Calibration profile invalidated by relevant changes.

## Performance tests
4GB target and 8-10GB machines as available; note OS baseline memory and app working set/peak RSS, native buffers and task duration (decode/calibration/segmentation/fit/write). 12MP source, typical 1 and 4 separated pieces, cold/warm runs 3 times; report median/max. Idle <=200MiB target, full job <=1GiB, 15s i3 10th-gen/30s i3 3rd-gen target and installer <=150MB aim. Use Windows Task Manager/Performance counters or measured process tools; Linux /usr/bin/time -v and appropriate process RSS; account for child processes and shared native libraries. No dedicated GPU; integrated renderer smoke. Test cancellation, large image limit, prolonged session, no linear memory leak over repeated jobs. If not meeting budget report exact bottleneck, propose smaller ROI/worker/buffer reuse and retest. No deleting user data or disabling security.

## QA and release gate
Developer unit+integration tests first, independent reviewer separately reruns native tests and validates result files, user physical and Optitex tests last. All REQ items mandatory unless expressly scoped out by owner; optional extensions not production gate. If mandatory tests fail or not run, do not mark factory-ready. Preview may deliver with clearly labelled limitations and disabled unverified capabilities or explicit draft export. Archive exact commit, test/evidence reports, signed/unsigned state, SHA256, dependency and licence review, release gate. Unresolved issues severity critical/major/minor, reproducible steps, expected/actual, owner and retest. Never use a blanket "all pass" without individual test IDs and evidence.
