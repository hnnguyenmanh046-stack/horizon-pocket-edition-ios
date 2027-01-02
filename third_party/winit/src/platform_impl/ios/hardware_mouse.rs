//! Relative mouse input from Apple's public GameController API (iPadOS 14+).
//! Handlers run on GCDevice's default main queue, the same thread as UIKit/winit.
use super::{
    app_state::{self, EventWrapper},
    hardware_mouse_state::{
        auxiliary_button_index, rescale_pointer, scroll_delta, MousePresence,
    },
    DEVICE_ID,
};
use crate::{
    dpi::PhysicalPosition,
    event::{
        DeviceEvent, ElementState, Event, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent,
    },
    window::WindowId,
};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send, sel};
use objc2_foundation::{MainThreadMarker, NSArray};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
};

/// Horizon PE: a mouse is attached to a device that shows no pointer of its own (an iPhone), and
/// is not captured: the app draws the pointer where `CursorMoved` says.
static DRAWN_POINTER: AtomicBool = AtomicBool::new(false);
/// Horizon PE: the OS runs a pointer of its own over this window (an iPad's mouse or trackpad,
/// or the pointer a newer iOS draws on a phone). The view then says where the pointer is (its
/// indirect pointer touches and hover events), so the mouse's relative motion must not move the
/// app's own pointer too, or the two fight over one cursor.
static SYSTEM_POINTER: AtomicBool = AtomicBool::new(false);
/// `Mouse.own_pointer`, mirrored here so the drawn pointer can be recomputed from anywhere.
static OWN_POINTER: AtomicBool = AtomicBool::new(false);
/// `Mouse.captured`, mirrored here the same way.
static CAPTURED: AtomicBool = AtomicBool::new(false);

pub(crate) fn drawn_pointer() -> bool {
    DRAWN_POINTER.load(Ordering::Relaxed)
}

/// Horizon PE: whether a GameController mouse is attached.
pub(super) fn attached() -> bool {
    // SAFETY: a read-only GCMouse class property, on the main thread.
    let mice: Retained<NSArray<AnyObject>> = unsafe { objc2::msg_send_id![class!(GCMouse), mice] };
    mice.iter().next().is_some()
}

/// Horizon PE: whether the OS runs a pointer over this window (`note_system_pointer`).
pub(super) fn system_pointer() -> bool {
    SYSTEM_POINTER.load(Ordering::Relaxed)
}

/// The view saw an indirect pointer touch or a hover: the OS's pointer exists. From then on
/// the app's own pointer hides (the OS's takes over) and the mouse's relative motion stops
/// moving it.
pub(super) fn note_system_pointer() {
    if !SYSTEM_POINTER.swap(true, Ordering::Relaxed) {
        redraw_pointer();
    }
}

fn redraw_pointer() {
    DRAWN_POINTER.store(
        OWN_POINTER.load(Ordering::Relaxed)
            && !CAPTURED.load(Ordering::Relaxed)
            && attached()
            && !SYSTEM_POINTER.load(Ordering::Relaxed),
        Ordering::Relaxed,
    );
}

#[link(name = "GameController", kind = "framework")]
extern "C" {}

#[derive(Default)]
pub(super) struct Mouse {
    captured: Rc<Cell<bool>>,
    /// Horizon PE: the app's last `set_cursor_visible` (visible until asked otherwise).
    /// The pointer interaction hides the system's pointer only while the mouse is
    /// captured AND this says hidden — Horizon pairs them (`set_cursor_visible(!captured)`),
    /// and a screen that asks the cursor visible gets it, whatever the capture says.
    cursor_hidden: Cell<bool>,
    mice: RefCell<Vec<Retained<AnyObject>>>,
    /// Horizon PE: the device has no pointer of its own and no pointer lock (an iPhone). The
    /// mouse's motion then moves a pointer kept here, `at` in the view's pixels, and its buttons
    /// are window events whether captured or not.
    own_pointer: Rc<Cell<bool>>,
    at: Rc<Cell<(f64, f64)>>,
    /// The view's size in pixels, and pixels per point.
    bounds: Rc<Cell<(f64, f64)>>,
    scale: Rc<Cell<f64>>,
    placed: Cell<bool>,
    /// Empty-list observations for this view's mouse, including the one-poll disconnect grace.
    presence: Cell<MousePresence>,
}

fn device(event: DeviceEvent) {
    app_state::handle_nonuser_event(MainThreadMarker::new().unwrap(),
        EventWrapper::StaticEvent(Event::DeviceEvent { device_id: DEVICE_ID, event }));
}

fn send(window_id: WindowId, event: WindowEvent) {
    app_state::handle_nonuser_event(
        MainThreadMarker::new().unwrap(),
        EventWrapper::StaticEvent(Event::WindowEvent { window_id, event }),
    );
}

impl Mouse {
    pub(super) fn captured(&self) -> bool { self.captured.get() }
    /// Whether the app's last `set_cursor_visible` said hidden (`false` until asked).
    pub(super) fn cursor_hidden(&self) -> bool { self.cursor_hidden.get() }
    /// The app's cursor visibility; returns whether it changed.
    pub(super) fn set_visible(&self, visible: bool) -> bool {
        let hidden = !visible;
        self.cursor_hidden.replace(hidden) != hidden
    }
    pub(super) fn capture(&self, captured: bool) {
        // Horizon PE: the app takes its pointer to be in the middle whenever the grab changes.
        if self.captured.replace(captured) != captured {
            CAPTURED.store(captured, Ordering::Relaxed);
            redraw_pointer();
            let (w, h) = self.bounds.get();
            self.at.set((w / 2.0, h / 2.0));
        }
    }

    /// `own_pointer`: the device shows no pointer (a phone). `bounds`: the view's size in pixels.
    pub(super) fn update(
        &self,
        window: WindowId,
        own_pointer: bool,
        bounds: (f64, f64),
        scale: f64,
    ) {
        self.own_pointer.set(own_pointer);
        OWN_POINTER.store(own_pointer, Ordering::Relaxed);
        let old_bounds = self.bounds.replace(bounds);
        self.scale.set(scale);
        let was_placed = self.placed.get();
        if !was_placed && bounds.0 > 0.0 && bounds.1 > 0.0 {
            self.placed.set(true);
            self.at.set((bounds.0 / 2.0, bounds.1 / 2.0));
        } else if was_placed && old_bounds != bounds {
            // Horizon's GUI cursor is proportionally rescaled on a viewport change. Keep this
            // backend's physical-pixel position in step so the next real relative motion does not
            // jump back to the old viewport. Do not synthesize CursorMoved here: rotation is not
            // hardware input and must not change the game's selected input mode.
            self.at
                .set(rescale_pointer(self.at.get(), old_bounds, bounds));
        }
        redraw_pointer();
        // SAFETY: documented GCMouse/GCDevice/GCController element properties. The framework copies blocks.
        // This function and the default GCDevice handler queue are main-thread only; captured is Rc<Cell>.
        unsafe {
            let mice: Retained<NSArray<AnyObject>> = objc2::msg_send_id![class!(GCMouse), mice];
            let mut known = self.mice.borrow_mut();
            // A disconnected device may never deliver button-up. A mouse
            // iOS re-reports (a fresh GCMouse instance for the same device, or
            // a Bluetooth hiccup that empties the list for a moment) is not
            // one: the releases then dropped every held button mid-use (a
            // mining hold ended on its own). The list must be gone for two
            // update calls in a row before this counts as a disconnect. Keep
            // the previous objects during the first empty poll; dropping them
            // there would make the second poll look like an already-empty list.
            let mut presence = self.presence.get();
            let update = presence.observe(mice.is_empty(), known.is_empty());
            self.presence.set(presence);
            if update.disconnected {
                for button in [MouseButton::Left, MouseButton::Right, MouseButton::Middle, MouseButton::Back, MouseButton::Forward] {
                    send(
                        window,
                        WindowEvent::MouseInput {
                            device_id: DEVICE_ID,
                            state: ElementState::Released,
                            button,
                        },
                    );
                }
            }
            for mouse in mice.iter() {
                if known.iter().any(|old| std::ptr::eq(&**old, &*mouse)) {
                    continue;
                }
                let input: Retained<AnyObject> = objc2::msg_send_id![&*mouse, mouseInput];
                let (own, captured, at, bounds, scale) = (
                    self.own_pointer.clone(),
                    self.captured.clone(),
                    self.at.clone(),
                    self.bounds.clone(),
                    self.scale.clone(),
                );
                let moved = RcBlock::new(move |_: &AnyObject, dx: f32, dy: f32| {
                    device(DeviceEvent::MouseMotion { delta: (dx as f64, -dy as f64) });
                    // Horizon PE: with no pointer of the OS over the window this is the pointer;
                    // where one exists (system_pointer), the view's absolute pointer events say
                    // where it is and this relative motion must not move it too.
                    if own.get() && !captured.get() && !system_pointer() {
                        let (w, h) = bounds.get();
                        let s = scale.get().max(1.0);
                        let (x, y) = at.get();
                        let p = (
                            (x + dx as f64 * s).clamp(0.0, (w - 1.0).max(0.0)),
                            (y - dy as f64 * s).clamp(0.0, (h - 1.0).max(0.0)),
                        );
                        at.set(p);
                        send(
                            window,
                            WindowEvent::CursorMoved {
                                device_id: DEVICE_ID,
                                position: PhysicalPosition::new(p.0, p.1),
                            },
                        );
                    }
                });
                let _: () = msg_send![&*input, setMouseMovedHandler: &*moved];
                for (selector, button) in [
                    (sel!(leftButton), MouseButton::Left),
                    (sel!(rightButton), MouseButton::Right),
                    (sel!(middleButton), MouseButton::Middle),
                ] {
                    let element: Option<Retained<AnyObject>> =
                        objc2::msg_send_id![&*input, performSelector: selector];
                    if let Some(element) = element {
                        let changed = RcBlock::new(
                            move |_: &AnyObject, _: f32, down: objc2::runtime::Bool| {
                                device(DeviceEvent::Button { button: match button { MouseButton::Left => 0, MouseButton::Right => 1, _ => 2 },
                                    state: if down.as_bool() { ElementState::Pressed } else { ElementState::Released } });
                                // Horizon PE: these are the mouse's buttons everywhere, captured or
                                // not (SDL's GCMouse handlers are the one click source too). The view
                                // drops the indirect pointer's own clicks when a mouse is attached,
                                // so one click is one click.
                                send(
                                    window,
                                    WindowEvent::MouseInput {
                                        device_id: DEVICE_ID,
                                        state: if down.as_bool() {
                                            ElementState::Pressed
                                        } else {
                                            ElementState::Released
                                        },
                                        button,
                                    },
                                );
                            },
                        );
                        let _: () = msg_send![&*element, setPressedChangedHandler: &*changed];
                    }
                }
                // Horizon PE: the mouse's side buttons (auxiliaryButtons,
                // iOS 14). The first two are the browser's back and forward,
                // the rest any other button, so every extra button binds in
                // Options > Key Binds and plays (the keybind system reads Back
                // and Forward as key.mouse.4 and key.mouse.5 already).
                let responds: objc2::runtime::Bool =
                    msg_send![&*input, respondsToSelector: sel!(auxiliaryButtons)];
                if responds.as_bool() {
                    let aux: Option<Retained<NSArray<AnyObject>>> =
                        objc2::msg_send_id![&*input, auxiliaryButtons];
                    if let Some(actions) = aux {
                        for (index, element) in actions.iter().enumerate() {
                            let index = index as u32;
                            let changed = RcBlock::new(
                                move |_: &AnyObject, _: f32, down: objc2::runtime::Bool| {
                                    let index = auxiliary_button_index(index);
                                    let button = match index {
                                        3 => MouseButton::Back,
                                        4 => MouseButton::Forward,
                                        other => MouseButton::Other(other as u16),
                                    };
                                    device(DeviceEvent::Button {
                                        button: index,
                                        state: if down.as_bool() {
                                            ElementState::Pressed
                                        } else {
                                            ElementState::Released
                                        },
                                    });
                                    send(
                                        window,
                                        WindowEvent::MouseInput {
                                            device_id: DEVICE_ID,
                                            state: if down.as_bool() {
                                                ElementState::Pressed
                                            } else {
                                                ElementState::Released
                                            },
                                            button,
                                        },
                                    );
                                },
                            );
                            let _: () =
                                msg_send![&*element, setPressedChangedHandler: &*changed];
                        }
                    }
                }
                let scroll: Retained<AnyObject> = objc2::msg_send_id![&*input, scroll];
                let scrolled = RcBlock::new(move |_: &AnyObject, first: f32, second: f32| {
                    // GCMouse reports vertical on its first axis (negative up) and horizontal on
                    // its second. Horizon consumes (horizontal, vertical), with right and up
                    // positive. Do not wait for one axis to be zero: a diagonal wheel/trackpad
                    // event carries both and must keep both directions.
                    let (x, y) = scroll_delta(first, second);
                    device(DeviceEvent::MouseWheel { delta: MouseScrollDelta::LineDelta(x, y) });
                    send(window, WindowEvent::MouseWheel { device_id: DEVICE_ID,
                        delta: MouseScrollDelta::LineDelta(x, y), phase: TouchPhase::Moved });
                });
                let _: () = msg_send![&*scroll, setValueChangedHandler: &*scrolled];
            }
            if !update.retain_known {
                *known = mice
                    .iter()
                    .map(|m| Retained::retain(m as *const AnyObject as *mut AnyObject).unwrap())
                    .collect();
            }
        }
    }
}
