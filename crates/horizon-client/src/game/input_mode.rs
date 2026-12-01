//! What the player plays with (horizon_client::input_mode): the touch controls, the chat's bar and
//! the on-screen keyboard show while it is the touch screen. On Android the mouse's events come
//! here from the input hook (android.rs) and go on as the window events a computer's mouse
//! makes; a physical keyboard's keys and a controller (game/pad.rs) also count as the input used.
use super::Game;
#[cfg(target_os = "android")]
use super::{event_loop::EventLoopCtl, input_trace::InputOrigin};
use horizon_client::input_mode::InputMode;
#[cfg(target_os = "android")]
use winit::{
    dpi::PhysicalPosition,
    event::{DeviceId, ElementState, MouseScrollDelta, TouchPhase, WindowEvent},
};

impl Game<'_> {
    /// The player used `input`. Off the touch screen the fingers let go of what they held and the
    /// on-screen keyboard goes (touch_frame); any input but a controller takes the menus back
    /// from the pad's pointer.
    pub(super) fn input_used(&mut self, input: InputMode) {
        let mode = self
            .settings
            .touch
            .input_selection
            .resolve(self.input_mode.after(input, horizon_client::PHONE));
        if mode == self.input_mode {
            return;
        }
        if self.input_mode == InputMode::Touch {
            self.touch_release_all();
        }
        if mode != InputMode::Pad {
            self.pad.in_use = false;
        }
        self.input_mode = mode;
    }

    /// iOS: a hardware keyboard's keys (the on-screen keyboard not asked for) and a mouse's or a
    /// trackpad's pointer are the keyboard and mouse, as Android's input hook tells them apart.
    #[cfg(target_os = "ios")]
    pub(super) fn ios_input(&mut self, event: &winit::event::WindowEvent) {
        use winit::event::WindowEvent;
        let keyboard_mouse = match event {
            WindowEvent::KeyboardInput { .. } => {
                !self.touch_keyboard_asked() && horizon_gamecontroller::keyboard_connected()
            }
            // Only a pointer that is there: nothing else makes these on a phone.
            WindowEvent::CursorMoved { .. }
            | WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. } => horizon_gamecontroller::mouse_connected(),
            _ => false,
        };
        if keyboard_mouse {
            self.input_used(InputMode::KeyboardMouse);
        }
    }

    /// The touch controls, the chat's bar and the on-screen keyboard show.
    pub(super) fn touch_shown(&self) -> bool {
        self.input_mode == InputMode::Touch
    }

    /// Once per loop iteration, before the touch frame: the pointer capture Android took back,
    /// a physical keyboard's keys, and the mouse's events since the last iteration, as window
    /// events (its captured motion turns the view as a computer's raw motion does).
    #[cfg(target_os = "android")]
    pub(super) fn android_input_frame(&mut self, event_loop: &dyn EventLoopCtl) {
        if crate::android::pointer_capture_lost() && self.captured {
            self.capture(false);
        }
        if crate::android::keyboard_used() {
            self.input_used(InputMode::KeyboardMouse);
        }
        let events = crate::android::take_mouse_events();
        if events.is_empty() {
            return;
        }
        self.input_used(InputMode::KeyboardMouse);
        let Some(id) = self.window.as_ref().map(|w| w.id()) else {
            return;
        };
        let device_id = DeviceId::dummy();
        for event in events {
            let event = match event {
                crate::android::MouseEvent::Moved(x, y) => WindowEvent::CursorMoved {
                    device_id,
                    position: PhysicalPosition::new(x, y),
                },
                crate::android::MouseEvent::Button(button, down) => WindowEvent::MouseInput {
                    device_id,
                    state: if down {
                        ElementState::Pressed
                    } else {
                        ElementState::Released
                    },
                    button,
                },
                crate::android::MouseEvent::Wheel(x, y) => WindowEvent::MouseWheel {
                    device_id,
                    delta: MouseScrollDelta::LineDelta(x, y),
                    phase: TouchPhase::Moved,
                },
                crate::android::MouseEvent::Motion(x, y) => {
                    self.grabbed_mouse_motion(x, y);
                    continue;
                }
            };
            self.handle_window_event(event_loop, id, event, InputOrigin::User);
        }
    }
}

/// Horizon PE, iOS (from 1.1.1): an iPhone shows no pointer for a mouse, so none of iOS's is used
/// and the home bar stays away. The mouse's raw motion and buttons come as device events: the
/// mouse becomes the input, and while playing the window takes it. On screens the game draws the
/// pointer itself (winit's `drawn_pointer`) where it takes the cursor to be.
#[cfg(target_os = "ios")]
impl Game<'_> {
    pub(super) fn ios_mouse_used(&mut self, event: &winit::event::DeviceEvent) {
        use winit::event::DeviceEvent;
        let used = match event {
            DeviceEvent::MouseMotion { delta: (x, y) } => *x != 0.0 || *y != 0.0,
            DeviceEvent::Button { .. } => true,
            _ => false,
        };
        if !used || !horizon_gamecontroller::mouse_connected() {
            return;
        }
        self.input_used(InputMode::KeyboardMouse);
        if !self.captured
            && self.title.is_none()
            && self.screen == super::Screen::Playing
            && !self.screen_over_playing()
            && self.player.is_some()
        {
            self.capture(true);
        }
    }

    pub(super) fn draw_ios_pointer(&self, batch: &mut horizon_client::hud::HudBatch) {
        if !winit::platform::ios::drawn_pointer()
            || self.captured
            || self.input_mode != InputMode::KeyboardMouse
        {
            return;
        }
        horizon_client::android_control_ui::draw_pointer(
            batch,
            &self.gui.atlas,
            self.cursor,
            1.0,
        );
    }
}

/// Other platforms draw no pointer of their own here: the call in the HUD is plain.
#[cfg(not(target_os = "ios"))]
impl Game<'_> {
    pub(super) fn draw_ios_pointer(&self, _batch: &mut horizon_client::hud::HudBatch) {}
}impl Game<'_> {
    pub(super) fn draw_hardware_cursor(&self, batch: &mut horizon_client::hud::HudBatch) {
        self.draw_ios_pointer(batch);
    }
}
