#![forbid(unsafe_code)]
//! Native `eframe`/`egui` desktop shell for **scanCAD by Nexvora**.
//!
//! Framework-independent state modules (`workspace`, `camera`, `calibration`, `canvas`,
//! `properties`, `export`) compile and unit-test without GUI libraries; enable `gui-eframe`
//! once `eframe`/`egui` versions are audited and pinned in `UPSTREAM_LOCK.json`.

pub mod calibration;
pub mod camera;
pub mod camera_live;
pub mod canvas;
pub mod export;
pub mod grading;
pub mod mobile_receiver;
pub mod properties;
pub mod ui_eframe;
pub mod workspace;
