// Good Place: a placed block pops — a ghost cube drops onto it for a few
// ticks, then the real block shows. Clean-room port of the idea of
// A Good Place (enjarai, MIT). The cube is drawn with the world's solid
// shaded quads for now; the textured copy waits on the render-pipeline API.
pub const ID: &str = "goodplace";
pub const NAME: &str = "Good Place";
pub const VERSION: &str = "0.1.1";
pub const DESCRIPTION: &str = "Placing a block makes it pop: a ghost cube drops onto it.";

/// The animation lasts this many ticks.
pub const TICKS: u64 = 7;
/// The most pops remembered at once.
pub const CAP: usize = 64;

/// One pop: where, which state, when it started (world game time).
#[derive(Clone, Copy)]
pub struct Pop {
    pub pos: [i32; 3],
    pub state: horizon_world::registry::BlockStateId,
    pub start: i64,
}

thread_local! {
    pub static POPS: std::cell::RefCell<Vec<Pop>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Blocks that never pop: air, fluids and the technical blocks.
pub fn skips(name: &str) -> bool {
    matches!(
        name,
        "minecraft:water" | "minecraft:lava" | "minecraft:barrier" | "minecraft:light"
            | "minecraft:structure_void" | "minecraft:moving_piston"
    ) || name.ends_with("air")
}

/// The scale of the ghost cube at `age` ticks: it drops from 1.35 onto the
/// block with a small wobble, always at least full size so it covers the
/// real block until the pop ends.
pub fn scale(age: u64) -> f64 {
    let t = (age as f64 / TICKS as f64).min(1.0);
    1.0 + 0.35 * (1.0 - t) + 0.02 * (1.0 - t) * (t * 6.283_185_5).sin().abs()
}

/// The pop's face colours, all grey so the format's channel order cannot
/// matter: top brightest, sides mid, bottom darkest.
pub const TOP: u32 = 0xf8_f8_f8;
pub const SIDE_A: u32 = 0xc8_c8_c8;
pub const SIDE_B: u32 = 0xd8_d8_d8;
pub const BOTTOM: u32 = 0x7a_7a_7a;

/// The mod's row in Options > Mods.
pub fn listed_mod(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    mods.push(crate::game::native_hooks::NativeMod {
        id: ID.into(),
        title: format!("{} {}", NAME, VERSION),
        description: DESCRIPTION.into(),
        keys: Vec::new(),
    });
}
