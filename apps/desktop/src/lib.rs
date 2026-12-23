#![forbid(unsafe_code)]
//! Native `eframe`/`egui` desktop shell for **scanCAD by Nexvora**.
//!
//! Full interactive UI lands in Phase P5 (`P5-T03`) once `eframe`/`egui` dependencies
//! are audited in `UPSTREAM_LOCK.json` and tested on Intel 3rd/10th/11th-gen i3 graphics.

pub mod calibration;
pub mod canvas;
pub mod export;
pub mod properties;
pub mod workspace;
