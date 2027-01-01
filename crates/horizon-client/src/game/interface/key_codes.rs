//! Key and button codes as GLFW and vanilla's `InputConstants` number them, and the small rules
//! that decide which device or screen a key press goes to.
use super::*;

pub(super) fn follow_named_keymap(
    logical_key: &winit::keyboard::Key,
    physical_key: &mut PhysicalKey,
) {
    use winit::keyboard::{Key, NamedKey};
    if let Key::Named(named) = logical_key {
        let code = match named {
            NamedKey::Escape => KeyCode::Escape,
            NamedKey::CapsLock => KeyCode::CapsLock,
            NamedKey::F1 => KeyCode::F1,
            NamedKey::F2 => KeyCode::F2,
            NamedKey::F3 => KeyCode::F3,
            NamedKey::F4 => KeyCode::F4,
            NamedKey::F5 => KeyCode::F5,
            NamedKey::F6 => KeyCode::F6,
            NamedKey::F7 => KeyCode::F7,
            NamedKey::F8 => KeyCode::F8,
            NamedKey::F9 => KeyCode::F9,
            NamedKey::F10 => KeyCode::F10,
            NamedKey::F11 => KeyCode::F11,
            NamedKey::F12 => KeyCode::F12,
            NamedKey::F13 => KeyCode::F13,
            NamedKey::F14 => KeyCode::F14,
            NamedKey::F15 => KeyCode::F15,
            NamedKey::F16 => KeyCode::F16,
            NamedKey::F17 => KeyCode::F17,
            NamedKey::F18 => KeyCode::F18,
            NamedKey::F19 => KeyCode::F19,
            NamedKey::F20 => KeyCode::F20,
            NamedKey::F21 => KeyCode::F21,
            NamedKey::F22 => KeyCode::F22,
            NamedKey::F23 => KeyCode::F23,
            NamedKey::F24 => KeyCode::F24,
            NamedKey::F25 => KeyCode::F25,
            NamedKey::F26 => KeyCode::F26,
            NamedKey::F27 => KeyCode::F27,
            NamedKey::F28 => KeyCode::F28,
            NamedKey::F29 => KeyCode::F29,
            NamedKey::F30 => KeyCode::F30,
            NamedKey::F31 => KeyCode::F31,
            NamedKey::F32 => KeyCode::F32,
            NamedKey::F33 => KeyCode::F33,
            NamedKey::F34 => KeyCode::F34,
            NamedKey::F35 => KeyCode::F35,
            _ => return,
        };
        *physical_key = PhysicalKey::Code(code);
    }
}

/// The modifier `modifiers` stands for, as GLFW words it in the native mods'
/// input hooks: `GLFW_MOD_SHIFT` 1, `GLFW_MOD_CONTROL` 2, `GLFW_MOD_ALT` 4,
/// `GLFW_MOD_SUPER` 8 — the word a NeoForge listener reads off its event
/// (`getModifiers`). The lock keys are not modifiers there.
pub(super) fn glfw_modifiers(modifiers: winit::keyboard::ModifiersState) -> u32 {
    let mut bits = 0;
    if modifiers.shift_key() {
        bits |= 1;
    }
    if modifiers.control_key() {
        bits |= 2;
    }
    if modifiers.alt_key() {
        bits |= 4;
    }
    if modifiers.super_key() {
        bits |= 8;
    }
    bits
}

/// The GLFW mouse button index `button` is, as the native mods' mouse hooks
/// hand it over: 0 left, 1 right, 2 middle, 3 back, 4 forward. `Other(n)` is
/// winit's n, the platform's own number (X11 or evdev on Linux), so a button
/// past 4 is not GLFW's index everywhere. Buttons 0–4 are the numbering
/// `keybinds::mouse_name` names (`key.mouse.<index + 1>`) and vanilla's
/// `InputConstants` reads.
pub(super) fn glfw_button(button: MouseButton) -> i32 {
    match button {
        MouseButton::Left => 0,
        MouseButton::Right => 1,
        MouseButton::Middle => 2,
        MouseButton::Back => 3,
        MouseButton::Forward => 4,
        MouseButton::Other(n) => i32::from(n),
    }
}

/// `KeyboardHandler.keyPress` for a key bound to a mouse mapping (key.attack,
/// key.use, key.pickItem): in game, a press and every repeat of the held key
/// reach `KeyMapping.set(key, true)` and `KeyMapping.click` alike, so a held
/// key keeps attacking; a release lets go. `None` behind a screen, which takes
/// the key.
pub(super) fn keyboard_button(playing: bool, action: KeyAction) -> Option<bool> {
    playing.then_some(action != KeyAction::Release)
}

/// The pair of numbers the bridge's screen-key protocol wants for `key`:
/// `(HorizonClient's own code, the GLFW code)`. The first is the number the platform's scancoding
/// uses - 41 stands for Escape there, and that is what `HorizonClient.input` checks to close a
/// client-only screen - and the second is GLFW's, which is what a mod's own `keyPressed` reads.
/// Sending both is what lets one message serve the bridge's guard and the mod's handler.
/// `None` is a key the table does not carry: typing still reaches the screen through its
/// character, and the log says which key had no code.
pub(super) fn java_screen_key_pair(key: winit::keyboard::KeyCode) -> Option<(u16, u16)> {
    use winit::keyboard::KeyCode;
    Some(match key {
        // GLFW's named keys, and the platform scancode the bridge reads.
        KeyCode::Escape => (41, 256),
        KeyCode::Enter => (40, 257),
        KeyCode::Tab => (43, 258),
        KeyCode::Backspace => (42, 259),
        KeyCode::Insert => (73, 260),
        KeyCode::Delete => (76, 261),
        KeyCode::ArrowRight => (79, 262),
        KeyCode::ArrowLeft => (80, 263),
        KeyCode::ArrowDown => (81, 264),
        KeyCode::ArrowUp => (82, 265),
        KeyCode::PageUp => (75, 266),
        KeyCode::PageDown => (78, 267),
        KeyCode::Home => (74, 268),
        KeyCode::End => (77, 269),
        KeyCode::CapsLock => (57, 280),
        KeyCode::Space => (44, 32),
        // Letters and digits: the scancodes run in order (A is 4, 1 is 30 with 0 last), and the
        // GLFW codes are the ASCII values, lowercase.
        KeyCode::KeyA => (4, 97),
        KeyCode::KeyB => (5, 98),
        KeyCode::KeyC => (6, 99),
        KeyCode::KeyD => (7, 100),
        KeyCode::KeyE => (8, 101),
        KeyCode::KeyF => (9, 102),
        KeyCode::KeyG => (10, 103),
        KeyCode::KeyH => (11, 104),
        KeyCode::KeyI => (12, 105),
        KeyCode::KeyJ => (13, 106),
        KeyCode::KeyK => (14, 107),
        KeyCode::KeyL => (15, 108),
        KeyCode::KeyM => (16, 109),
        KeyCode::KeyN => (17, 110),
        KeyCode::KeyO => (18, 111),
        KeyCode::KeyP => (19, 112),
        KeyCode::KeyQ => (20, 113),
        KeyCode::KeyR => (21, 114),
        KeyCode::KeyS => (22, 115),
        KeyCode::KeyT => (23, 116),
        KeyCode::KeyU => (24, 117),
        KeyCode::KeyV => (25, 118),
        KeyCode::KeyW => (26, 119),
        KeyCode::KeyX => (27, 120),
        KeyCode::KeyY => (28, 121),
        KeyCode::KeyZ => (29, 122),
        KeyCode::Digit1 => (30, 49),
        KeyCode::Digit2 => (31, 50),
        KeyCode::Digit3 => (32, 51),
        KeyCode::Digit4 => (33, 52),
        KeyCode::Digit5 => (34, 53),
        KeyCode::Digit6 => (35, 54),
        KeyCode::Digit7 => (36, 55),
        KeyCode::Digit8 => (37, 56),
        KeyCode::Digit9 => (38, 57),
        KeyCode::Digit0 => (39, 48),
        KeyCode::Minus => (45, 45),
        KeyCode::Equal => (46, 61),
        KeyCode::BracketLeft => (47, 91),
        KeyCode::BracketRight => (48, 93),
        KeyCode::Backslash => (49, 92),
        KeyCode::Semicolon => (51, 59),
        KeyCode::Quote => (52, 39),
        KeyCode::Backquote => (53, 96),
        KeyCode::Comma => (54, 44),
        KeyCode::Period => (55, 46),
        KeyCode::Slash => (56, 47),
        KeyCode::F1 => (58, 290),
        KeyCode::F2 => (59, 291),
        KeyCode::F3 => (60, 292),
        KeyCode::F4 => (61, 293),
        KeyCode::F5 => (62, 294),
        KeyCode::F6 => (63, 295),
        KeyCode::F7 => (64, 296),
        KeyCode::F8 => (65, 297),
        KeyCode::F9 => (66, 298),
        KeyCode::F10 => (67, 299),
        KeyCode::F11 => (68, 300),
        KeyCode::F12 => (69, 301),
        _ => return None,
    })
}

/// Gameplay owns the keyboard: `Screen::Playing`, no title, and nothing open
/// over the world (`screen_over_playing`: a server dialog, a book or lectern,
/// a sign editor, a prompt). Each is a `Screen` in vanilla, so `Gui.setScreen`
/// runs `KeyMapping.releaseAll` and `Minecraft.tick` skips `handleKeybinds`
/// while it is up: a mouse button held into it is let go of (#9729).
pub(super) fn gameplay_has_keyboard(screen: Screen, title: bool, screen_over: bool) -> bool {
    screen == Screen::Playing && !title && !screen_over
}

/// A dialog drops held keys and mouse buttons it does not see (#4974).
pub(super) fn drop_held_behind_dialog(
    dialog: bool,
    keys: &mut horizon_client::held::HeldKeys,
    left: &mut bool,
    right: &mut bool,
) {
    if dialog {
        keys.clear();
        *left = false;
        *right = false;
    }
}

/// `AbstractContainerScreen.keyPressed` for a key bound to a mouse mapping: a press or repeat of
/// key.pickItem's key clones the hovered slot; keys bound to key.attack and key.use do nothing
/// there (#5378).
pub(super) fn container_key_clones(button: MouseButton, action: KeyAction) -> bool {
    button == MouseButton::Middle && action != KeyAction::Release
}
