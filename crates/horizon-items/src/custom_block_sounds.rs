//! Per-block sound events of the Java mod Sounds 2.6.0 by IMB11 (All rights reserved; repacked for
//! personal use, not for redistribution). Generated: block id -> the mod's sound group. The events
//! (`sounds:block.<group>.<action>`) come from the Sounds resource pack, not from the game.

pub struct Custom {
    pub volume: Option<f32>,
    pub pitch: Option<f32>,
    pub break_sound: Option<&'static str>,
    pub step: Option<&'static str>,
    pub place: Option<&'static str>,
    pub hit: Option<&'static str>,
    pub fall: Option<&'static str>,
}

/// `custom` over `original`, as the name of a sound event (empty when neither is there).
pub fn pick<'a>(custom: Option<&'static str>, original: Option<&'a str>) -> &'a str {
    match custom {
        Some(name) => name,
        None => original.unwrap_or(""),
    }
}

static GROUPS: [Custom; 57] = [
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.acacia_leaves.break"), step: Some("sounds:block.acacia_leaves.step"), place: Some("sounds:block.acacia_leaves.place"), hit: Some("sounds:block.acacia_leaves.hit"), fall: Some("sounds:block.acacia_leaves.fall") }, // acacia_leaves
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.acacia_log.break"), step: Some("sounds:block.acacia_log.step"), place: Some("sounds:block.acacia_log.place"), hit: Some("sounds:block.acacia_log.hit"), fall: Some("sounds:block.acacia_log.fall") }, // acacia_log
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.acacia_planks.break"), step: Some("sounds:block.acacia_planks.step"), place: Some("sounds:block.acacia_planks.place"), hit: Some("sounds:block.acacia_planks.hit"), fall: Some("sounds:block.acacia_planks.fall") }, // acacia_object
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.acacia_planks.break"), step: Some("sounds:block.acacia_planks.step"), place: Some("sounds:block.acacia_planks.place"), hit: Some("sounds:block.acacia_planks.hit"), fall: Some("sounds:block.acacia_planks.fall") }, // acacia_planks
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: None, step: Some("sounds:block.barrel.step"), place: Some("sounds:block.barrel.place"), hit: Some("sounds:block.barrel.hit"), fall: None }, // barrel
    Custom { volume: Some(1.5_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.beehive.break"), step: Some("sounds:block.bookshelf.step"), place: Some("sounds:block.beehive.place"), hit: Some("sounds:block.beehive.hit"), fall: None }, // beehive
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.birch_leaves.break"), step: Some("sounds:block.birch_leaves.step"), place: Some("sounds:block.birch_leaves.place"), hit: Some("sounds:block.birch_leaves.hit"), fall: Some("sounds:block.birch_leaves.fall") }, // birch_leaves
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.birch_log.break"), step: Some("sounds:block.birch_log.step"), place: Some("sounds:block.birch_log.place"), hit: Some("sounds:block.birch_log.hit"), fall: Some("sounds:block.birch_log.fall") }, // birch_log
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.birch_object.break"), step: Some("sounds:block.birch_object.step"), place: Some("sounds:block.birch_object.place"), hit: Some("sounds:block.birch_planks.hit"), fall: Some("sounds:block.birch_object.fall") }, // birch_object
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.birch_planks.break"), step: Some("sounds:block.birch_planks.step"), place: Some("sounds:block.birch_planks.place"), hit: Some("sounds:block.birch_planks.hit"), fall: Some("sounds:block.birch_planks.fall") }, // birch_planks
    Custom { volume: Some(1.5_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.bookshelf.break"), step: Some("sounds:block.bookshelf.step"), place: Some("sounds:block.bookshelf.place"), hit: Some("sounds:block.bookshelf.hit"), fall: None }, // bookshelf
    Custom { volume: Some(1.5_f32), pitch: Some(1.0_f32), break_sound: None, step: Some("sounds:block.chest.step"), place: Some("sounds:block.barrel.place"), hit: Some("sounds:block.chest.hit"), fall: None }, // chest
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.clay.break"), step: Some("sounds:block.clay.step"), place: Some("sounds:block.clay.place"), hit: Some("sounds:block.clay.hit"), fall: None }, // clay
    Custom { volume: Some(1.0_f32), pitch: Some(1.3_f32), break_sound: None, step: None, place: None, hit: None, fall: None }, // clay_bricks
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.cobblestone.break"), step: Some("sounds:block.cobblestone.step"), place: Some("sounds:block.cobblestone.place"), hit: Some("sounds:block.cobblestone.hit"), fall: Some("sounds:block.cobblestone.fall") }, // cobblestone
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.copper_ore.break"), step: Some("sounds:block.copper_ore.step"), place: Some("sounds:block.copper_ore.place"), hit: Some("sounds:block.copper_ore.hit"), fall: Some("sounds:block.copper_ore.fall") }, // copper_ore
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: None, step: None, place: None, hit: None, fall: None }, // dark_prismarine
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.copper_ore.break"), step: Some("sounds:block.deepslate_copper_ore.step"), place: Some("sounds:block.deepslate_copper_ore.place"), hit: Some("sounds:block.deepslate_copper_ore.hit"), fall: Some("sounds:block.deepslate_copper_ore.fall") }, // deepslate_copper_ore
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.deepslate_gold_ore.break"), step: Some("sounds:block.deepslate_gold_ore.step"), place: Some("sounds:block.deepslate_gold_ore.place"), hit: Some("sounds:block.deepslate_gold_ore.hit"), fall: Some("sounds:block.deepslate_gold_ore.fall") }, // deepslate_gold_ore
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.deepslate_iron_ore.break"), step: Some("sounds:block.deepslate_iron_ore.step"), place: Some("sounds:block.deepslate_iron_ore.place"), hit: Some("sounds:block.deepslate_iron_ore.hit"), fall: Some("sounds:block.deepslate_iron_ore.fall") }, // deepslate_iron_ore
    Custom { volume: Some(1.0_f32), pitch: Some(1.2_f32), break_sound: None, step: None, place: Some("sounds:block.quartz.place"), hit: None, fall: None }, // emerald_block
    Custom { volume: Some(0.9_f32), pitch: Some(0.8_f32), break_sound: Some("sounds:block.quartz.break"), step: Some("sounds:block.quartz.step"), place: Some("sounds:block.quartz.place"), hit: None, fall: None }, // end_stone
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: None, step: Some("sounds:block.quartz.step"), place: None, hit: None, fall: None }, // end_stone_bricks
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.glass.break"), step: Some("sounds:block.glass.step"), place: Some("sounds:block.glass.place"), hit: None, fall: None }, // glass
    Custom { volume: Some(1.0_f32), pitch: Some(1.6_f32), break_sound: None, step: Some("sounds:block.gold_block.step"), place: None, hit: None, fall: None }, // gold
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.gold_ore.break"), step: Some("sounds:block.gold_ore.step"), place: Some("sounds:block.gold_ore.place"), hit: Some("sounds:block.gold_ore.hit"), fall: Some("sounds:block.gold_ore.fall") }, // gold_ore
    Custom { volume: Some(1.0_f32), pitch: Some(1.2_f32), break_sound: Some("sounds:block.gravel.break"), step: Some("sounds:block.gravel.step"), place: Some("sounds:block.gravel.place"), hit: Some("sounds:block.gravel.hit"), fall: None }, // gravel
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.hay_block.break"), step: Some("sounds:block.hay_block.step"), place: Some("sounds:block.hay_block.place"), hit: Some("sounds:block.hay_block.hit"), fall: None }, // hay_block
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.ice.break"), step: Some("sounds:block.ice.step"), place: Some("sounds:block.ice.place"), hit: Some("sounds:block.ice.hit"), fall: Some("sounds:block.ice.fall") }, // ice
    Custom { volume: Some(1.0_f32), pitch: Some(1.2_f32), break_sound: None, step: Some("sounds:block.iron_block.step"), place: None, hit: None, fall: None }, // iron
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.deepslate_iron_ore.break"), step: Some("sounds:block.iron_ore.step"), place: Some("sounds:block.iron_ore.place"), hit: Some("sounds:block.iron_ore.hit"), fall: Some("sounds:block.iron_ore.fall") }, // iron_ore
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.jungle_leaves.break"), step: Some("sounds:block.jungle_leaves.step"), place: Some("sounds:block.jungle_leaves.place"), hit: Some("sounds:block.jungle_leaves.hit"), fall: Some("sounds:block.jungle_leaves.fall") }, // jungle_leaves
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.jungle_planks.break"), step: Some("sounds:block.jungle_planks.step"), place: Some("sounds:block.jungle_planks.place"), hit: Some("sounds:block.spruce_planks.hit"), fall: Some("sounds:block.jungle_planks.fall") }, // jungle_object
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.jungle_planks.break"), step: Some("sounds:block.jungle_planks.step"), place: Some("sounds:block.jungle_planks.place"), hit: Some("sounds:block.spruce_planks.hit"), fall: Some("sounds:block.jungle_planks.fall") }, // jungle_planks
    Custom { volume: Some(1.0_f32), pitch: Some(1.2_f32), break_sound: None, step: None, place: None, hit: None, fall: None }, // lapis_block
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.loom.break"), step: Some("sounds:block.loom.step"), place: Some("sounds:block.loom.place"), hit: Some("sounds:block.loom.hit"), fall: None }, // loom
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.magma_block.break"), step: Some("sounds:block.magma_block.step"), place: Some("sounds:block.magma_block.place"), hit: Some("sounds:block.magma_block.hit"), fall: Some("sounds:block.magma_block.fall") }, // magma_block
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.mangrove_leaves.break"), step: Some("sounds:block.mangrove_leaves.step"), place: Some("sounds:block.mangrove_leaves.place"), hit: Some("sounds:block.mangrove_leaves.hit"), fall: Some("sounds:block.mangrove_leaves.fall") }, // mangrove_leaves
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.mangrove_log.break"), step: Some("sounds:block.mangrove_log.step"), place: Some("sounds:block.mangrove_log.place"), hit: Some("sounds:block.mangrove_log.hit"), fall: Some("sounds:block.mangrove_log.fall") }, // mangrove_log
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.mangrove_planks.break"), step: Some("sounds:block.mangrove_planks.step"), place: Some("sounds:block.mangrove_planks.place"), hit: Some("sounds:block.mangrove_planks.hit"), fall: Some("sounds:block.mangrove_planks.fall") }, // mangrove_object
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.mangrove_planks.break"), step: Some("sounds:block.mangrove_planks.step"), place: Some("sounds:block.mangrove_planks.place"), hit: Some("sounds:block.mangrove_planks.hit"), fall: Some("sounds:block.mangrove_planks.fall") }, // mangrove_planks
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.mossy_cobblestone.break"), step: Some("sounds:block.mossy_cobblestone.step"), place: Some("sounds:block.cobblestone.place"), hit: Some("sounds:block.mossy_cobblestone.hit"), fall: Some("sounds:block.cobblestone.fall") }, // mossy_cobblestone
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.mossy_cobblestone.break"), step: Some("sounds:block.mossy_stone_bricks.step"), place: None, hit: Some("sounds:block.mossy_stone_bricks.hit"), fall: Some("sounds:block.mossy_stone_bricks.fall") }, // mossy_stone_bricks
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.oak_log.break"), step: Some("sounds:block.oak_log.step"), place: Some("sounds:block.oak_log.place"), hit: Some("sounds:block.oak_log.hit"), fall: Some("sounds:block.oak_log.fall") }, // oak_log
    Custom { volume: Some(1.0_f32), pitch: Some(0.7_f32), break_sound: None, step: None, place: None, hit: None, fall: None }, // obsidian
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.packed_ice.break"), step: Some("sounds:block.packed_ice.step"), place: Some("sounds:block.packed_ice.place"), hit: Some("sounds:block.packed_ice.hit"), fall: Some("sounds:block.packed_ice.fall") }, // packed_ice
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: None, step: None, place: None, hit: None, fall: None }, // prismarine
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.quartz.break"), step: Some("sounds:block.quartz.step"), place: None, hit: None, fall: None }, // quartz
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.raw_gold_block.break"), step: Some("sounds:block.raw_gold_block.step"), place: Some("sounds:block.raw_gold_block.place"), hit: Some("sounds:block.raw_gold_block.hit"), fall: Some("sounds:block.raw_gold_block.fall") }, // raw_gold_block
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: None, step: Some("sounds:block.sandstone.step"), place: None, hit: None, fall: None }, // sandstone
    Custom { volume: Some(1.0_f32), pitch: Some(1.2_f32), break_sound: Some("sounds:block.sheet_metal.break"), step: Some("sounds:block.sheet_metal.step"), place: None, hit: None, fall: None }, // sheet_metal
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.spruce_leaves.break"), step: Some("sounds:block.spruce_leaves.step"), place: Some("sounds:block.spruce_leaves.place"), hit: Some("sounds:block.spruce_leaves.hit"), fall: Some("sounds:block.spruce_leaves.fall") }, // spruce_leaves
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.spruce_log.break"), step: Some("sounds:block.spruce_log.step"), place: Some("sounds:block.spruce_log.place"), hit: Some("sounds:block.spruce_log.hit"), fall: Some("sounds:block.spruce_log.fall") }, // spruce_log
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.spruce_object.break"), step: Some("sounds:block.spruce_planks.step"), place: Some("sounds:block.spruce_object.place"), hit: Some("sounds:block.spruce_planks.hit"), fall: Some("sounds:block.spruce_planks.fall") }, // spruce_object
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.spruce_planks.break"), step: Some("sounds:block.spruce_planks.step"), place: Some("sounds:block.spruce_planks.place"), hit: Some("sounds:block.spruce_planks.hit"), fall: Some("sounds:block.spruce_planks.fall") }, // spruce_planks
    Custom { volume: Some(1.0_f32), pitch: Some(1.0_f32), break_sound: Some("sounds:block.cobblestone.break"), step: Some("sounds:block.stone_bricks.step"), place: None, hit: Some("sounds:block.stone_bricks.hit"), fall: Some("sounds:block.stone_bricks.fall") }, // stone_bricks
    Custom { volume: Some(1.0_f32), pitch: Some(0.6_f32), break_sound: None, step: None, place: None, hit: None, fall: None }, // terracotta
];

/// The mod's sounds for the block `block` (`minecraft:cobblestone`), if it has any.
pub fn lookup(block: &str) -> Option<&'static Custom> {
    let group = match block {
        "minecraft:acacia_leaves" | "minecraft:acacia_sapling" => 0,
        "minecraft:acacia_log" | "minecraft:acacia_wood" => 1,
        "minecraft:acacia_button" | "minecraft:acacia_door" | "minecraft:acacia_fence" | "minecraft:acacia_fence_gate" | "minecraft:acacia_pressure_plate" | "minecraft:acacia_sign" | "minecraft:acacia_trapdoor" => 2,
        "minecraft:acacia_planks" | "minecraft:acacia_slab" | "minecraft:acacia_stairs" | "minecraft:stripped_acacia_log" | "minecraft:stripped_acacia_wood" => 3,
        "minecraft:barrel" => 4,
        "minecraft:beehive" => 5,
        "minecraft:birch_leaves" | "minecraft:birch_sapling" => 6,
        "minecraft:birch_door" | "minecraft:birch_log" | "minecraft:birch_trapdoor" | "minecraft:birch_wood" => 7,
        "minecraft:birch_button" | "minecraft:birch_fence" | "minecraft:birch_fence_gate" | "minecraft:birch_pressure_plate" | "minecraft:birch_sign" | "minecraft:birch_slab" => 8,
        "minecraft:birch_planks" | "minecraft:birch_stairs" | "minecraft:stripped_birch_log" | "minecraft:stripped_birch_wood" => 9,
        "minecraft:bookshelf" => 10,
        "minecraft:chest" => 11,
        "minecraft:clay" => 12,
        "minecraft:brick_slab" | "minecraft:brick_stairs" | "minecraft:brick_wall" | "minecraft:bricks" => 13,
        "minecraft:cobblestone" | "minecraft:cobblestone_slab" | "minecraft:cobblestone_stairs" | "minecraft:cobblestone_wall" | "minecraft:infested_cobblestone" | "minecraft:mossy_cobblestone" | "minecraft:mossy_cobblestone_slab" | "minecraft:mossy_cobblestone_stairs" | "minecraft:mossy_cobblestone_wall" => 14,
        "minecraft:copper_ore" => 15,
        "minecraft:dark_prismarine" | "minecraft:dark_prismarine_slab" | "minecraft:dark_prismarine_stairs" => 16,
        "minecraft:deepslate_copper_ore" => 17,
        "minecraft:deepslate_gold_ore" => 18,
        "minecraft:deepslate_iron_ore" => 19,
        "minecraft:emerald_block" => 20,
        "minecraft:end_stone" => 21,
        "minecraft:end_stone_brick_slab" | "minecraft:end_stone_brick_stairs" | "minecraft:end_stone_brick_wall" | "minecraft:end_stone_bricks" => 22,
        "minecraft:beacon" | "minecraft:black_stained_glass" | "minecraft:black_stained_glass_pane" | "minecraft:blue_stained_glass" | "minecraft:blue_stained_glass_pane" | "minecraft:brown_stained_glass" | "minecraft:brown_stained_glass_pane" | "minecraft:cyan_stained_glass" | "minecraft:cyan_stained_glass_pane" | "minecraft:glass" | "minecraft:glass_pane" | "minecraft:glowstone" | "minecraft:gray_stained_glass" | "minecraft:gray_stained_glass_pane" | "minecraft:green_stained_glass" | "minecraft:green_stained_glass_pane" | "minecraft:light_blue_stained_glass" | "minecraft:light_blue_stained_glass_pane" | "minecraft:light_gray_stained_glass" | "minecraft:light_gray_stained_glass_pane" | "minecraft:lime_stained_glass" | "minecraft:lime_stained_glass_pane" | "minecraft:magenta_stained_glass" | "minecraft:magenta_stained_glass_pane" | "minecraft:orange_stained_glass" | "minecraft:orange_stained_glass_pane" | "minecraft:pink_stained_glass" | "minecraft:pink_stained_glass_pane" | "minecraft:purple_stained_glass" | "minecraft:purple_stained_glass_pane" | "minecraft:red_stained_glass" | "minecraft:red_stained_glass_pane" | "minecraft:redstone_lamp" | "minecraft:sea_lantern" | "minecraft:tinted_glass" | "minecraft:white_stained_glass" | "minecraft:white_stained_glass_pane" | "minecraft:yellow_stained_glass" | "minecraft:yellow_stained_glass_pane" => 23,
        "minecraft:gold_block" | "minecraft:light_weighted_pressure_plate" => 24,
        "minecraft:gold_ore" => 25,
        "minecraft:gravel" => 26,
        "minecraft:hay_block" => 27,
        "minecraft:frosted_ice" | "minecraft:ice" => 28,
        "minecraft:heavy_weighted_pressure_plate" | "minecraft:iron_block" | "minecraft:iron_door" => 29,
        "minecraft:iron_ore" => 30,
        "minecraft:jungle_leaves" | "minecraft:jungle_sapling" => 31,
        "minecraft:jungle_button" | "minecraft:jungle_door" | "minecraft:jungle_fence" | "minecraft:jungle_fence_gate" | "minecraft:jungle_pressure_plate" | "minecraft:jungle_sign" | "minecraft:jungle_trapdoor" => 32,
        "minecraft:jungle_log" | "minecraft:jungle_planks" | "minecraft:jungle_slab" | "minecraft:jungle_stairs" | "minecraft:jungle_wood" | "minecraft:stripped_jungle_log" | "minecraft:stripped_jungle_wood" => 33,
        "minecraft:black_glazed_terracotta" | "minecraft:blue_glazed_terracotta" | "minecraft:brown_glazed_terracotta" | "minecraft:cyan_glazed_terracotta" | "minecraft:gray_glazed_terracotta" | "minecraft:green_glazed_terracotta" | "minecraft:lapis_block" | "minecraft:light_blue_glazed_terracotta" | "minecraft:light_gray_glazed_terracotta" | "minecraft:lime_glazed_terracotta" | "minecraft:magenta_glazed_terracotta" | "minecraft:orange_glazed_terracotta" | "minecraft:pink_glazed_terracotta" | "minecraft:purple_glazed_terracotta" | "minecraft:red_glazed_terracotta" | "minecraft:white_glazed_terracotta" | "minecraft:yellow_glazed_terracotta" => 34,
        "minecraft:loom" => 35,
        "minecraft:magma_block" => 36,
        "minecraft:mangrove_leaves" => 37,
        "minecraft:mangrove_log" | "minecraft:mangrove_wood" => 38,
        "minecraft:mangrove_button" | "minecraft:mangrove_door" | "minecraft:mangrove_fence" | "minecraft:mangrove_fence_gate" | "minecraft:mangrove_pressure_plate" | "minecraft:mangrove_sign" | "minecraft:mangrove_trapdoor" => 39,
        "minecraft:mangrove_planks" | "minecraft:stripped_mangrove_log" | "minecraft:stripped_mangrove_wood" => 40,
        "minecraft:infested_mossy_stone_bricks" | "minecraft:mossy_stone_brick_slab" | "minecraft:mossy_stone_brick_stairs" | "minecraft:mossy_stone_brick_wall" | "minecraft:mossy_stone_bricks" => 42,
        "minecraft:dark_oak_log" | "minecraft:dark_oak_wood" | "minecraft:oak_log" | "minecraft:oak_wood" | "minecraft:pale_oak_log" | "minecraft:pale_oak_wood" => 43,
        "minecraft:enchanting_table" | "minecraft:ender_chest" | "minecraft:respawn_anchor" => 44,
        "minecraft:blue_ice" | "minecraft:packed_ice" => 45,
        "minecraft:prismarine" | "minecraft:prismarine_slab" | "minecraft:prismarine_stairs" | "minecraft:prismarine_wall" => 46,
        "minecraft:chiseled_quartz_block" | "minecraft:crying_obsidian" | "minecraft:diamond_block" | "minecraft:obsidian" | "minecraft:quartz_block" | "minecraft:quartz_bricks" | "minecraft:quartz_pillar" | "minecraft:quartz_slab" | "minecraft:quartz_stairs" | "minecraft:redstone_block" | "minecraft:smooth_quartz" | "minecraft:smooth_quartz_slab" | "minecraft:smooth_quartz_stairs" => 47,
        "minecraft:raw_gold_block" => 48,
        "minecraft:chiseled_red_sandstone" | "minecraft:chiseled_sandstone" | "minecraft:cut_red_sandstone" | "minecraft:cut_red_sandstone_slab" | "minecraft:cut_sandstone" | "minecraft:cut_sandstone_slab" | "minecraft:red_sandstone" | "minecraft:red_sandstone_slab" | "minecraft:red_sandstone_stairs" | "minecraft:red_sandstone_wall" | "minecraft:sandstone" | "minecraft:sandstone_slab" | "minecraft:sandstone_stairs" | "minecraft:sandstone_wall" | "minecraft:smooth_red_sandstone" | "minecraft:smooth_red_sandstone_slab" | "minecraft:smooth_red_sandstone_stairs" | "minecraft:smooth_sandstone" | "minecraft:smooth_sandstone_slab" | "minecraft:smooth_sandstone_stairs" => 49,
        "minecraft:hopper" | "minecraft:iron_bars" | "minecraft:iron_trapdoor" => 50,
        "minecraft:spruce_leaves" | "minecraft:spruce_sapling" => 51,
        "minecraft:spruce_log" | "minecraft:spruce_wood" => 52,
        "minecraft:spruce_button" | "minecraft:spruce_door" | "minecraft:spruce_fence" | "minecraft:spruce_fence_gate" | "minecraft:spruce_pressure_plate" | "minecraft:spruce_sign" | "minecraft:spruce_trapdoor" => 53,
        "minecraft:spruce_planks" | "minecraft:spruce_slab" | "minecraft:spruce_stairs" | "minecraft:stripped_spruce_log" | "minecraft:stripped_spruce_wood" => 54,
        "minecraft:chiseled_stone_bricks" | "minecraft:cracked_stone_bricks" | "minecraft:infested_chiseled_stone_bricks" | "minecraft:infested_cracked_stone_bricks" | "minecraft:infested_stone_bricks" | "minecraft:stone_brick_slab" | "minecraft:stone_brick_stairs" | "minecraft:stone_brick_wall" | "minecraft:stone_bricks" => 55,
        "minecraft:bedrock" | "minecraft:black_terracotta" | "minecraft:blue_terracotta" | "minecraft:brown_terracotta" | "minecraft:cyan_terracotta" | "minecraft:gray_terracotta" | "minecraft:green_terracotta" | "minecraft:light_blue_terracotta" | "minecraft:light_gray_terracotta" | "minecraft:lime_terracotta" | "minecraft:magenta_terracotta" | "minecraft:orange_terracotta" | "minecraft:pink_terracotta" | "minecraft:purple_terracotta" | "minecraft:red_terracotta" | "minecraft:terracotta" | "minecraft:white_terracotta" | "minecraft:yellow_terracotta" => 56,
        _ => return None,
    };
    Some(&GROUPS[group])
}
