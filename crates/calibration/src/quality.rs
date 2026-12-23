/// Checks nominal sampling density against the provisional `0.50 mm/px` guideline.
/// Passing sampling alone does NOT prove physical `<= 1 mm` accuracy.
pub fn assess_sampling_mm_per_px(sampling_mm_per_px: f64) -> Result<Option<String>, String> {
    if !sampling_mm_per_px.is_finite() || sampling_mm_per_px <= 0.0 {
        return Err("Sampling density must be a positive finite number.".to_string());
    }
    if sampling_mm_per_px > 0.5 {
        Ok(Some(format!(
            "Nominal sampling {sampling_mm_per_px:.3} mm/px is coarser than the 0.500 mm/px guideline; consider a smaller capture area or higher resolution."
        )))
    } else {
        Ok(None)
    }
}
