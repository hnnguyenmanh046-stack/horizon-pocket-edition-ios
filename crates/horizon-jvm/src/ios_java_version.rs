//! Minimum-version guard for the experimental 26.3 Fabric path.
//! Passing this guard does not prove modules, mappings, or runtime compatibility.

fn feature(java_version: &str) -> Option<u32> {
    // Runtime.version().toString(): for example 25, 25.0.1+8, or 25-ea+15.
    let feature = java_version.split(['.', '+', '-']).next().unwrap_or("");
    if !feature.is_empty() && feature.bytes().all(|b| b.is_ascii_digit()) {
        feature.parse::<u32>().ok()
    } else { None }
}

/// Version 25 is specified by the game metadata. Newer runtimes pass the minimum
/// check but still need an explicit compatibility warning and real-device testing.
pub(crate) fn is_expected_feature(java_version: &str) -> bool {
    feature(java_version) == Some(25)
}

pub(crate) fn require_for_game(game_version: &str, java_version: &str) -> Result<(), String> {
    if game_version != "26.3" {
        return Err("Java version check only configured for Minecraft 26.3".into());
    }
    match feature(java_version) {
        Some(n) if n >= 25 => Ok(()),
        Some(n) => Err(format!("Minecraft 26.3 requires Java 25 or newer; Java {n} was detected. Restart the app with a suitable runtime.")),
        None => Err("Could not identify the Java runtime version for Minecraft 26.3. Restart the app and check the bundled runtime.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_modern_version_shapes() {
        for v in ["25", "25.0.1+8", "25-ea+15", "26.0.0"] {
            assert!(require_for_game("26.3", v).is_ok(), "{v}");
        }
    }
    #[test]
    fn newer_runtime_does_not_claim_expected_version() {
        assert!(is_expected_feature("25.0.1+8"));
        assert!(!is_expected_feature("28-internal-adhoc.runner.openjdk-mobile"));
        assert!(require_for_game("26.3", "28-internal-adhoc.runner.openjdk-mobile").is_ok());
        assert!(!is_expected_feature("250"));
        assert!(!is_expected_feature("unknown"));
    }
    #[test]
    fn rejects_older_and_unparseable_versions() {
        for v in ["21.0.8", "1.8.0_452", "", "unknown", "+25", "25bad"] {
            assert!(require_for_game("26.3", v).is_err(), "{v}");
        }
        assert!(require_for_game("1.21.11", "25").is_err());
    }
}
