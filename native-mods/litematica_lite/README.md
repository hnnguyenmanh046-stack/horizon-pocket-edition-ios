# Litematica Lite 0.4.1 — Horizon iOS

Native, client-only schematic tool: preview, easy place, pick block, saving and a main menu.
Requires the accompanying WorldGeometry change. No Fabric JAR or bundled Minecraft assets.

- **Main menu:** `M` while playing (or `/schem menu`, `/schem gui`) opens it over the world; `M`, Escape or its `x` closes it. Tabs: Schematics, Area, Easy place, Layers, Materials. On iPhone add **+ Add Button → Keyboard Key → M** (and **P** for pick block) in the touch control editor. Options > Mods > Litematica Lite keeps the old settings page and rebinds the two keys.
- **Easy place:** `/schem easy on` (or the tab). Each real use action—including held repeats and drag re-entry—tries the ghost block under your aim, selects the needed hotbar block, and temporarily aims the placement so facing/half/rotation properties match the schematic; your view is restored right after the action. Reach 2–6 blocks (the tab's slider). The block must be in the hotbar; the HUD says which one is missing.
- **Pick block:** `P` (or `/schem pick`) selects the hotbar slot of the ghost block under the crosshair; in creative it gives the block when the hotbar has none.
- **Saving:** `/schem pos1` and `/schem pos2` set the two corners (the block under the crosshair, else the block at your feet) and `/schem save <name>` writes `<name>.litematic` into the game's `schematics` folder. The Area tab does the same with a name field. The box between the corners is drawn in the world. At most 4,000,000 blocks, gzipped NBT in Litematica's own layout.
- `/schem full` resets to textured, all layers, whole footprint. New loads start here. `/schem info` shows dimensions, block count and detail status. `/schem near` restores local viewing. `/schem through on` draws through terrain; `/schem through off` restores normal depth testing.
- `/schem demo` loads a 12-block example four blocks ahead, replacing the current preview. Try it on level ground.
- `/schem list` creates the game's `schematics` folder. Put `.litematic` files there; `/schem load House` reads `House.litematic`. `/schem clear` unloads.
- `/schem here` aligns the lowest corner with your feet. `/schem pos x y z` sets the origin; `/schem move x y z` offsets it. `/schem radius 16` limits distance.
- `/schem mode ghost` uses the current pack's block models, `edges` adds outlines, `boxes` skips models. `/schem opacity 45` sets opacity (10–90 percent).
- `/schem layer 64` selects absolute world Y. `layer up` or `layer down` starts at the bottom when showing all; `layer all` restores all layers.
- Red: wrong block; orange: wrong placement property, e.g. axis/facing. Correct blocks disappear. Blue: missing model or boxes mode. `/schem hud off` hides the nearest aimed-at target hint (8 blocks, player eye ray, not an occlusion test).
- `/schem materials` counts by block name, not orientation. `/schem off`, `/schem on`.

The full preview has a separate allowance of 65,536 textured faces per view. Over 65,536 blocks, or when the face budget is exceeded, it groups distant occupied cells into representative textured boxes. This is an approximate overview, not an exact block check: use local mode or a single layer for precision. Lines/boxes still share the standard line budget. The camera clipping distance still applies. Special entity-rendered blocks, fluids, unsupported states and model variants may be approximate or boxes. Default model tint and fixed model seed, not live biome lighting. Easy place goes through the game's own use action, so a server that does not allow it does not place. Saved files hold block names and properties, not block entities or entities. Not a full Java port.
