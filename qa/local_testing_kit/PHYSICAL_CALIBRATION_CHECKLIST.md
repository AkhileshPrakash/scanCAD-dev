# Physical Calibration & Measurement Accuracy Checklist
- [ ] Print `05-Calibration-Targets/charuco_DICT_4X4_50_board.svg` at **100% scale (no Fit-to-Page)**.
- [ ] Measure the 100.0 mm check bar with a physical ruler/caliper; record actual mm.
- [ ] Capture board from flat and slightly tilted angles.
- [ ] Run ChArUco detection & calibration in GUI Calibration Wizard or `scancad detect-aruco`.
- [ ] Save camera profile JSON, reload after app restart.
- [ ] Run drift check (`scancad check-drift <expected> <measured> 0.5`).
- [ ] Photograph a physical 100×200 mm rectangle pattern -> digitize -> verify exported DXF dimensions within ±0.5 mm.
