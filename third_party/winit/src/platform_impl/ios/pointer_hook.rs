//! Horizon PE: lets UIKit's pointer interaction run on an iPhone before iOS 27.
//!
//! `UIPointerInteraction` switches itself on only for the iPad idiom until iOS 27, so on a
//! phone with iOS 16-26 the delegate in view.rs (`hiddenPointerStyle`) is never asked and
//! the system pointer stays on screen. Boardwalk's launchers (Hynis, from TrollPad) replace
//! the interaction's private `_updateInteractionIsEnabled` with one that does not look at the
//! idiom. This does the same: only on a phone, only below iOS 27, and only if the private
//! method exists. When it does not, nothing changes.

use std::ffi::{c_char, c_void};
use std::sync::Once;

use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use objc2::{msg_send, sel, ClassType};
use objc2_foundation::{MainThreadMarker, NSProcessInfo};
use objc2_ui_kit::{UIDevice, UIPointerInteraction, UIUserInterfaceIdiom};

#[allow(improper_ctypes)]
extern "C" {
    fn class_getInstanceMethod(cls: *const AnyClass, name: Sel) -> *const c_void;
    fn class_replaceMethod(
        cls: *const AnyClass,
        name: Sel,
        imp: unsafe extern "C" fn(*mut AnyObject, Sel),
        types: *const c_char,
    ) -> *const c_void;
}

/// `-[UIPointerInteraction _updateInteractionIsEnabled]`: points each driver at the view when
/// the interaction is enabled, at nothing when it is not.
unsafe extern "C" fn update_interaction_is_enabled(this: *mut AnyObject, _cmd: Sel) {
    let enabled: Bool = msg_send![this, isEnabled];
    let view: *mut AnyObject = msg_send![this, view];
    let target = if enabled.as_bool() { view } else { std::ptr::null_mut() };
    let drivers_known: Bool = msg_send![this, respondsToSelector: sel!(drivers)];
    if drivers_known.as_bool() {
        let drivers: *mut AnyObject = msg_send![this, drivers];
        if drivers.is_null() {
            return;
        }
        let each: *mut AnyObject = msg_send![drivers, objectEnumerator];
        loop {
            let driver: *mut AnyObject = msg_send![each, nextObject];
            if driver.is_null() {
                break;
            }
            let _: () = msg_send![driver, setView: target];
        }
    } else {
        let driver: *mut AnyObject = msg_send![this, driver];
        if !driver.is_null() {
            let _: () = msg_send![driver, setView: target];
        }
    }
}

/// Installs the replacement once, before the first pointer interaction is made.
pub(crate) fn install(mtm: MainThreadMarker) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let phone = UIDevice::currentDevice(mtm).userInterfaceIdiom() == UIUserInterfaceIdiom::Phone;
        let major = NSProcessInfo::processInfo().operatingSystemVersion().majorVersion;
        if !phone || major >= 27 {
            return;
        }
        let class: *const AnyClass = UIPointerInteraction::class();
        let selector = sel!(_updateInteractionIsEnabled);
        unsafe {
            if class_getInstanceMethod(class, selector).is_null() {
                return;
            }
            class_replaceMethod(
                class,
                selector,
                update_interaction_is_enabled,
                c"v@:".as_ptr(),
            );
        }
    });
}
