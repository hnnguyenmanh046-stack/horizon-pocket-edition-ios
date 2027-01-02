# Horizon UIKit input patch

Vendored from the existing dependency winit 0.30.13, crates.io archive:
https://static.crates.io/crates/winit/winit-0.30.13.crate

Archive SHA-256 (also the original Cargo.lock checksum):
`a6755fa58a9f8350bd1e472d4c3fcc25f824ec358933bba33306d0b63df5978d`
Upstream revision: `e9809ef54b18499bb4f2cac945719ecc2a61061b`.
The upstream Apache-2.0 license and copyright notices are retained in LICENSE.

The patch is confined to Cargo.toml (UIKit binding features), src/lib.rs (host mapping tests),
and src/platform_impl/ios/{mod,view,view_controller,window,event_loop,scene,hardware_keyboard,hardware_mouse,hardware_mouse_state}.rs.
All other files are the unmodified published crate. Root Cargo.toml patches crates.io so local
and CI builds use the same input backend; Cargo.lock removes only winit's registry source/checksum.

UIKit UIKey physical HID usages produce ordinary winit keyboard events, with layout text,
modifiers, release/cancel events, and tracked key releases on responder loss. The view remains a
first responder without showing a software keyboard during gameplay; set_ime_allowed switches
its input view. UIKit text insertion/deletion still handles the software keyboard.

UIViewController.prefersPointerLocked and setNeedsUpdateOfPrefersPointerLocked request capture;
a nil scene pointerLockState reports unsupported. GameController GCMouse handlers provide
relative movement, captured buttons, and scroll. New mice are attached during redraw requests;
a disconnection releases buttons only after two consecutive empty-list observations, and the
first empty observation retains the previous mouse objects so the grace period can actually
finish. The public `GCMouseInput.auxiliaryButtons` array (iOS 14) shares one GLFW button-index
mapping between device and window events, so buttons after Back/Forward do not alias Left/Right.
The app-drawn pointer's stored physical
position is proportionally rescaled when the view bounds change; rotation sends no synthetic
cursor event. Handler queues remain Apple's documented main-thread default. Captured indirect
pointer touches are suppressed so one click does not also hit touch controls.

The app requires iOS 16; pointer lock/GCMouse require iPadOS 14 and UIKey requires iOS 13.4.
UIKit ultimately decides whether to honor lock requests. Touch/controller input remains the
fallback when no supported mouse is present. No cursor warping or private API is used.

## Hidden system pointer

The system's pointer (the arrow a mouse or trackpad brings over the app on iPad, and any
pointer a newer iOS draws on a phone) hides over the game view while the mouse is captured,
and comes back when the app lets go, so the mouse can still reach the menus. A
`UIPointerInteraction` on the view (public since iOS 13.4, so it covers iOS 16 through 27
and beyond) answers `pointerInteraction:styleForRegion:` with
`UIPointerStyle.hiddenPointerStyle` while captured and `nil` otherwise; the view is the
delegate. This is what Boardwalk-based launchers (Hynis) and SDL do on their game views, and
it joins `prefersPointerLocked`: where UIKit grants the lock (and hides the pointer itself)
nothing changes, and where it does not (an iOS that refuses it, or one before the API) the
hidden style is what hides the pointer. Phone idiom runs no pointer machinery, and a phone
has no system pointer of its own anyway: `hardware_mouse.rs` keeps the app's own pointer
there (the app draws it, `drawn_pointer`). Boardwalk's `UIPointerInteraction
_updateInteractionIsEnabled` swizzle (from TrollPad, private API) is deliberately not
ported, so this patch still uses no private API. Fingers are unaffected: a pointer
interaction only engages indirect pointer events.

The style also follows the app's own `set_cursor_visible` (iOS had ignored it): the hidden
style is answered only while the mouse is captured AND the app asked the cursor hidden, the
pair Horizon sends (`set_cursor_visible(!captured)`), so a screen that asks the cursor
visible gets the pointer whatever the capture says. And because UIKit re-asks the style
only when the pointer's regions change — the hidden style can outlive the capture over a
screen the pointer never leaves — a change of capture or visibility rebuilds the
interaction (`removeInteraction` + `addInteraction`, public API): UIKit asks the delegate
again at once, and the pointer is back the moment a screen opens.

## One mouse, one pointer

Where the OS runs a pointer over the window (an iPad mouse, or the pointer a newer iOS
draws on a phone), the view's indirect pointer touches and hover events say where it is:
they mark `hardware_mouse::system_pointer`, and from then on the app's own pointer hides
and the mouse's relative motion (`GCMouse` deltas) stops moving it, so two cursors do not
fight over one position. The mouse's buttons are its GCMouse buttons everywhere, captured
or not (SDL's GCMouse handlers are the one click source the same way); where a mouse is
attached, the view drops the indirect pointer's own clicks — that touch is the same click
the mouse reports — so one click is one click. With no mouse attached the indirect pointer's
clicks keep working (a trackpad without a GCMouse, say). GCMouse reports vertical wheel motion
on its first scroll axis (negative up) and horizontal motion on its second; the backend converts
that pair to `(horizontal, vertical)` in Horizon's right/up-positive wheel convention, including
when both axes arrive together. The convention was checked against SDL's UIKit
`SDL_uikitevents.m` at `f9380e15de1c57295e88757af16b5f74cdb1d46b` (zlib license); no SDL source
was copied. A modifier's own release can still carry its bit in UIKit's flags,
and that `ModifiersChanged` leads the key's release, so the game held the modifier forever
(one shift press made every later click a shift click); the release now clears the released
key's own bit.

Remove this patch when the project's chosen upstream winit version implements equivalent
UIKit hardware keyboard and relative mouse/pointer-lock behavior, after physical-device tests.

## Scene lifecycle

SDK-27 apps must use UIScene.
The game plist now declares one UIWindowScene with WinitSceneDelegate; the event loop registers
that class before UIApplicationMain and defers launch completion until scene connection. Scene
activation/background callbacks drive Resumed/Suspended, focus, and occlusion. Windows are
created with initWithWindowScene. Legacy clients without a scene manifest keep their original
notification path. This is lifecycle adoption, not an SDK-version spoof or runtime-check bypass.

Apple guidance: https://developer.apple.com/documentation/uikit/transitioning-to-the-uikit-scene-based-life-cycle
and https://developer.apple.com/videos/play/wwdc2026/278/.

Named hardware navigation keys do not produce text, even when UIKit supplies symbolic
UIKeyInput names. Their physical/logical key actions are retained; printable layout text
and space continue to produce character input. Host regression tests cover this mapping.

## Render-view coordinates

`inner_size`, layout resize events and content-scale changes report the full render-view
bounds multiplied by its content scale. Safe-area insets must not shrink the Metal drawable,
which fills that view: doing so stretches the image and shifts rendered button locations away
from their input regions after renderer recreation. Touches and indirect-pointer clicks use
view-local coordinates, matching hover events, including across orientation changes.

## Files opened in the app

`WinitSceneDelegate` takes `scene:openURLContexts:` and the URL contexts a launch brings
(`scene:willConnectToSession:options:`): a file Files, Safari or another app hands over
("Open in", the share sheet). Each URL's security-scoped access starts there, and
`winit::platform::ios::take_opened_files` gives the app an `OpenedFile` per file, readable at
its path until dropped, when the access ends. Starling's port copies each into its import inbox.

## Exit requests

`ActiveEventLoop::exit` stays a no-op on iOS (an app can't end itself), and now records the
request: `winit::platform::ios::take_exit_request` tells the app that something asked, so it
can end that part (Starling's port ends the game, saving it, and shows its launcher).
