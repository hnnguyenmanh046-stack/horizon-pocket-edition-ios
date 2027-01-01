//! Small, credential-free rules shared by the native account bridge.
/// Minecraft Java offline names; avoid invalid or misleading profiles.
pub fn valid_offline_name(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
/// Bound input without changing a password; the existing Ely client handles the request.
pub fn valid_ely(username: &str, password: &str, otp: &str) -> bool {
    !username.trim().is_empty() && username.len() <= 320 && !password.is_empty()
        && password.len() <= 1024 && (otp.is_empty() || (otp.len() == 6 && otp.bytes().all(|b| b.is_ascii_digit())))
}
/// Show only known local error identifiers, never arbitrary server/error text.
pub fn safe_error(error: &str) -> &'static str {
    match error {
        "starling.account.error.ely_otp_needed" => "ely_otp_needed",
        "starling.account.error.ely_otp_invalid" => "ely_otp_invalid",
        "starling.account.error.ely_refused" => "ely_refused",
        "starling.account.error.ely_limit" => "ely_limit",
        "starling.account.error.ely_unavailable" => "ely_unavailable",
        _ => "failed",
    }
}
/// Whether starting the game now could interrupt an in-progress profile operation.
pub fn busy(status: &str) -> bool { matches!(status, "starting" | "progress" | "code" | "resuming") }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn name_rules() {
        for name in ["Steve", "A_0", "1234567890123456"] { assert!(valid_offline_name(name)); }
        for name in ["", "aa", "12345678901234567", "a b", "../root", "TênViệt"] { assert!(!valid_offline_name(name)); }
    }
    #[test] fn ely_validation() {
        assert!(valid_ely("player@example.com", " mậtkhẩu ", ""));
        assert!(valid_ely("Player", "pass", "012345"));
        for (u,p,o) in [("", "x", ""), ("  ", "x", ""), ("u", "", ""), ("u", "p", "12345"), ("u", "p", "１２３４５６")] { assert!(!valid_ely(u,p,o)); }
        assert!(!valid_ely("u", &"x".repeat(1025), ""));
    }
    #[test] fn errors_are_allowlisted() {
        assert_eq!(safe_error("starling.account.error.ely_otp_needed"), "ely_otp_needed");
        assert_eq!(safe_error("private server error"), "failed");
    }
    #[test] fn busy_states() {
        for status in ["starting", "progress", "code", "resuming"] { assert!(busy(status)); }
        for status in ["offline", "offline_profile", "signed_in", "failed"] { assert!(!busy(status)); }
    }
}
