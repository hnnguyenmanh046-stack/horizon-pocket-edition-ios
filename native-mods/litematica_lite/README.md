# Litematica Lite 0.3.0 — Horizon iOS

Native, client-only schematic preview. Requires the accompanying WorldGeometry change.
No Fabric JAR or bundled Minecraft assets. No automatic block placement.

- `/schem full` resets to textured, all layers, whole footprint. New loads start here. `/schem info` shows dimensions, block count and detail status. `/schem near` restores local viewing. `/schem through on` draws through terrain; `/schem through off` restores normal depth testing.
- `/schem demo` loads a 12-block example four blocks ahead, replacing the current preview. Try it on level ground.
- `/schem menu` or Options > Mods > Litematica Lite. `/schem list` creates the game's `schematics/` folder. Put `.litematic` files there; `/schem load House` reads `House.litematic`.
- `/schem here` aligns the lowest corner with your feet. `/schem pos x y z` sets the origin; `/schem move x y z` offsets it. `/schem radius 16` limits distance.
- `/schem mode ghost` uses the current pack's block models, `edges` adds outlines, `boxes` skips models. `/schem opacity 45` sets opacity (10–90 percent).
- `/schem layer 64` selects absolute world Y. `layer up` or `layer down` starts at the bottom when showing all; `layer all` restores all layers.
- Red: wrong block; orange: wrong placement property, e.g. axis/facing. Correct blocks disappear. Blue: missing model or boxes mode. `/schem hud off` hides the nearest aimed-at target hint (8 blocks, player eye ray, not an occlusion test).
- `/schem materials` counts by block name, not orientation. `/schem off`, `/schem on`, `/schem clear`.

The full preview has a separate allowance of 65,536 textured faces per view. Over 65,536 blocks, or when the face budget is exceeded, it groups distant occupied cells into representative textured boxes. This is an approximate overview, not an exact block check: use local mode or a single layer for precision. Lines/boxes still share the standard line budget. The camera clipping distance still applies. Special entity-rendered blocks, fluids, unsupported states and model variants may be approximate or boxes. Default model tint and fixed model seed, not live biome lighting. Not a full Java port.
