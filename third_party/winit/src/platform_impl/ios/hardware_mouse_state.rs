//! Platform-independent GCMouse input transitions.
//!
//! This file deliberately has no UIKit or Objective-C dependencies. The iOS backend uses these
//! transitions, and the host tests compile this file directly so the behavior is checked without
//! an iPhone or an iOS SDK.

/// Convert the two values from `GCMouseInput.scroll.valueChangedHandler` to the
/// `(horizontal, vertical)` line delta Horizon consumes.
///
/// GameController reports the vertical wheel on the first axis and the horizontal wheel on the
/// second. Its vertical value is negative when the wheel moves up, whereas Horizon's hotbar uses
/// positive for up. This is the convention documented by SDL's UIKit GCMouse backend; the
/// conversion here is original code, not a copy of SDL's implementation.
pub(crate) fn scroll_delta(first: f32, second: f32) -> (f32, f32) {
    (second, -first)
}

/// GLFW's zero-based button index for an entry in GCMouseInput.auxiliaryActions.
///
/// Auxiliary actions follow left (0), right (1), and middle (2), so array entries zero and one
/// are Back (3) and Forward (4), and the next entry is button 5—not button 0.
pub(crate) fn auxiliary_button_index(index: u32) -> u32 {
    3 + index
}

/// Preserve a pointer's relative position when the view's pixel bounds change.
///
/// The game rescales its GUI cursor on rotation; the backend's own pointer must make the same
/// transition in physical pixels, or the next relative motion starts from the old viewport.
pub(crate) fn rescale_pointer(
    at: (f64, f64),
    old_bounds: (f64, f64),
    new_bounds: (f64, f64),
) -> (f64, f64) {
    let valid = |bounds: (f64, f64)| {
        bounds.0.is_finite()
            && bounds.1.is_finite()
            && bounds.0 > 0.0
            && bounds.1 > 0.0
    };
    if !valid(old_bounds) || !valid(new_bounds) || !at.0.is_finite() || !at.1.is_finite() {
        return at;
    }
    (
        (at.0 / old_bounds.0 * new_bounds.0).clamp(0.0, (new_bounds.0 - 1.0).max(0.0)),
        (at.1 / old_bounds.1 * new_bounds.1).clamp(0.0, (new_bounds.1 - 1.0).max(0.0)),
    )
}

/// The result of observing the current GCMouse list during one backend update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PresenceUpdate {
    /// The list has been empty for two consecutive observations of a previously known mouse.
    pub disconnected: bool,
    /// Keep the previous mouse objects for the next observation. In particular, do not erase them
    /// during the one-poll Bluetooth grace period.
    pub retain_known: bool,
}

/// Tracks the short grace period before an empty GCMouse list is treated as a disconnect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MousePresence {
    empty_polls: usize,
}

impl MousePresence {
    /// Observe `current_empty` and whether the previous update had known mice.
    ///
    /// A nonempty list, or an already-empty previous list, resets the grace period. The first empty
    /// observation of a known mouse retains that mouse; the second reports one disconnect and lets
    /// the caller drop it. Thus a one-poll hiccup cannot release a held button, while a real
    /// disconnect still gets a release after the grace period.
    pub(crate) fn observe(
        &mut self,
        current_empty: bool,
        previous_empty: bool,
    ) -> PresenceUpdate {
        if !current_empty || previous_empty {
            self.empty_polls = 0;
            return PresenceUpdate {
                disconnected: false,
                retain_known: false,
            };
        }

        self.empty_polls = self.empty_polls.saturating_add(1);
        if self.empty_polls >= 2 {
            self.empty_polls = 0;
            PresenceUpdate {
                disconnected: true,
                retain_known: false,
            }
        } else {
            PresenceUpdate {
                disconnected: false,
                retain_known: true,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gcmouse_axes_have_independent_winit_directions() {
        // Independent expectations from the GCMouse convention: first=-1 is wheel up, first=1 is
        // wheel down, and second=1 is a horizontal tilt to the right.
        assert_eq!(scroll_delta(-1.0, 0.0), (0.0, 1.0));
        assert_eq!(scroll_delta(1.0, 0.0), (0.0, -1.0));
        assert_eq!(scroll_delta(0.0, 1.0), (1.0, 0.0));
        assert_eq!(scroll_delta(0.0, -1.0), (-1.0, 0.0));
        assert_eq!(scroll_delta(-0.25, 0.5), (0.5, 0.25));
        assert_eq!(scroll_delta(0.0, 0.0), (0.0, 0.0));
    }

    #[test]
    fn auxiliary_buttons_keep_their_glfw_indices() {
        assert_eq!(auxiliary_button_index(0), 3); // Back: key.mouse.4
        assert_eq!(auxiliary_button_index(1), 4); // Forward: key.mouse.5
        assert_eq!(auxiliary_button_index(2), 5); // Next physical button: key.mouse.6
        assert_eq!(auxiliary_button_index(3), 6);
    }

    #[test]
    fn pointer_rescale_preserves_relative_position_and_clamps_to_the_new_view() {
        // A quarter of the way across both axes stays a quarter of the way across after rotation.
        assert_eq!(
            rescale_pointer((100.0, 200.0), (400.0, 800.0), (800.0, 400.0)),
            (200.0, 100.0)
        );
        assert_eq!(
            rescale_pointer((200.0, 400.0), (400.0, 800.0), (800.0, 400.0)),
            (400.0, 200.0)
        );
        // A stale point beyond the new edge is clamped rather than leaving the drawable.
        assert_eq!(
            rescale_pointer((450.0, 850.0), (400.0, 800.0), (200.0, 100.0)),
            (199.0, 99.0)
        );
        // Invalid transient layout values never produce NaN or an infinite coordinate.
        assert_eq!(
            rescale_pointer((10.0, 20.0), (0.0, 800.0), (800.0, 400.0)),
            (10.0, 20.0)
        );
    }

    #[test]
    fn one_empty_poll_is_grace_and_two_are_one_disconnect() {
        let mut presence = MousePresence::default();
        let mut previous_empty = false;

        // A connected mouse establishes the previous-list state.
        assert_eq!(
            presence.observe(false, previous_empty),
            PresenceUpdate {
                disconnected: false,
                retain_known: false,
            }
        );

        // First empty poll: retain the known mouse and do not release anything.
        let first = presence.observe(true, previous_empty);
        assert_eq!(
            first,
            PresenceUpdate {
                disconnected: false,
                retain_known: true,
            }
        );
        previous_empty = !first.retain_known;

        // Second empty poll: report exactly one disconnect and drop the known mouse.
        let second = presence.observe(true, previous_empty);
        assert_eq!(
            second,
            PresenceUpdate {
                disconnected: true,
                retain_known: false,
            }
        );
        previous_empty = !second.retain_known;

        // Further empty polls are not additional disconnects.
        assert_eq!(
            presence.observe(true, previous_empty),
            PresenceUpdate {
                disconnected: false,
                retain_known: false,
            }
        );
    }

    #[test]
    fn reconnecting_during_grace_resets_the_streak() {
        let mut presence = MousePresence::default();
        presence.observe(false, false);
        assert!(presence.observe(true, false).retain_known);

        // The mouse returns before the second empty poll. The next empty poll starts at one again.
        assert_eq!(
            presence.observe(false, false),
            PresenceUpdate {
                disconnected: false,
                retain_known: false,
            }
        );
        assert_eq!(
            presence.observe(true, false),
            PresenceUpdate {
                disconnected: false,
                retain_known: true,
            }
        );
        assert!(presence.observe(true, false).disconnected);
    }

    #[test]
    fn an_already_empty_list_does_not_create_a_disconnect() {
        let mut presence = MousePresence::default();
        for _ in 0..4 {
            assert_eq!(
                presence.observe(true, true),
                PresenceUpdate {
                    disconnected: false,
                    retain_known: false,
                }
            );
        }
    }
}
