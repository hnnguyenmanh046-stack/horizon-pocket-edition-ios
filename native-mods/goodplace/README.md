# Good Place 0.5.0

Placed blocks pop in, in the style of A Good Place (enjarai, MIT). The animation
files are the same JSON files as that mod's resource packs.

## What you see

The block you placed pops in as the real, textured block: it slides and turns into
place for a few ticks, drawn over the block you just placed. Cubes (stone, dirt,
planks, ores, wool, concrete, terracotta, copper, metal blocks), logs and wood, and stairs
and slabs of about 50 materials (about 390 models in all) have their model baked with the
resources, so the pop shows their own texture. Logs, stairs, slabs and furnaces pop in their
unturned form for the moment they move. Any other block (plants, glass, leaves, grass...)
pops as a flat colour copy.
Options > Mods > Good Place turns it off.

The copy grows at most 15% past the block, so it can never fill the screen.
It is lit at full brightness while it moves. Directions that need the real block moved
(a restricted slide direction, sounds) are not done.

## The animation files

On first use the mod makes `goodplace/placement_animations/` next to the game's
other folders and writes the four files of A Good Place into it:

| file | from | what it is |
|---|---|---|
| `all_blocks.json` | the mod's default | slide and turn, blocks with a collision, not doors/beds/tall plants |
| `old_animation.json` | the sample pack | the same, every block |
| `pop_in.json` | the sample pack | scale 0.3 to 1, every block (priority 1) |
| `flowers.json` | the sample pack | flowers, height 0.2 and scale 0.8 (priority 2) |

A block gets the matching file of the highest priority: flowers use `flowers.json`,
everything else `pop_in.json`. Delete `pop_in.json` to get the slide-and-turn of
`all_blocks.json` for solid blocks. Edit the files, add your own, or put the
files of another pack in the folder: they are read again within a few seconds.
Delete every file to get the four back.

The fields are those of A Good Place (`predicates`, `priority`, `duration` in ticks,
`scale`, `scale_curve`, `translation`, `translation_curve`, `rotation` in degrees,
`rotation_pivot`, `rotation_curve`, `height`, `height_curve`). Predicates:
`matching_blocks` (names, or a tag), `matching_state`, `not`, `any_of`,
`has_collision`, `is_double_block`; `type` or `predicate_type` both work. The tags the mod
knows: flowers, small_flowers, tall_flowers, saplings, leaves, logs, planks, wool, beds,
doors, slabs, stairs, fences, walls, trapdoors, buttons, glass, terracotta, sand, dirt,
stone. A tag it does not know matches nothing; list block names instead.

Blocks with a collision are the full blocks and the shaped ones the mod lists
(slabs, stairs, fences, walls, panes...); doors, beds and two-block plants are the
"double" blocks.
