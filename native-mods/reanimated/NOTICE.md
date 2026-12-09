# ReAnimated 1.0.0 for Horizon PE

A clean-room port of [ReAnimated](https://github.com/RBXLU/ReAnimated)
(RBXLU, **MIT**) — the screen-transition mod: every screen slides, zooms or
fades in when it opens, with presets, a speed control and a settings page —
as a Horizon native mod.

Nothing was copied from the original source: the behaviour was reimplemented
from the mod's public description against Horizon's own screen hooks
(`native_screen_render_pre`/`post`, `native_screen_opening`) and its 2D batch
(`HudBatch.vertices`). The original's EaseGUI easing ideas are re-expressed as
plain curves here; the original lives at the link above under MIT, its EaseGUI
companion under LGPL-3.0.
