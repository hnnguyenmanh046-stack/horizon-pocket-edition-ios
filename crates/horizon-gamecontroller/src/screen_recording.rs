//! iOS ReplayKit screen recording for Studio. ReplayKit provides the app's rendered screen and
//! app audio; the preview controller offers the system's Save/Share export UI.

use std::sync::atomic::{AtomicBool, Ordering};

static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Whether Studio's screen capture is active (used to omit the virtual touch HUD from the image).
pub fn active() -> bool {
    ACTIVE.load(Ordering::SeqCst)
}

#[cfg(target_os = "ios")]
mod ios {
    #[link(name = "ReplayKit", kind = "framework")]
    unsafe extern "C" {}

    use objc2::{
        MainThreadMarker, MainThreadOnly, class, define_class, msg_send,
        rc::Retained,
        runtime::{AnyObject, NSObject},
    };
    use objc2_foundation::NSString;
    use std::{cell::RefCell, ptr::NonNull};

    thread_local! {
        static PREVIEW_DELEGATE: RefCell<Option<Retained<PreviewDelegate>>> = const { RefCell::new(None) };
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "HorizonStudioPreviewDelegate"]
        struct PreviewDelegate;

        impl PreviewDelegate {
            #[unsafe(method(previewControllerDidFinish:))]
            fn finished(&self, controller: &AnyObject) {
                // SAFETY: ReplayKit calls the delegate on UIKit's main thread; controller is the
                // live preview controller supplied for this callback.
                unsafe {
                    let _: () = msg_send![controller, dismissViewControllerAnimated: true, completion: std::ptr::null::<AnyObject>()];
                }
                PREVIEW_DELEGATE.with(|slot| { slot.borrow_mut().take(); });
            }
        }
    );

    fn error_text(error: NonNull<AnyObject>) -> String {
        // SAFETY: ReplayKit supplies a live NSError for the duration of its callback.
        let description: Option<Retained<NSString>> = unsafe { msg_send![error.as_ptr(), localizedDescription] };
        description.map_or_else(|| "ReplayKit failed".to_owned(), |s| s.to_string())
    }

    fn present_preview(preview: NonNull<AnyObject>) -> Result<(), String> {
        let Some(mtm) = MainThreadMarker::new() else {
            return Err("ReplayKit's preview was not delivered on the iOS main thread".into());
        };
        // Reuse the same key-window lookup and topmost-controller presentation pattern as the
        // Files picker. `UIApplication` owns the window and all view controllers here.
        let app: Option<Retained<AnyObject>> =
            unsafe { msg_send![class!(UIApplication), sharedApplication] };
        let Some(app) = app else {
            return Err("the iOS app window is unavailable".into());
        };
        let windows: Option<Retained<AnyObject>> = unsafe { msg_send![&*app, windows] };
        let Some(windows) = windows else { return Err("the iOS app window is unavailable".into()); };
        let count: usize = unsafe { msg_send![&*windows, count] };
        let mut key_window: Option<Retained<AnyObject>> = None;
        for index in 0..count {
            let window: Option<Retained<AnyObject>> = unsafe { msg_send![&*windows, objectAtIndex: index] };
            if let Some(window) = window {
                let is_key: bool = unsafe { msg_send![&*window, isKeyWindow] };
                if is_key { key_window = Some(window); break; }
            }
        }
        let Some(window) = key_window else { return Err("the iOS game window is unavailable".into()); };
        let root: Option<Retained<AnyObject>> = unsafe { msg_send![&*window, rootViewController] };
        let Some(mut shown) = root else { return Err("the iOS game window has no view controller".into()); };
        loop {
            let next: Option<Retained<AnyObject>> = unsafe { msg_send![&*shown, presentedViewController] };
            match next { Some(next) => shown = next, None => break }
        }
        let delegate: Retained<PreviewDelegate> = unsafe { msg_send![PreviewDelegate::alloc(mtm), init] };
        unsafe { let _: () = msg_send![preview.as_ptr(), setDelegate: &*delegate]; }
        PREVIEW_DELEGATE.with(|slot| *slot.borrow_mut() = Some(delegate));
        unsafe {
            let _: () = msg_send![&*shown, presentViewController: preview.as_ptr(), animated: true, completion: std::ptr::null::<AnyObject>()];
        }
        Ok(())
    }

    /// Start capturing the app's screen and audio. The microphone is explicitly off.
    pub fn start() -> Result<(), String> {
        let Some(_main) = MainThreadMarker::new() else {
            return Err("start screen recording from the game UI thread".into());
        };
        // ReplayKit is linked by the app; its symbols are looked up at runtime to keep this crate's
        // iOS-only dependency surface small.
        let recorder: Option<Retained<AnyObject>> = unsafe { msg_send![class!(RPScreenRecorder), sharedRecorder] };
        let Some(recorder) = recorder else { return Err("ReplayKit is unavailable on this device".into()); };
        let available: bool = unsafe { msg_send![&*recorder, isAvailable] };
        if !available { return Err("iOS screen recording is currently unavailable".into()); }
        let recording: bool = unsafe { msg_send![&*recorder, isRecording] };
        if recording { return Err("screen recording is already active".into()); }
        unsafe { let _: () = msg_send![&*recorder, setMicrophoneEnabled: false]; }
        let handler = block2::RcBlock::new(|error: Option<NonNull<AnyObject>>| {
            if let Some(error) = error {
                super::ACTIVE.store(false, std::sync::atomic::Ordering::SeqCst);
                log::warn!("Studio screen recording failed: {}", error_text(error));
            }
        });
        unsafe { let _: () = msg_send![&*recorder, startRecordingWithHandler: &*handler]; }
        super::ACTIVE.store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }

    /// Stop capture and present ReplayKit's video preview, which offers Save to Photos and sharing.
    pub fn stop() -> Result<(), String> {
        let Some(_main) = MainThreadMarker::new() else {
            return Err("stop screen recording from the game UI thread".into());
        };
        let recorder: Option<Retained<AnyObject>> = unsafe { msg_send![class!(RPScreenRecorder), sharedRecorder] };
        let Some(recorder) = recorder else { return Err("ReplayKit is unavailable".into()); };
        let recording: bool = unsafe { msg_send![&*recorder, isRecording] };
        if !recording { return Err("no active screen recording".into()); }
        let handler = block2::RcBlock::new(|preview: Option<NonNull<AnyObject>>, error: Option<NonNull<AnyObject>>| {
            super::ACTIVE.store(false, std::sync::atomic::Ordering::SeqCst);
            if let Some(error) = error {
                log::warn!("Studio screen recording could not be finalized: {}", error_text(error));
                return;
            }
            let Some(preview) = preview else {
                log::warn!("Studio screen recording returned no preview");
                return;
            };
            if let Err(error) = present_preview(preview) {
                log::warn!("Studio screen recording preview: {error}");
            }
        });
        unsafe { let _: () = msg_send![&*recorder, stopRecordingWithHandler: &*handler]; }
        Ok(())
    }
}

/// Start iOS ReplayKit capture. On other platforms the operation is unsupported.
pub fn start() -> Result<(), String> {
    #[cfg(target_os = "ios")]
    { return ios::start(); }
    #[cfg(not(target_os = "ios"))]
    { Err("Studio screen recording is only available in the iOS app".into()) }
}

/// Stop iOS ReplayKit capture and show its save/share preview.
pub fn stop() -> Result<(), String> {
    #[cfg(target_os = "ios")]
    { return ios::stop(); }
    #[cfg(not(target_os = "ios"))]
    { Err("Studio screen recording is only available in the iOS app".into()) }
}
