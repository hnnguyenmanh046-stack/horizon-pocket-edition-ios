//! iOS bridge reuse policy. A JVM-only probe cannot later become a Fabric JVM.
/// Existing Fabric bridge does not prove mod compatibility; it merely reports startup returned.
pub(crate) fn check_reuse(existing_fabric: bool, requested_fabric: bool) -> Result<(), &'static str> {
    if requested_fabric && !existing_fabric {
        return Err("The JVM is already running without Fabric (for example, a bridge probe); restart the app before starting Fabric mods");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_probe_never_masquerades_as_a_mod_loader() {
        let e = check_reuse(false, true).unwrap_err();
        assert!(e.contains("restart"));
        assert!(e.contains("without Fabric"));
    }
    #[test]
    fn compatible_existing_states_can_be_reused() {
        assert!(check_reuse(false, false).is_ok());
        assert!(check_reuse(true, true).is_ok());
        assert!(check_reuse(true, false).is_ok());
    }
}
