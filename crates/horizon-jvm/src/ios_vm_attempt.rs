//! Prevent retrying JNI VM creation after a possibly partial iOS startup.
//! The caller serializes bridge startup and checks for an already published bridge first.
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) struct VmAttempt(AtomicBool);

impl VmAttempt {
    pub(crate) const fn new() -> Self { Self(AtomicBool::new(false)) }

    /// Conservative: even a failed JNI attempt may have consumed process-global VM state.
    pub(crate) fn begin(&self) -> Result<(), &'static str> {
        if self.0.swap(true, Ordering::SeqCst) {
            Err("A Java VM startup was already attempted but no usable bridge was published. Restart the app before trying again.")
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn second_attempt_requires_restart() {
        let attempt = VmAttempt::new();
        assert!(attempt.begin().is_ok());
        assert!(attempt.begin().unwrap_err().contains("Restart"));
    }
    #[test]
    fn concurrent_attempts_have_exactly_one_winner() {
        use std::sync::Arc;
        let a = Arc::new(VmAttempt::new());
        let tasks: Vec<_> = (0..16).map(|_| {
            let a = Arc::clone(&a);
            std::thread::spawn(move || a.begin().is_ok())
        }).collect();
        assert_eq!(tasks.into_iter().map(|t| t.join().unwrap() as usize).sum::<usize>(), 1);
    }
}
