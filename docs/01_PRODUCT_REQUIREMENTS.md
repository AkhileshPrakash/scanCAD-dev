# 01 — Product requirements and scope

## Product vision
Replace tedious manual tracing of flat paper/cardboard textile templates with calibrated still-image capture, automatically proposed boundaries/markings and operator-confirmed CAD geometry. The output must work with the user's Optitex PDS 25 workflow, not replace its grading, marker or production-cutting functions. Typical objects: shirt front/back, sleeves, collars, cuffs, neck rib, polo placket, pockets, trousers, irregular/folded pieces (only flat capture is supported). A photograph of an assembled garment is not a flat pattern and must not be offered as equivalent.

## Target and priorities
Windows 10/11 x86-64 (test exact maintained editions; offline use is not an OS security guarantee), Ubuntu 22.04 and 24.04 amd64, Intel 3rd-gen i3/10 GB RAM old PC and i3 10th/11th gen 8 GB laptops, lower target 4 GB RAM. CPU-only metrology; integrated graphics UI. Test actual GPU driver fallback. Storage configurable, including user's secondary SSD on Linux and separate drive on Windows. No network needed for core operation after installation. V1 required features below; V1.1 candidate extension must not block V1. No subscriptions, mandatory telemetry, paid runtime, cloud storage, login, Docker, Electron, background AI downloads.

| ID | Requirement | Acceptance evidence |
|---|---|---|
| REQ-01 | Local JPEG/PNG import and original preservation; Android/DSLR copied images | Known images, EXIF orientation, source hash unchanged |
| REQ-02 | USB webcam selection, mode negotiation, preview, still, disconnect recovery | Windows and Ubuntu physical test |
| REQ-03 | Phone via OS file transfer without debugging; UVC only when device advertises it | Samsung M20 or equivalent older phone file import; compatible UVC device if available |
| REQ-04 | Intrinsic camera profile and per-capture metric planar calibration, manual fallback | Calibrated grid and independent checks |
| REQ-05 | Multiple separated pieces; foreground/mask editor and raw geometry | Synthetic and real multi-piece images; reject overlap |
| REQ-06 | Protected corners, curves and feature proposal with correction | Curve deviation and notch preservation |
| REQ-07 | Confirm notches, holes, cutouts, grain, folds, darts, internal paths, labels and quantity | Feature ledger plus manual review |
| REQ-08 | Local CAD editor zoom/pan/rulers/snaps, points/handles, units, dimensions, undo/redo | Real user task tests |
| REQ-09 | Versioned project, autosave, atomic recovery and source provenance | Restart and forced interruption tests |
| REQ-10 | AAMA and ASTM separate DXF profiles, true scale, independent audit and Optitex import | Golden files, licensed PDS 25 manual evidence |
| REQ-11 | CLI on same core, batch with bounded memory, deterministic results | CLI/GUI parity and error exit codes |
| REQ-12 | Local operation without internet, no extra runtime toolchain on operator PC | Network-disconnected clean system |
| REQ-13 | Installer/uninstall, portable bundle, notices, manifest and checksums | Both OS installation smoke tests |
| REQ-14 | Accuracy and performance budgets | Physical metrology plus hardware benchmarks |
| REQ-15 | Explicit validation status/errors, no silent feature loss, draft export labelling | Negative tests and warning screenshots |
| REQ-16 | Local diagnostics and no unintended transfer of user patterns | Privacy and offline test |
| EXT-01 | Android companion app: full-resolution still transfer and optional preview | Separate Android device QA; optional V1.1 |
| EXT-02 | Direct DSLR tethering for listed models | Separate USB/PTP tests; optional |
| EXT-03 | OCR and validated multi-image capture | Separate acceptance and licensing |
| EXT-04 | Native CAD import for comparison or optional seam offset | Validated format/geometry tests; no PDS reverse engineer |

Minimum success workflow: place a flat cardboard pattern with measured fiducials; take uncropped image; import; resolve calibration or reject; detect and review boundary; add or confirm textile markings; verify length and scale; save project; export selected AAMA or ASTM; import into PDS and compare. If the measured boundary is a cut line, preserve it and don't add allowance. If only sew line is visible mark source semantics and let operator explicitly choose what to generate. Never assume size, left/right, fabric quantity, internal markings, grading or symmetry.

## Success measures
1 mm max absolute straight-distance, contour and notch/drill position error under declared supported capture setup, independently measured after Optitex import. Repeat spread <=1 mm, grain angle <=1 degree. These are targets, no guarantee. Nominal sampling preferably <=0.5 mm/pixel (smaller capture area or higher resolution if inadequate), not a proof of accuracy. Idle working set <=200 MiB, 12MP job peak <=1 GiB, one job at a time, typical 12MP <=15 sec i3 10th-gen SSD or <=30 sec i3 3rd-gen if measured, installer aim <=150 MB; record actual deviations. Calibration uncertainty or ambiguous feature must block a production-designated export. Draft export can be explicitly labelled and includes warnings; never claim approval.
