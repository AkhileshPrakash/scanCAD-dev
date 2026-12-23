/// Seam allowance offsetting is NEVER inferred or enabled silently.
/// Optional explicit offset (with join/collision checks) is scoped to P8 (`EXT-04`).
pub fn explicit_offset_not_enabled() -> Result<(), &'static str> {
    Err("Automatic seam offset is disabled: preserve exact digitized boundary role and never infer unseen seam allowance.")
}
