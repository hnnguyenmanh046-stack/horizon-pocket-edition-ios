//! iOS ReplayKit capture with a 30 FPS MP4 output. ReplayKit supplies app video/audio samples;
//! the native writer drops video samples above 30 FPS while leaving the game render loop untouched.

#[cfg(target_os = "ios")]
unsafe extern "C" {
    fn horizon_studio_capture_start() -> i32;
    fn horizon_studio_capture_stop() -> i32;
    fn horizon_studio_capture_active() -> i32;
}

/// Whether Studio's screen capture is active (used to omit the virtual touch HUD from the image).
pub fn active() -> bool {
    #[cfg(target_os = "ios")]
    {
        // SAFETY: The function reads the recorder's process-wide state and takes no pointers.
        unsafe { horizon_studio_capture_active() != 0 }
    }
    #[cfg(not(target_os = "ios"))]
    {
        false
    }
}

/// Start capturing the app screen. The game continues rendering at its normal rate; the MP4
/// encoder accepts at most 30 video frames per second. App audio is kept and microphone audio is off.
pub fn start() -> Result<(), String> {
    #[cfg(target_os = "ios")]
    {
        // SAFETY: The native implementation dispatches UIKit and ReplayKit work to the main thread.
        if unsafe { horizon_studio_capture_start() } == 1 {
            Ok(())
        } else {
            Err("ReplayKit could not start a 30 FPS screen recording".into())
        }
    }
    #[cfg(not(target_os = "ios"))]
    {
        Err("Studio screen recording is only available in the iOS app".into())
    }
}

/// Stop capture, finalize the 30 FPS MP4, and present the iOS save/share sheet.
pub fn stop() -> Result<(), String> {
    #[cfg(target_os = "ios")]
    {
        // SAFETY: The native implementation dispatches UIKit and ReplayKit work to the main thread.
        if unsafe { horizon_studio_capture_stop() } == 1 {
            Ok(())
        } else {
            Err("there is no active screen recording to stop".into())
        }
    }
    #[cfg(not(target_os = "ios"))]
    {
        Err("Studio screen recording is only available in the iOS app".into())
    }
}
