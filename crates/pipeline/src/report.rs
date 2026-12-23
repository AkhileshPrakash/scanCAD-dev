use scancad_pattern_core::{DISPLAY_LOCKUP, ExportReport};

pub fn format_export_summary(report: &ExportReport) -> String {
    format!(
        "{DISPLAY_LOCKUP} | Export {} | Disposition: {:?} | Units: {} | Pieces: {} | Notches: {} | Drills: {} | Grains: {} | Internals: {} | Warnings: {}",
        report.profile,
        report.disposition,
        report.units,
        report.piece_count,
        report.notch_count,
        report.drill_count,
        report.grain_count,
        report.internal_count,
        report.warnings.len(),
    )
}
