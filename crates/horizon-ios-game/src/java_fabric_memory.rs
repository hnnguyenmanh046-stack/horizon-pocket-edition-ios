//! Conservative iOS-only experiment gate; this is not an iOS memory guarantee.
const MIN_AVAILABLE: u64 = 768 * 1024 * 1024;

pub(crate) fn check(available: Option<u64>, high_heap: bool) -> Result<(), &'static str> {
    let min_available = MIN_AVAILABLE + if high_heap { 256 * 1024 * 1024 } else { 0 };
    match available {
        None | Some(0) => Err("Cannot determine available app memory for experimental Fabric"),
        Some(n) if n < min_available => {
            Err("Not enough available app memory to attempt experimental Fabric")
        }
        Some(_) => Ok(()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fails_closed_without_a_memory_estimate() {
        assert!(check(None, false).is_err());
        assert!(check(Some(0), false).is_err());
        assert!(check(Some(MIN_AVAILABLE - 1), false).is_err());
    }
    #[test]
    fn larger_heap_requires_more_headroom() {
        assert!(check(Some(MIN_AVAILABLE), true).is_err());
        assert!(check(Some(MIN_AVAILABLE + 256 * 1024 * 1024), true).is_ok());
    }
    #[test]
    fn passing_gate_is_not_a_device_safety_proof() {
        assert!(check(Some(MIN_AVAILABLE), false).is_ok());
        assert!(check(Some(u64::MAX), false).is_ok());
    }
}
