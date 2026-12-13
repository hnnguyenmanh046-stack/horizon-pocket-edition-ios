#![allow(clippy::unnecessary_cast)]
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{declare_class, msg_send, msg_send_id, mutability, sel, ClassType, DeclaredClass};
use objc2_foundation::{CGFloat, CGPoint, CGRect, MainThreadMarker, NSObject, NSSet, NSString};
use objc2_ui_kit::{
    UICoordinateSpace, UIDevice, UIEvent, UIForceTouchCapability, UIGestureRecognizer,
    UIGestureRecognizerDelegate, UIGestureRecognizerState, UIHoverGestureRecognizer, UIKeyInput,
    UIPanGestureRecognizer, UIPinchGestureRecognizer, UIPointerInteraction,
    UIPointerInteractionDelegate, UIPointerRegion, UIPointerStyle, UIPress, UIPressesEvent,
    UIResponder, UIRotationGestureRecognizer, UITapGestureRecognizer, UITextInputTraits, UITouch,
    UITouchPhase, UITouchType, UITraitEnvironment, UIUserInterfaceIdiom, UIView,
};

use super::app_state::{self, EventWrapper};
use super::window::WinitUIWindow;
use crate::dpi::PhysicalPosition;
use crate::event::{ElementState, Event, Force, KeyEvent, Touch, TouchPhase, WindowEvent};
use crate::keyboard::{
    Key, KeyCode, KeyLocation, ModifiersState, NamedKey, PhysicalKey,
};
use crate::platform_impl::platform::DEVICE_ID;
use crate::platform_impl::KeyEventExtra;
use crate::window::{WindowAttributes, WindowId as RootWindowId};

pub struct WinitViewState {
    pinch_gesture_recognizer: RefCell<Option<Retained<UIPinchGestureRecognizer>>>,
    doubletap_gesture_recognizer: RefCell<Option<Retained<UITapGestureRecognizer>>>,
    rotation_gesture_recognizer: RefCell<Option<Retained<UIRotationGestureRecognizer>>>,
    pan_gesture_recognizer: RefCell<Option<Retained<UIPanGestureRecognizer>>>,

    // for iOS delta references the start of the Gesture
    rotation_last_delta: Cell<CGFloat>,
    pinch_last_delta: Cell<CGFloat>,
    pan_last_delta: Cell<CGPoint>,
    ime_allowed: Cell<bool>,
    hidden_input: Retained<UIView>,
    held_keys: RefCell<HashMap<usize, KeyEvent>>,
    mouse: super::hardware_mouse::Mouse,
    /// The pointer interaction whose delegate styles the system's pointer. Kept so the
    /// view can rebuild it (`refresh_pointer_interaction`): UIKit re-asks the style only
    /// when its regions change, and a capture or a visibility change mid-screen can
    /// otherwise leave the last style up.
    pointer_interaction: RefCell<Option<Retained<UIPointerInteraction>>>,
}

declare_class!(
    pub(crate) struct WinitView;

    unsafe impl ClassType for WinitView {
        #[inherits(UIResponder, NSObject)]
        type Super = UIView;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "WinitUIView";
    }

    impl DeclaredClass for WinitView {
        type Ivars = WinitViewState;
    }

    unsafe impl WinitView {
        #[method(drawRect:)]
        fn draw_rect(&self, rect: CGRect) {
            let mtm = MainThreadMarker::new().unwrap();
            let window = self.window().unwrap();
            app_state::handle_nonuser_event(
                mtm,
                EventWrapper::StaticEvent(Event::WindowEvent {
                    window_id: RootWindowId(window.id()),
                    event: WindowEvent::RedrawRequested,
                }),
            );
            let _: () = unsafe { msg_send![super(self), drawRect: rect] };
        }

        #[method(layoutSubviews)]
        fn layout_subviews(&self) {
            let mtm = MainThreadMarker::new().unwrap();
            let _: () = unsafe { msg_send![super(self), layoutSubviews] };

            let window = self.window().unwrap();
            let window_bounds = window.bounds();
            // If the app is started in landscape, the view frame and window bounds can be mismatched.
            // The view frame will be in portrait and the window bounds in landscape. So apply the
            // window bounds to the view frame to make it consistent.
            let view_frame = self.frame();
            if view_frame != window_bounds {
                self.setFrame(window_bounds);
            }

            // Match Window::inner_size, the Metal layer, and view-local input.
            // Query after correcting the frame so rotation cannot report old bounds.
            let bounds = self.bounds();
            let size = crate::dpi::LogicalSize {
                width: bounds.size.width as f64,
                height: bounds.size.height as f64,
            }
            .to_physical(self.contentScaleFactor() as f64);

            app_state::handle_nonuser_event(
                mtm,
                EventWrapper::StaticEvent(Event::WindowEvent {
                    window_id: RootWindowId(window.id()),
                    event: WindowEvent::Resized(size),
                }),
            );
        }

        #[method(setContentScaleFactor:)]
        fn set_content_scale_factor(&self, untrusted_scale_factor: CGFloat) {
            let mtm = MainThreadMarker::new().unwrap();
            let _: () =
                unsafe { msg_send![super(self), setContentScaleFactor: untrusted_scale_factor] };

            // `window` is null when `setContentScaleFactor` is invoked prior to `[UIWindow
            // makeKeyAndVisible]` at window creation time (either manually or internally by
            // UIKit when the `UIView` is first created), in which case we send no events here
            let window = match self.window() {
                Some(window) => window,
                None => return,
            };
            // `setContentScaleFactor` may be called with a value of 0, which means "reset the
            // content scale factor to a device-specific default value", so we can't use the
            // parameter here. We can query the actual factor using the getter
            let scale_factor = self.contentScaleFactor();
            assert!(
                !scale_factor.is_nan()
                    && scale_factor.is_finite()
                    && scale_factor.is_sign_positive()
                    && scale_factor > 0.0,
                "invalid scale_factor set on UIView",
            );
            let scale_factor = scale_factor as f64;
            let bounds = self.bounds();
            let size = crate::dpi::LogicalSize {
                width: bounds.size.width as f64,
                height: bounds.size.height as f64,
            };
            let window_id = RootWindowId(window.id());
            app_state::handle_nonuser_events(
                mtm,
                std::iter::once(EventWrapper::ScaleFactorChanged(
                    app_state::ScaleFactorChanged {
                        window,
                        scale_factor,
                        suggested_size: size.to_physical(scale_factor),
                    },
                ))
                .chain(std::iter::once(EventWrapper::StaticEvent(
                    Event::WindowEvent {
                        window_id,
                        event: WindowEvent::Resized(size.to_physical(scale_factor)),
                    },
                ))),
            );
        }

        #[method(touchesBegan:withEvent:)]
        fn touches_began(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.handle_touches(touches)
        }

        #[method(touchesMoved:withEvent:)]
        fn touches_moved(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.handle_touches(touches)
        }

        #[method(touchesEnded:withEvent:)]
        fn touches_ended(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.handle_touches(touches)
        }

        #[method(touchesCancelled:withEvent:)]
        fn touches_cancelled(&self, touches: &NSSet<UITouch>, _event: Option<&UIEvent>) {
            self.handle_touches(touches)
        }

        #[method(pinchGesture:)]
        fn pinch_gesture(&self, recognizer: &UIPinchGestureRecognizer) {
            let window = self.window().unwrap();

            let (phase, delta) = match recognizer.state() {
                UIGestureRecognizerState::Began => {
                    self.ivars().pinch_last_delta.set(recognizer.scale());
                    (TouchPhase::Started, 0.0)
                }
                UIGestureRecognizerState::Changed => {
                    let last_scale: f64 = self.ivars().pinch_last_delta.replace(recognizer.scale());
                    (TouchPhase::Moved, recognizer.scale() - last_scale)
                }
                UIGestureRecognizerState::Ended => {
                    let last_scale: f64 = self.ivars().pinch_last_delta.replace(0.0);
                    (TouchPhase::Moved, recognizer.scale() - last_scale)
                }
                UIGestureRecognizerState::Cancelled | UIGestureRecognizerState::Failed => {
                    self.ivars().rotation_last_delta.set(0.0);
                    // Pass -delta so that action is reversed
                    (TouchPhase::Cancelled, -recognizer.scale())
                }
                state => panic!("unexpected recognizer state: {state:?}"),
            };

            let gesture_event = EventWrapper::StaticEvent(Event::WindowEvent {
                window_id: RootWindowId(window.id()),
                event: WindowEvent::PinchGesture {
                    device_id: DEVICE_ID,
                    delta: delta as f64,
                    phase,
                },
            });

            let mtm = MainThreadMarker::new().unwrap();
            app_state::handle_nonuser_event(mtm, gesture_event);
        }

        #[method(doubleTapGesture:)]
        fn double_tap_gesture(&self, recognizer: &UITapGestureRecognizer) {
            let window = self.window().unwrap();

            if recognizer.state() == UIGestureRecognizerState::Ended {
                let gesture_event = EventWrapper::StaticEvent(Event::WindowEvent {
                    window_id: RootWindowId(window.id()),
                    event: WindowEvent::DoubleTapGesture {
                        device_id: DEVICE_ID,
                    },
                });

                let mtm = MainThreadMarker::new().unwrap();
                app_state::handle_nonuser_event(mtm, gesture_event);
            }
        }

        #[method(rotationGesture:)]
        fn rotation_gesture(&self, recognizer: &UIRotationGestureRecognizer) {
            let window = self.window().unwrap();

            let (phase, delta) = match recognizer.state() {
                UIGestureRecognizerState::Began => {
                    self.ivars().rotation_last_delta.set(0.0);

                    (TouchPhase::Started, 0.0)
                }
                UIGestureRecognizerState::Changed => {
                    let last_rotation = self.ivars().rotation_last_delta.replace(recognizer.rotation());

                    (TouchPhase::Moved, recognizer.rotation() - last_rotation)
                }
                UIGestureRecognizerState::Ended => {
                    let last_rotation = self.ivars().rotation_last_delta.replace(0.0);

                    (TouchPhase::Ended, recognizer.rotation() - last_rotation)
                }
                UIGestureRecognizerState::Cancelled | UIGestureRecognizerState::Failed => {
                    self.ivars().rotation_last_delta.set(0.0);

                    // Pass -delta so that action is reversed
                    (TouchPhase::Cancelled, -recognizer.rotation())
                }
                state => panic!("unexpected recognizer state: {state:?}"),
            };

            // Make delta negative to match macos, convert to degrees
            let gesture_event = EventWrapper::StaticEvent(Event::WindowEvent {
                window_id: RootWindowId(window.id()),
                event: WindowEvent::RotationGesture {
                    device_id: DEVICE_ID,
                    delta: -delta.to_degrees() as _,
                    phase,
                },
            });

            let mtm = MainThreadMarker::new().unwrap();
            app_state::handle_nonuser_event(mtm, gesture_event);
        }

        #[method(panGesture:)]
        fn pan_gesture(&self, recognizer: &UIPanGestureRecognizer) {
            let window = self.window().unwrap();

            let translation = recognizer.translationInView(Some(self));

            let (phase, dx, dy) = match recognizer.state() {
                UIGestureRecognizerState::Began => {
                    self.ivars().pan_last_delta.set(translation);

                    (TouchPhase::Started, 0.0, 0.0)
                }
                UIGestureRecognizerState::Changed => {
                    let last_pan: CGPoint = self.ivars().pan_last_delta.replace(translation);

                    let dx = translation.x - last_pan.x;
                    let dy = translation.y - last_pan.y;

                    (TouchPhase::Moved, dx, dy)
                }
                UIGestureRecognizerState::Ended => {
                    let last_pan: CGPoint = self.ivars().pan_last_delta.replace(CGPoint{x:0.0, y:0.0});

                    let dx = translation.x - last_pan.x;
                    let dy = translation.y - last_pan.y;

                    (TouchPhase::Ended, dx, dy)
                }
                UIGestureRecognizerState::Cancelled | UIGestureRecognizerState::Failed => {
                    let last_pan: CGPoint = self.ivars().pan_last_delta.replace(CGPoint{x:0.0, y:0.0});

                    // Pass -delta so that action is reversed
                    (TouchPhase::Cancelled, -last_pan.x, -last_pan.y)
                }
                state => panic!("unexpected recognizer state: {state:?}"),
            };


            let gesture_event = EventWrapper::StaticEvent(Event::WindowEvent {
                window_id: RootWindowId(window.id()),
                event: WindowEvent::PanGesture {
                    device_id: DEVICE_ID,
                    delta: PhysicalPosition::new(dx as _, dy as _),
                    phase,
                },
            });

            let mtm = MainThreadMarker::new().unwrap();
            app_state::handle_nonuser_event(mtm, gesture_event);
        }

        // Remain a responder during gameplay while an empty input view hides the software keyboard.
        #[method(inputView)]
        fn input_view(&self) -> Option<&UIView> {
            if self.ivars().ime_allowed.get() { None } else { Some(&*self.ivars().hidden_input) }
        }

        #[method(didMoveToWindow)]
        fn did_move_to_window(&self) {
            let _: () = unsafe { msg_send![super(self), didMoveToWindow] };
            if self.window().is_some() { unsafe { self.becomeFirstResponder(); } }
        }

        #[method(resignFirstResponder)]
        fn resign_first_responder(&self) -> bool {
            self.release_hardware_keys();
            self.set_mouse_captured(false);
            unsafe { msg_send![super(self), resignFirstResponder] }
        }

        #[method(pressesBegan:withEvent:)]
        fn presses_began(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            if !self.handle_presses(presses, ElementState::Pressed) {
                let _: () = unsafe { msg_send![super(self), pressesBegan: presses withEvent: event] };
            }
        }

        #[method(pressesEnded:withEvent:)]
        fn presses_ended(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            if !self.handle_presses(presses, ElementState::Released) {
                let _: () = unsafe { msg_send![super(self), pressesEnded: presses withEvent: event] };
            }
        }

        #[method(pressesCancelled:withEvent:)]
        fn presses_cancelled(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            if !self.handle_presses(presses, ElementState::Released) {
                let _: () = unsafe { msg_send![super(self), pressesCancelled: presses withEvent: event] };
            }
        }

        #[method(hardwareHover:)]
        fn hardware_hover(&self, recognizer: &UIHoverGestureRecognizer) {
            // Horizon PE: a hover means the OS runs a pointer over this window; its events
            // are the pointer's position from here on (hardware_mouse.rs stops tracking one).
            super::hardware_mouse::note_system_pointer();
            if self.ivars().mouse.captured() { return; }
            let Some(window) = self.window() else { return };
            let at = unsafe { recognizer.locationInView(Some(self)) };
            app_state::handle_nonuser_event(MainThreadMarker::from(self),
                EventWrapper::StaticEvent(Event::WindowEvent { window_id: RootWindowId(window.id()),
                    event: WindowEvent::CursorMoved { device_id: DEVICE_ID,
                        position: PhysicalPosition::new(at.x * self.contentScaleFactor(), at.y * self.contentScaleFactor()) } }));
        }

        #[method(canBecomeFirstResponder)]
        fn can_become_first_responder(&self) -> bool {
            true
        }
    }

    unsafe impl NSObjectProtocol for WinitView {}

    unsafe impl UIGestureRecognizerDelegate for WinitView {
        #[method(gestureRecognizer:shouldRecognizeSimultaneouslyWithGestureRecognizer:)]
        fn should_recognize_simultaneously(&self, _gesture_recognizer: &UIGestureRecognizer, _other_gesture_recognizer: &UIGestureRecognizer) -> bool {
            true
        }
    }

    unsafe impl UITextInputTraits for WinitView {
    }

    unsafe impl UIPointerInteractionDelegate for WinitView {
        /// Horizon PE: while the game holds the mouse (`mouse.captured`) and asked the
        /// cursor hidden (`set_cursor_visible(false)`, which it pairs with the capture —
        /// `set_cursor_visible(!captured)`), the system's pointer hides over this view
        /// (`hiddenPointerStyle`, public since iOS 13.4, so it works on iOS 16, 18, 27 and
        /// in between); when the mouse is free, or the app asks the cursor visible (its
        /// screens do: inventory, options), the pointer comes back, for the menus.
        /// Boardwalk's launchers (Hynis) and SDL do the same on their game views. This joins
        /// `prefersPointerLocked` (view_controller.rs), which UIKit honors where it can;
        /// where it does not (a lock the OS does not give, an iOS before it exists), this is
        /// what hides the pointer.
        #[allow(non_snake_case)]
        #[method_id(pointerInteraction:styleForRegion:)]
        unsafe fn pointerInteraction_styleForRegion(
            &self,
            _interaction: &UIPointerInteraction,
            _region: &UIPointerRegion,
        ) -> Option<Retained<UIPointerStyle>> {
            if self.ivars().mouse.captured() && self.ivars().mouse.cursor_hidden() {
                Some(unsafe { UIPointerStyle::hiddenPointerStyle(MainThreadMarker::from(self)) })
            } else {
                None
            }
        }
    }

    unsafe impl UIKeyInput for WinitView {
        #[method(hasText)]
        fn has_text(&self) -> bool {
            true
        }

        #[method(insertText:)]
        fn insert_text(&self, text: &NSString) {
            self.handle_insert_text(text)
        }

        #[method(deleteBackward)]
        fn delete_backward(&self) {
            self.handle_delete_backward()
        }
    }
);

impl WinitView {
    pub(crate) fn new(
        mtm: MainThreadMarker,
        window_attributes: &WindowAttributes,
        frame: CGRect,
    ) -> Retained<Self> {
        let this = mtm.alloc().set_ivars(WinitViewState {
            pinch_gesture_recognizer: RefCell::new(None),
            doubletap_gesture_recognizer: RefCell::new(None),
            rotation_gesture_recognizer: RefCell::new(None),
            pan_gesture_recognizer: RefCell::new(None),

            rotation_last_delta: Cell::new(0.0),
            pinch_last_delta: Cell::new(0.0),
            pan_last_delta: Cell::new(CGPoint { x: 0.0, y: 0.0 }),
            ime_allowed: Cell::new(false),
            hidden_input: unsafe { UIView::new(mtm) },
            held_keys: RefCell::new(HashMap::new()),
            mouse: super::hardware_mouse::Mouse::default(),
            pointer_interaction: RefCell::new(None),
        });
        let this: Retained<Self> = unsafe { msg_send_id![super(this), initWithFrame: frame] };

        this.setMultipleTouchEnabled(true);
        let hover = unsafe {
            UIHoverGestureRecognizer::initWithTarget_action(
                mtm.alloc(),
                Some(&*this),
                Some(sel!(hardwareHover:)),
            )
        };
        this.addGestureRecognizer(&hover);

        // Horizon PE: lets the pointer interaction run on a phone below iOS 27 (pointer_hook.rs).
        super::pointer_hook::install(mtm);

        // Horizon PE: this view is the pointer interaction's delegate, so the system's
        // pointer hides here while the mouse is captured (`UIPointerStyle::hiddenPointerStyle`
        // in `pointerInteraction:styleForRegion:` above) and returns when it is not. The view
        // keeps the interaction alive; the interaction keeps the delegate weakly, so the view
        // and the interaction do not hold each other. iOS 13.4 and later.
        let pointer_interaction = unsafe {
            UIPointerInteraction::initWithDelegate(
                mtm.alloc(),
                Some(ProtocolObject::from_ref(&*this)),
            )
        };
        unsafe { this.addInteraction(ProtocolObject::from_ref(&*pointer_interaction)) };
        // The view keeps the interaction so it can rebuild it (`refresh_pointer_interaction`).
        this.ivars().pointer_interaction.replace(Some(pointer_interaction));

        if let Some(scale_factor) = window_attributes.platform_specific.scale_factor {
            this.setContentScaleFactor(scale_factor as _);
        }

        this
    }

    fn window(&self) -> Option<Retained<WinitUIWindow>> {
        // SAFETY: `WinitView`s are always installed in a `WinitUIWindow`
        (**self)
            .window()
            .map(|window| unsafe { Retained::cast(window) })
    }

    pub(crate) fn recognize_pinch_gesture(&self, should_recognize: bool) {
        let mtm = MainThreadMarker::from(self);
        if should_recognize {
            if self.ivars().pinch_gesture_recognizer.borrow().is_none() {
                let pinch = unsafe {
                    UIPinchGestureRecognizer::initWithTarget_action(
                        mtm.alloc(),
                        Some(self),
                        Some(sel!(pinchGesture:)),
                    )
                };
                pinch.setDelegate(Some(ProtocolObject::from_ref(self)));
                self.addGestureRecognizer(&pinch);
                self.ivars().pinch_gesture_recognizer.replace(Some(pinch));
            }
        } else if let Some(recognizer) = self.ivars().pinch_gesture_recognizer.take() {
            self.removeGestureRecognizer(&recognizer);
        }
    }

    pub(crate) fn recognize_pan_gesture(
        &self,
        should_recognize: bool,
        minimum_number_of_touches: u8,
        maximum_number_of_touches: u8,
    ) {
        let mtm = MainThreadMarker::from(self);
        if should_recognize {
            if self.ivars().pan_gesture_recognizer.borrow().is_none() {
                let pan = unsafe {
                    UIPanGestureRecognizer::initWithTarget_action(
                        mtm.alloc(),
                        Some(self),
                        Some(sel!(panGesture:)),
                    )
                };
                pan.setDelegate(Some(ProtocolObject::from_ref(self)));
                pan.setMinimumNumberOfTouches(minimum_number_of_touches as _);
                pan.setMaximumNumberOfTouches(maximum_number_of_touches as _);
                self.addGestureRecognizer(&pan);
                self.ivars().pan_gesture_recognizer.replace(Some(pan));
            }
        } else if let Some(recognizer) = self.ivars().pan_gesture_recognizer.take() {
            self.removeGestureRecognizer(&recognizer);
        }
    }

    pub(crate) fn recognize_doubletap_gesture(&self, should_recognize: bool) {
        let mtm = MainThreadMarker::from(self);
        if should_recognize {
            if self.ivars().doubletap_gesture_recognizer.borrow().is_none() {
                let tap = unsafe {
                    UITapGestureRecognizer::initWithTarget_action(
                        mtm.alloc(),
                        Some(self),
                        Some(sel!(doubleTapGesture:)),
                    )
                };
                tap.setDelegate(Some(ProtocolObject::from_ref(self)));
                tap.setNumberOfTapsRequired(2);
                tap.setNumberOfTouchesRequired(1);
                self.addGestureRecognizer(&tap);
                self.ivars().doubletap_gesture_recognizer.replace(Some(tap));
            }
        } else if let Some(recognizer) = self.ivars().doubletap_gesture_recognizer.take() {
            self.removeGestureRecognizer(&recognizer);
        }
    }

    pub(crate) fn recognize_rotation_gesture(&self, should_recognize: bool) {
        let mtm = MainThreadMarker::from(self);
        if should_recognize {
            if self.ivars().rotation_gesture_recognizer.borrow().is_none() {
                let rotation = unsafe {
                    UIRotationGestureRecognizer::initWithTarget_action(
                        mtm.alloc(),
                        Some(self),
                        Some(sel!(rotationGesture:)),
                    )
                };
                rotation.setDelegate(Some(ProtocolObject::from_ref(self)));
                self.addGestureRecognizer(&rotation);
                self.ivars()
                    .rotation_gesture_recognizer
                    .replace(Some(rotation));
            }
        } else if let Some(recognizer) = self.ivars().rotation_gesture_recognizer.take() {
            self.removeGestureRecognizer(&recognizer);
        }
    }

    fn handle_touches(&self, touches: &NSSet<UITouch>) {
        let window = self.window().unwrap();
        let mut touch_events = Vec::new();
        let os_supports_force = app_state::os_capabilities().force_touch;
        for touch in touches {
            // Hover, direct touches and trackpad clicks share the render-view origin.
            let logical_location = touch.locationInView(Some(self));
            let touch_type = touch.r#type();
            if touch_type == UITouchType::IndirectPointer && self.ivars().mouse.captured() {
                continue;
            }
            let force = if os_supports_force {
                let trait_collection = self.traitCollection();
                let touch_capability = trait_collection.forceTouchCapability();
                // Both the OS _and_ the device need to be checked for force touch support.
                if touch_capability == UIForceTouchCapability::Available
                    || touch_type == UITouchType::Pencil
                {
                    let force = touch.force();
                    let max_possible_force = touch.maximumPossibleForce();
                    let altitude_angle: Option<f64> = if touch_type == UITouchType::Pencil {
                        let angle = touch.altitudeAngle();
                        Some(angle as _)
                    } else {
                        None
                    };
                    Some(Force::Calibrated {
                        force: force as _,
                        max_possible_force: max_possible_force as _,
                        altitude_angle,
                    })
                } else {
                    None
                }
            } else {
                None
            };
            let touch_id = touch as *const UITouch as u64;
            let phase = touch.phase();
            let phase = match phase {
                UITouchPhase::Began => TouchPhase::Started,
                UITouchPhase::Moved => TouchPhase::Moved,
                // 2 is UITouchPhase::Stationary and is not expected here
                UITouchPhase::Ended => TouchPhase::Ended,
                UITouchPhase::Cancelled => TouchPhase::Cancelled,
                _ => panic!("unexpected touch phase: {phase:?}"),
            };

            let physical_location = {
                let scale_factor = self.contentScaleFactor();
                PhysicalPosition::from_logical::<(f64, f64), f64>(
                    (logical_location.x as _, logical_location.y as _),
                    scale_factor as f64,
                )
            };
            if touch_type == UITouchType::IndirectPointer {
                // Horizon PE: this touch is the OS's pointer over the window; its absolute
                // events are the pointer's position from here on (hardware_mouse.rs stops
                // tracking one).
                super::hardware_mouse::note_system_pointer();
                touch_events.push(EventWrapper::StaticEvent(Event::WindowEvent {
                    window_id: RootWindowId(window.id()),
                    event: WindowEvent::CursorMoved {
                        device_id: DEVICE_ID,
                        position: physical_location,
                    },
                }));
                if matches!(
                    phase,
                    TouchPhase::Started | TouchPhase::Ended | TouchPhase::Cancelled
                ) {
                    // Horizon PE: a mouse's clicks are its GCMouse buttons' (hardware_mouse.rs);
                    // where one is attached, this touch's click is that same click seen twice,
                    // so the touch stops making clicks and keeps only the pointer's position.
                    if !super::hardware_mouse::attached() {
                        touch_events.push(EventWrapper::StaticEvent(Event::WindowEvent {
                            window_id: RootWindowId(window.id()),
                            event: WindowEvent::MouseInput {
                                device_id: DEVICE_ID,
                                button: crate::event::MouseButton::Left,
                                state: if phase == TouchPhase::Started {
                                    ElementState::Pressed
                                } else {
                                    ElementState::Released
                                },
                            },
                        }));
                    }
                }
                continue;
            }
            touch_events.push(EventWrapper::StaticEvent(Event::WindowEvent {
                window_id: RootWindowId(window.id()),
                event: WindowEvent::Touch(Touch {
                    device_id: DEVICE_ID,
                    id: touch_id,
                    location: physical_location,
                    force,
                    phase,
                }),
            }));
        }
        let mtm = MainThreadMarker::new().unwrap();
        app_state::handle_nonuser_events(mtm, touch_events);
    }

    pub(crate) fn set_mouse_captured(&self, captured: bool) {
        let changed = self.ivars().mouse.captured() != captured;
        self.ivars().mouse.capture(captured);
        self.update_mice();
        if changed {
            // Horizon PE: UIKit keeps the pointer's last style until its regions change, so
            // the hidden style can outlive the capture (a screen the pointer never leaves).
            // Rebuilding the interaction makes UIKit ask for the style again at once.
            self.refresh_pointer_interaction();
        }
    }

    /// The app's `set_cursor_visible`: the pointer interaction hides the system's pointer
    /// only while the mouse is captured AND this says hidden (Horizon pairs them —
    /// `set_cursor_visible(!captured)`), so a screen that asks the cursor visible gets it
    /// whatever the capture says. A change makes UIKit ask for the style again.
    pub(crate) fn set_cursor_visible(&self, visible: bool) {
        if self.ivars().mouse.set_visible(visible) {
            self.refresh_pointer_interaction();
        }
    }

    /// Horizon PE: rebuilds the pointer interaction (public API, iOS 13+), so its regions
    /// and their styles are asked again from the delegate before the pointer next moves.
    fn refresh_pointer_interaction(&self) {
        let mtm = MainThreadMarker::from(self);
        if let Some(old) = self.ivars().pointer_interaction.borrow_mut().take() {
            let proto: Retained<ProtocolObject<dyn objc2_ui_kit::UIInteraction>> =
                ProtocolObject::from_retained(old);
            unsafe { self.removeInteraction(&proto) };
        }
        let interaction = unsafe {
            UIPointerInteraction::initWithDelegate(
                mtm.alloc(),
                Some(ProtocolObject::from_ref(self)),
            )
        };
        let proto: Retained<ProtocolObject<dyn objc2_ui_kit::UIInteraction>> =
            ProtocolObject::from_retained(interaction.clone());
        unsafe { self.addInteraction(&proto) };
        self.ivars().pointer_interaction.replace(Some(interaction));
    }

    pub(crate) fn update_mice(&self) {
        if let Some(window) = self.window() {
            // Horizon PE: a phone has no pointer and no pointer lock; the mouse keeps its own
            // pointer there (hardware_mouse.rs).
            let phone = UIDevice::currentDevice(MainThreadMarker::from(self)).userInterfaceIdiom()
                == UIUserInterfaceIdiom::Phone;
            let bounds = self.bounds();
            let scale = self.contentScaleFactor() as f64;
            self.ivars().mouse.update(
                RootWindowId(window.id()),
                phone,
                (bounds.size.width as f64 * scale, bounds.size.height as f64 * scale),
                scale,
            );
        }
    }

    pub(crate) fn set_ime_allowed(&self, allowed: bool) {
        self.ivars().ime_allowed.set(allowed);
        unsafe {
            self.reloadInputViews();
            self.becomeFirstResponder();
        }
    }

    fn emit_hardware_key(&self, event: KeyEvent) {
        let Some(window) = self.window() else { return };
        app_state::handle_nonuser_event(
            MainThreadMarker::from(self),
            EventWrapper::StaticEvent(Event::WindowEvent {
                window_id: RootWindowId(window.id()),
                event: WindowEvent::KeyboardInput {
                    device_id: DEVICE_ID,
                    event,
                    is_synthetic: false,
                },
            }),
        );
    }

    fn release_hardware_keys(&self) {
        let held = std::mem::take(&mut *self.ivars().held_keys.borrow_mut());
        for (_, mut event) in held {
            event.state = ElementState::Released;
            event.text = None;
            event.repeat = false;
            self.emit_hardware_key(event);
        }
        if let Some(window) = self.window() {
            app_state::handle_nonuser_event(
                MainThreadMarker::from(self),
                EventWrapper::StaticEvent(Event::WindowEvent {
                    window_id: RootWindowId(window.id()),
                    event: WindowEvent::ModifiersChanged(ModifiersState::empty().into()),
                }),
            );
        }
    }

    fn handle_presses(&self, presses: &NSSet<UIPress>, state: ElementState) -> bool {
        let mut handled = false;
        for press in presses {
            // UIKey is present only for keyboard presses (iOS 13.4+, app minimum is 16).
            let Some(key) = (unsafe { press.key(MainThreadMarker::from(self)) }) else {
                continue;
            };
            handled = true;
            let usage = unsafe { key.keyCode() }.0 as usize;
            let physical_key = super::hardware_keyboard::physical_key(usage);
            let flags = unsafe { key.modifierFlags() }.0;
            let mut modifiers = ModifiersState::empty();
            modifiers.set(ModifiersState::SHIFT, flags & (1 << 17) != 0);
            modifiers.set(ModifiersState::CONTROL, flags & (1 << 18) != 0);
            modifiers.set(ModifiersState::ALT, flags & (1 << 19) != 0);
            modifiers.set(ModifiersState::SUPER, flags & (1 << 20) != 0);
            // Horizon PE: the flags of a modifier's own release can still carry it (the state
            // before the release), and this ModifiersChanged leads the key's release — nothing
            // after it clears the bit, so the game holds the modifier forever (one shift press
            // made every later click a shift click). Clear the released key's own bit.
            if state == ElementState::Released {
                let own = match usage {
                    224 | 228 => ModifiersState::CONTROL,
                    225 | 229 => ModifiersState::SHIFT,
                    226 | 230 => ModifiersState::ALT,
                    227 | 231 => ModifiersState::SUPER,
                    _ => ModifiersState::empty(),
                };
                modifiers.set(own, false);
            }
            if let Some(window) = self.window() {
                app_state::handle_nonuser_event(
                    MainThreadMarker::from(self),
                    EventWrapper::StaticEvent(Event::WindowEvent {
                        window_id: RootWindowId(window.id()),
                        event: WindowEvent::ModifiersChanged(modifiers.into()),
                    }),
                );
            }
            let text = unsafe { key.characters() }.to_string();
            let logical_key = super::hardware_keyboard::logical_key(physical_key, &text);
            let event_text = if state == ElementState::Pressed {
                super::hardware_keyboard::key_text(&logical_key, &text)
            } else {
                None
            };
            let event = KeyEvent {
                physical_key,
                logical_key,
                text: event_text,
                location: super::hardware_keyboard::location(physical_key),
                state,
                repeat: state == ElementState::Pressed
                    && self.ivars().held_keys.borrow().contains_key(&usage),
                platform_specific: KeyEventExtra {},
            };
            if state == ElementState::Pressed {
                self.ivars()
                    .held_keys
                    .borrow_mut()
                    .insert(usage, event.clone());
            } else {
                self.ivars().held_keys.borrow_mut().remove(&usage);
            }
            self.emit_hardware_key(event);
        }
        handled
    }

    fn handle_insert_text(&self, text: &NSString) {
        let window = self.window().unwrap();
        let window_id = RootWindowId(window.id());
        let mtm = MainThreadMarker::new().unwrap();
        // Both software typing and hardware navigation can arrive via insertText:.
        // Decode navigation tokens before expanding genuine text into characters.
        app_state::handle_nonuser_events(
            mtm,
            super::hardware_keyboard::insert_text_keys(&text.to_string())
                .into_iter()
                .flat_map(|(physical_key, logical_key)| {
                    let text = match &logical_key {
                        Key::Character(text) => Some(text.clone()),
                        _ => None,
                    };
                    [ElementState::Pressed, ElementState::Released].map(|state| {
                        EventWrapper::StaticEvent(Event::WindowEvent {
                            window_id,
                            event: WindowEvent::KeyboardInput {
                                event: KeyEvent {
                                    text: if state == ElementState::Pressed {
                                        text.clone()
                                    } else {
                                        None
                                    },
                                    state,
                                    location: KeyLocation::Standard,
                                    repeat: false,
                                    logical_key: logical_key.clone(),
                                    physical_key,
                                    platform_specific: KeyEventExtra {},
                                },
                                is_synthetic: false,
                                device_id: DEVICE_ID,
                            },
                        })
                    })
                }),
        );
    }

    fn handle_delete_backward(&self) {
        let window = self.window().unwrap();
        let window_id = RootWindowId(window.id());
        let mtm = MainThreadMarker::new().unwrap();
        app_state::handle_nonuser_events(
            mtm,
            [ElementState::Pressed, ElementState::Released].map(|state| {
                EventWrapper::StaticEvent(Event::WindowEvent {
                    window_id,
                    event: WindowEvent::KeyboardInput {
                        device_id: DEVICE_ID,
                        event: KeyEvent {
                            state,
                            logical_key: Key::Named(NamedKey::Backspace),
                            physical_key: PhysicalKey::Code(KeyCode::Backspace),
                            platform_specific: KeyEventExtra {},
                            repeat: false,
                            location: KeyLocation::Standard,
                            text: None,
                        },
                        is_synthetic: false,
                    },
                })
            }),
        );
    }
}
