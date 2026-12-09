# ReGlass 1.0.0 for Horizon PE

A Horizon port of [ReGlass](https://github.com/RedxAx/ReGlass) by RedxAx /
ReStudio (**MIT**), which brings liquid-glass styling to Minecraft's screens.
This port was written fresh in Rust for Horizon's screen render hooks
(`native_screen_render_background` / `foreground`): the glass tint, bright
edges and top gloss are drawn over every screen's panel through the HUD
batch, with a settings page for the tint strength, border, gloss and glass
colour. The original mod and its MIT licence live at the link above; this
port keeps to its spirit and credits it in the mod list.
