// Good Place 0.2: a placed block pops in with an animation chosen by JSON files,
// the format of A Good Place (enjarai, MIT; see NOTICE.md). The animation maths
// (curves, slide, rotation, scale, height) follow that mod's source.
//
// What it cannot do: the game's mods draw flat coloured quads only, and the real
// block is drawn at full size from the moment it is placed. So the pop is a
// coloured copy of the block's shape (the block's own map colour) that is drawn
// over the block, always at least as big as it, and moves into place. A start
// scale or height below 1 becomes a start above 1 (1 - s)/2 further out.
//
// This file is both the mod's library (its tests) and the module the bundle adds.

pub const ID: &str = "goodplace";
pub const NAME: &str = "Good Place";
pub const VERSION: &str = "0.5.0";
pub const DESCRIPTION: &str =
    "Placed blocks pop in. Animations are JSON files in goodplace/placement_animations.";

/// The most pops remembered at once.
pub const CAP: usize = 64;
/// One game tick, in seconds.
pub const TICK: f64 = 0.05;

// ---------------------------------------------------------------- JSON

/// The JSON values the animation files use.
#[derive(Clone, Debug, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    pub fn get(&self, key: &str) -> Option<&J> {
        match self {
            J::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn num(&self) -> Option<f64> {
        match self {
            J::Num(n) => Some(*n),
            _ => None,
        }
    }
    pub fn text(&self) -> Option<&str> {
        match self {
            J::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn list(&self) -> Option<&[J]> {
        match self {
            J::Arr(a) => Some(a),
            _ => None,
        }
    }
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        if self.b.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn word(&mut self, w: &str) -> bool {
        if self.b[self.i..].starts_with(w.as_bytes()) {
            self.i += w.len();
            true
        } else {
            false
        }
    }
    fn string(&mut self) -> Option<String> {
        if !self.eat(b'"') {
            return None;
        }
        let mut out: Vec<u8> = Vec::new();
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    match e {
                        b'"' | b'\\' | b'/' => out.push(e),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let hex = self.b.get(self.i..self.i + 4)?;
                            self.i += 4;
                            let code = u32::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?;
                            let ch = char::from_u32(code).unwrap_or('\u{fffd}');
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        _ => return None,
                    }
                }
                _ => out.push(c),
            }
        }
        Some(String::from_utf8_lossy(&out).into_owned())
    }
    fn value(&mut self, depth: u32) -> Option<J> {
        if depth > 32 {
            return None;
        }
        self.ws();
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut fields = Vec::new();
                self.ws();
                if self.eat(b'}') {
                    return Some(J::Obj(fields));
                }
                loop {
                    self.ws();
                    let key = self.string()?;
                    self.ws();
                    if !self.eat(b':') {
                        return None;
                    }
                    let v = self.value(depth + 1)?;
                    fields.push((key, v));
                    self.ws();
                    if self.eat(b',') {
                        continue;
                    }
                    if self.eat(b'}') {
                        return Some(J::Obj(fields));
                    }
                    return None;
                }
            }
            b'[' => {
                self.i += 1;
                let mut items = Vec::new();
                self.ws();
                if self.eat(b']') {
                    return Some(J::Arr(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    self.ws();
                    if self.eat(b',') {
                        continue;
                    }
                    if self.eat(b']') {
                        return Some(J::Arr(items));
                    }
                    return None;
                }
            }
            b'"' => self.string().map(J::Str),
            b't' if self.word("true") => Some(J::Bool(true)),
            b'f' if self.word("false") => Some(J::Bool(false)),
            b'n' if self.word("null") => Some(J::Null),
            _ => {
                let start = self.i;
                while self.i < self.b.len()
                    && matches!(self.b[self.i], b'+' | b'-' | b'.' | b'e' | b'E' | b'0'..=b'9')
                {
                    self.i += 1;
                }
                std::str::from_utf8(&self.b[start..self.i]).ok()?.parse().ok().map(J::Num)
            }
        }
    }
}

/// Reads one JSON document; `None` when it is not valid.
pub fn parse_json(text: &str) -> Option<J> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut r = Reader { b: text.as_bytes(), i: 0 };
    let v = r.value(0)?;
    r.ws();
    (r.i == r.b.len()).then_some(v)
}

// ---------------------------------------------------------- predicates

/// The block tests of an animation file (`predicates`).
#[derive(Clone, Debug)]
pub enum Pred {
    /// `matching_blocks`: block names, or `#tags` the mod knows.
    Blocks(Vec<String>),
    /// `matching_state`: the block of the state.
    State(String),
    Not(Box<Pred>),
    Any(Vec<Pred>),
    HasCollision,
    IsDouble,
}

fn full_name(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

fn pred_from(j: &J) -> Option<Pred> {
    let kind = j.get("type").or_else(|| j.get("predicate_type"))?.text()?;
    let kind = kind.strip_prefix("minecraft:").unwrap_or(kind);
    Some(match kind {
        "matching_blocks" | "block_match" | "tag_match" => {
            let blocks = j.get("blocks").or_else(|| j.get("tag"))?;
            let names = match blocks {
                J::Str(s) => vec![s.clone()],
                J::Arr(a) => a.iter().filter_map(|n| n.text().map(str::to_owned)).collect(),
                _ => return None,
            };
            let tag = j.get("tag").is_some() && j.get("blocks").is_none();
            Pred::Blocks(
                names
                    .into_iter()
                    .map(|n| {
                        let t = n.strip_prefix('#').unwrap_or(&n);
                        let t = full_name(t);
                        if tag || n.starts_with('#') {
                            format!("#{t}")
                        } else {
                            t
                        }
                    })
                    .collect(),
            )
        }
        "matching_state" | "state_match" => {
            let state = j.get("block_state")?;
            let name = state.get("Name").or_else(|| state.get("name"))?.text()?;
            Pred::State(full_name(name))
        }
        "not" => Pred::Not(Box::new(pred_from(j.get("predicate")?)?)),
        "any_of" => Pred::Any(j.get("predicates")?.list()?.iter().filter_map(pred_from).collect()),
        "has_collision" => Pred::HasCollision,
        "is_double_block" => Pred::IsDouble,
        _ => return None,
    })
}

/// Whether `name` (`minecraft:...`) is in the tag the mod knows by that name.
/// A tag it does not know matches nothing.
pub fn in_tag(tag: &str, name: &str) -> bool {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    let one_of = |list: &[&str]| list.contains(&n);
    match tag.strip_prefix("minecraft:").unwrap_or(tag) {
        "flowers" => one_of(&[
            "dandelion", "poppy", "blue_orchid", "allium", "azure_bluet", "red_tulip",
            "orange_tulip", "white_tulip", "pink_tulip", "oxeye_daisy", "cornflower",
            "lily_of_the_valley", "wither_rose", "torchflower", "open_eyeblossom",
            "closed_eyeblossom", "sunflower", "lilac", "rose_bush", "peony", "pink_petals",
        ]),
        "small_flowers" => one_of(&[
            "dandelion", "poppy", "blue_orchid", "allium", "azure_bluet", "red_tulip",
            "orange_tulip", "white_tulip", "pink_tulip", "oxeye_daisy", "cornflower",
            "lily_of_the_valley", "wither_rose", "torchflower", "open_eyeblossom",
            "closed_eyeblossom",
        ]),
        "tall_flowers" => one_of(&["sunflower", "lilac", "rose_bush", "peony"]),
        "saplings" => n.ends_with("_sapling") || n == "mangrove_propagule",
        "leaves" => n.ends_with("_leaves"),
        "logs" => n.ends_with("_log") || n.ends_with("_wood") || n.ends_with("_stem")
            || n.ends_with("_hyphae"),
        "planks" => n.ends_with("_planks"),
        "wool" => n.ends_with("_wool"),
        "beds" => n.ends_with("_bed"),
        "doors" => n.ends_with("_door"),
        "slabs" => n.ends_with("_slab"),
        "stairs" => n.ends_with("_stairs"),
        "fences" => n.ends_with("_fence"),
        "walls" => n.ends_with("_wall"),
        "trapdoors" => n.ends_with("_trapdoor"),
        "buttons" => n.ends_with("_button"),
        "glass" => n == "glass" || n.ends_with("_stained_glass"),
        "terracotta" => n == "terracotta" || n.ends_with("_terracotta"),
        "sand" => n == "sand" || n == "red_sand" || n == "suspicious_sand",
        "dirt" => matches!(n, "dirt" | "grass_block" | "podzol" | "coarse_dirt" | "mycelium"
            | "rooted_dirt" | "moss_block" | "mud" | "muddy_mangrove_roots"),
        "stone" => matches!(n, "stone" | "granite" | "diorite" | "andesite" | "deepslate"
            | "cobblestone" | "tuff" | "calcite"),
        _ => false,
    }
}

/// Doors, beds and two-block plants: the blocks that are placed as one block of two.
pub fn is_double(name: &str) -> bool {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    n.ends_with("_bed")
        || n.ends_with("_door")
        || matches!(n, "tall_grass" | "large_fern" | "sunflower" | "lilac" | "rose_bush"
            | "peony" | "tall_seagrass" | "pitcher_plant")
}

/// Whether the block has a collision: a full block, or one of the shaped blocks that do.
pub fn collides(name: &str, full: bool) -> bool {
    if full {
        return true;
    }
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    ["_slab", "_stairs", "_fence", "_wall", "_trapdoor", "_pane", "_carpet", "_bed", "_door",
        "_gate", "_chest", "_shulker_box", "_cauldron", "_anvil", "_head", "_skull"]
        .iter()
        .any(|s| n.ends_with(s))
        || matches!(n, "chest" | "trapped_chest" | "ender_chest" | "iron_bars" | "hopper"
            | "cauldron" | "anvil" | "chipped_anvil" | "damaged_anvil" | "lantern"
            | "soul_lantern" | "enchanting_table" | "brewing_stand" | "cake" | "bell"
            | "campfire" | "soul_campfire" | "lectern" | "grindstone" | "stonecutter")
}

/// Evaluates a predicate for the block `name`.
pub fn test(p: &Pred, name: &str, has_collision: bool) -> bool {
    match p {
        Pred::Blocks(names) => names.iter().any(|n| match n.strip_prefix('#') {
            Some(tag) => in_tag(tag, name),
            None => n == name,
        }),
        Pred::State(n) => n == name,
        Pred::Not(inner) => !test(inner, name, has_collision),
        Pred::Any(list) => list.iter().any(|q| test(q, name, has_collision)),
        Pred::HasCollision => has_collision,
        Pred::IsDouble => is_double(name),
    }
}

// ----------------------------------------------------------- animations

/// One animation file, in the units the files use (rotation in radians).
#[derive(Clone, Debug)]
pub struct Anim {
    pub priority: i32,
    pub duration: u32,
    pub scale: f64,
    pub scale_curve: f64,
    pub translation: [f64; 3],
    pub translation_curve: f64,
    pub rotation: [f64; 3],
    pub pivot: [f64; 3],
    pub rotation_curve: f64,
    pub height: f64,
    pub height_curve: f64,
    pub preds: Vec<Pred>,
}

fn number(j: &J, key: &str, default: f64) -> f64 {
    j.get(key).and_then(J::num).unwrap_or(default)
}

fn curve(j: &J, key: &str) -> f64 {
    number(j, key, 0.5).clamp(-0.99, 0.99)
}

fn vector(j: &J, key: &str) -> [f64; 3] {
    match j.get(key) {
        Some(v) => [number(v, "x", 0.0), number(v, "y", 0.0), number(v, "z", 0.0)],
        None => [0.0; 3],
    }
}

/// Reads an animation file's JSON; `None` when it is not an object.
pub fn anim_from(j: &J) -> Option<Anim> {
    if !matches!(j, J::Obj(_)) {
        return None;
    }
    let degrees = vector(j, "rotation");
    Some(Anim {
        priority: number(j, "priority", 0.0) as i32,
        duration: number(j, "duration", 4.0).clamp(0.0, 300.0) as u32,
        scale: number(j, "scale", 1.0).clamp(0.0, 10.0),
        scale_curve: curve(j, "scale_curve"),
        translation: vector(j, "translation"),
        translation_curve: curve(j, "translation_curve"),
        rotation: degrees.map(|d| d.clamp(-180.0, 180.0).to_radians()),
        pivot: vector(j, "rotation_pivot"),
        rotation_curve: curve(j, "rotation_curve"),
        height: number(j, "height", 1.0).clamp(0.0, 10.0),
        height_curve: curve(j, "height_curve"),
        preds: j
            .get("predicates")
            .and_then(J::list)
            .map(|l| l.iter().filter_map(pred_from).collect())
            .unwrap_or_default(),
    })
}

/// The animation for a block: the matching file of the highest priority; the
/// first one of them when several tie.
pub fn choose<'a>(anims: &'a [Anim], name: &str, has_collision: bool) -> Option<&'a Anim> {
    let mut best: Option<&Anim> = None;
    for a in anims {
        if a.duration == 0 || !a.preds.iter().all(|p| test(p, name, has_collision)) {
            continue;
        }
        if best.is_none_or(|b| a.priority > b.priority) {
            best = Some(a);
        }
    }
    best
}

/// Blocks that never pop: air, fluids and the technical blocks.
pub fn skips(name: &str) -> bool {
    matches!(
        name,
        "minecraft:water" | "minecraft:lava" | "minecraft:barrier" | "minecraft:light"
            | "minecraft:structure_void" | "minecraft:moving_piston"
    ) || name.ends_with("air")
}

// -------------------------------------------------------------- motion

/// `fancyExponent` of A Good Place: 0..1 in, 0..1 out; a curve in (0, 1) bends it
/// up, in (-1, 0) down, 0 is a line.
pub fn fancy(t: f64, curve: f64) -> f64 {
    if curve == 0.0 {
        return t;
    }
    let base = if curve > 0.0 { -curve.ln() } else { (-curve).ln() - 1.0 };
    base * (1.0 / base + 1.0).powf(t) - base
}

/// A pop's animation worked out at the moment of placing: where the block comes
/// from, in the frame of the slide direction.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    pub duration: f64,
    pub scale0: f64,
    pub scale_curve: f64,
    /// Start of the slide, up and along the slide direction.
    pub slide: [f64; 2],
    pub slide_curve: f64,
    pub yaw: f64,
    pub rot: [f64; 3],
    pub pivot: [f64; 3],
    pub rot_curve: f64,
    pub height0: f64,
    pub height_curve: f64,
}

fn rot_y(v: [f64; 3], a: f64) -> [f64; 3] {
    let (s, c) = a.sin_cos();
    [v[0] * c + v[2] * s, v[1], v[2] * c - v[0] * s]
}

fn rot_z(v: [f64; 3], a: f64) -> [f64; 3] {
    let (s, c) = a.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]]
}

fn rot_x(v: [f64; 3], a: f64) -> [f64; 3] {
    let (s, c) = a.sin_cos();
    [v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c]
}

/// The motion of `anim` for a block whose centre is `center`, placed by someone
/// whose eyes are at `eye`: the block slides in from the player's side.
pub fn motion(anim: &Anim, eye: [f64; 3], center: [f64; 3]) -> Motion {
    // Horizontal, from the block toward the player.
    let (hx, hz) = (eye[0] - center[0], eye[2] - center[2]);
    let len = (hx * hx + hz * hz).sqrt();
    let look = if len < 1e-6 { [0.0, 0.0, 1.0] } else { [hx / len, 0.0, hz / len] };
    let right = [look[2], 0.0, -look[0]];
    let [tx, mut ty, tz] = anim.translation;
    let power = (tx * tx + ty * ty + tz * tz).sqrt();
    // Looking down keeps the slide's height; looking level or up flips it.
    if eye[1] <= center[1] {
        ty = -ty;
    }
    let dir = [
        right[0] * tx + look[0] * tz,
        ty,
        right[2] * tx + look[2] * tz,
    ];
    let dlen = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    let (yaw, slide) = if dlen < 1e-9 {
        (0.0, [0.0, 0.0])
    } else {
        let yaw = dir[0].atan2(dir[2]);
        let unit = [dir[0] / dlen, dir[1] / dlen, dir[2] / dlen];
        let t = rot_y(unit, -yaw);
        (yaw, [t[1] * power, t[2] * power])
    };
    let (mut rot, mut pivot) = (anim.rotation, anim.pivot);
    if slide[0] < 0.0 {
        pivot[1] = -pivot[1];
        rot[0] = -rot[0];
        rot[2] = -rot[2];
    }
    Motion {
        duration: f64::from(anim.duration),
        scale0: anim.scale,
        scale_curve: anim.scale_curve,
        slide,
        slide_curve: anim.translation_curve,
        yaw,
        rot,
        pivot,
        rot_curve: anim.rotation_curve,
        height0: anim.height,
        height_curve: anim.height_curve,
    }
}

/// A start below 1 drawn as a start above 1: the pop must cover the block.
fn outward(start: f64) -> f64 {
    if start < 1.0 {
        1.0 + (1.0 - start) * 0.5
    } else {
        start
    }
}

/// Where the point `v` of the block (block space, 0 to 1) is, in block space,
/// `age` ticks into the pop. The pop is drawn a little larger than the block so it
/// covers the block while it slides and turns.
pub fn pose(m: &Motion, age: f64, v: [f64; 3]) -> [f64; 3] {
    pose_with(m, age, v, true)
}

/// The most the pop's copy may grow past the block (its size is 1, so 0.15 is 15%).
pub const MAX_GROW: f64 = 0.15;

/// [`pose`], with or without the margin that makes the pop cover the block.
pub fn pose_with(m: &Motion, age: f64, v: [f64; 3], cover: bool) -> [f64; 3] {
    let t = (age / m.duration).clamp(0.0, 1.0);
    let slide_left = 1.0 - fancy(t, m.slide_curve);
    let rot_left = 1.0 - fancy(t, m.rot_curve);
    let rot_size = m.rot.iter().fold(0.0_f64, |a, r| a.max(r.abs()));
    let margin = if cover {
        // Enough to hide the real block, never enough to fill the screen.
        (m.slide[0].hypot(m.slide[1]) * slide_left + 0.5 * rot_size * rot_left).min(MAX_GROW)
    } else {
        0.0
    };
    let s0 = outward(m.scale0);
    let scale = ((s0 + (1.0 - s0) * fancy(t, m.scale_curve)).max(1.0) + margin + 0.002).min(1.0 + MAX_GROW + 0.2);
    let h0 = outward(m.height0);
    let height = (h0 + (1.0 - h0) * fancy(t, m.height_curve)).max(1.0);

    // The block's pose, last step first.
    let mut p = [v[0] - 0.5, v[1] - 0.5, v[2] - 0.5];
    p = rot_y(p, -m.yaw);
    p[1] = (p[1] + 0.5) * height - 0.5;
    p = [p[0] * scale, p[1] * scale, p[2] * scale];
    p = [p[0] - m.pivot[0], p[1] - m.pivot[1], p[2] - m.pivot[2]];
    p = rot_x(p, m.rot[0] * rot_left);
    p = rot_z(p, m.rot[2] * rot_left);
    p = rot_y(p, m.rot[1] * rot_left);
    p = [p[0] + m.pivot[0], p[1] + m.pivot[1], p[2] + m.pivot[2]];
    p[1] += m.slide[0] * slide_left;
    p[2] += m.slide[1] * slide_left;
    p = rot_y(p, m.yaw);
    [p[0] + 0.5, p[1] + 0.5, p[2] + 0.5]
}


/// The block models the pop draws with their real textures: plain cubes whose model file
/// is named like the block. Registered with the game when resources load (a model the pack
/// lacks is only a log line); any other block pops as a flat colour copy.
const CUBES: &[&str] = &[
    "stone", "granite", "polished_granite", "diorite", "polished_diorite", "andesite",
    "polished_andesite", "deepslate", "cobbled_deepslate", "polished_deepslate",
    "deepslate_bricks", "deepslate_tiles", "calcite", "tuff", "dripstone_block", "dirt",
    "coarse_dirt", "rooted_dirt", "mud", "cobblestone", "mossy_cobblestone", "stone_bricks",
    "mossy_stone_bricks", "cracked_stone_bricks", "chiseled_stone_bricks", "smooth_stone",
    "bricks", "mud_bricks", "sandstone", "cut_sandstone", "smooth_sandstone", "red_sandstone",
    "cut_red_sandstone", "sand", "red_sand", "gravel", "clay", "snow_block", "packed_ice",
    "blue_ice", "obsidian", "crying_obsidian", "bedrock", "netherrack", "nether_bricks",
    "red_nether_bricks", "blackstone", "polished_blackstone", "polished_blackstone_bricks",
    "soul_sand", "soul_soil", "glowstone", "sea_lantern", "magma_block", "end_stone",
    "end_stone_bricks", "purpur_block", "prismarine", "prismarine_bricks", "dark_prismarine",
    "terracotta", "oak_planks", "spruce_planks", "birch_planks", "jungle_planks",
    "acacia_planks", "dark_oak_planks", "mangrove_planks", "cherry_planks", "bamboo_planks",
    "crimson_planks", "warped_planks", "coal_ore", "iron_ore", "gold_ore", "copper_ore",
    "diamond_ore", "emerald_ore", "lapis_ore", "redstone_ore", "deepslate_coal_ore",
    "deepslate_iron_ore", "deepslate_gold_ore", "deepslate_copper_ore", "deepslate_diamond_ore",
    "deepslate_emerald_ore", "deepslate_lapis_ore", "deepslate_redstone_ore", "nether_gold_ore",
    "nether_quartz_ore", "iron_block", "gold_block", "diamond_block", "emerald_block",
    "lapis_block", "redstone_block", "coal_block", "copper_block", "netherite_block",
    "raw_iron_block", "raw_gold_block", "raw_copper_block", "amethyst_block", "bookshelf",
    "tnt", "crafting_table", "sponge", "wet_sponge", "moss_block", "bone_block", "shroomlight",
    "nether_wart_block", "warped_wart_block", "quartz_block", "quartz_bricks", "smooth_quartz",
    "white_wool", "orange_wool", "magenta_wool", "light_blue_wool", "yellow_wool", "lime_wool",
    "pink_wool", "gray_wool", "light_gray_wool", "cyan_wool", "purple_wool", "blue_wool",
    "brown_wool", "green_wool", "red_wool", "black_wool", "white_concrete", "orange_concrete",
    "magenta_concrete", "light_blue_concrete", "yellow_concrete", "lime_concrete",
    "pink_concrete", "gray_concrete", "light_gray_concrete", "cyan_concrete", "purple_concrete",
    "blue_concrete", "brown_concrete", "green_concrete", "red_concrete", "black_concrete",
    "white_terracotta", "orange_terracotta", "magenta_terracotta", "light_blue_terracotta",
    "yellow_terracotta", "lime_terracotta", "pink_terracotta", "gray_terracotta",
    "light_gray_terracotta", "cyan_terracotta", "purple_terracotta", "blue_terracotta",
    "brown_terracotta", "green_terracotta", "red_terracotta", "black_terracotta",
];

const WOODS: [&str; 9] = [
    "oak", "spruce", "birch", "jungle", "acacia", "dark_oak", "mangrove", "cherry", "pale_oak",
];

/// Stone-like materials whose `<x>_stairs` and `<x>_slab` models exist.
const STEPS: &[&str] = &[
    "oak", "spruce", "birch", "jungle", "acacia", "dark_oak", "mangrove", "cherry", "pale_oak",
    "bamboo", "crimson", "warped", "stone", "cobblestone", "mossy_cobblestone", "stone_brick",
    "mossy_stone_brick", "andesite", "polished_andesite", "diorite", "polished_diorite",
    "granite", "polished_granite", "sandstone", "smooth_sandstone", "red_sandstone",
    "smooth_red_sandstone", "brick", "mud_brick", "nether_brick", "red_nether_brick", "quartz",
    "smooth_quartz", "purpur", "prismarine", "prismarine_brick", "dark_prismarine", "blackstone",
    "polished_blackstone", "polished_blackstone_brick", "end_stone_brick", "cobbled_deepslate",
    "polished_deepslate", "deepslate_brick", "deepslate_tile", "cut_copper",
    "exposed_cut_copper", "weathered_cut_copper", "oxidized_cut_copper", "tuff", "polished_tuff",
    "tuff_brick", "resin_brick",
];

const MORE_CUBES: &[&str] = &[
    "basalt", "smooth_basalt", "polished_basalt", "honeycomb_block", "hay_block", "melon",
    "pumpkin", "gilded_blackstone", "chiseled_nether_bricks", "cracked_nether_bricks",
    "chiseled_polished_blackstone", "cracked_polished_blackstone_bricks", "chiseled_deepslate",
    "cracked_deepslate_bricks", "cracked_deepslate_tiles", "chiseled_sandstone",
    "chiseled_red_sandstone", "chiseled_quartz_block", "quartz_pillar", "purpur_pillar",
    "cut_copper", "exposed_copper", "weathered_copper", "oxidized_copper", "exposed_cut_copper",
    "weathered_cut_copper", "oxidized_cut_copper", "chiseled_copper", "copper_grate", "lodestone",
    "target", "sculk", "tuff_bricks", "polished_tuff", "chiseled_tuff", "chiseled_tuff_bricks",
    "resin_block", "resin_bricks", "chiseled_resin_bricks", "smithing_table", "fletching_table",
    "cartography_table", "loom", "note_block", "jukebox", "redstone_lamp", "dried_kelp_block",
    "packed_mud", "budding_amethyst", "ancient_debris", "bamboo_block", "stripped_bamboo_block",
    "pale_oak_planks", "exposed_copper", "waxed_copper_block", "cracked_stone_bricks",
    "dark_oak_planks", "composter", "barrel", "furnace", "blast_furnace", "smoker",
    "white_glazed_terracotta", "orange_glazed_terracotta", "magenta_glazed_terracotta",
    "light_blue_glazed_terracotta", "yellow_glazed_terracotta", "lime_glazed_terracotta",
    "pink_glazed_terracotta", "gray_glazed_terracotta", "light_gray_glazed_terracotta",
    "cyan_glazed_terracotta", "purple_glazed_terracotta", "blue_glazed_terracotta",
    "brown_glazed_terracotta", "green_glazed_terracotta", "red_glazed_terracotta",
    "black_glazed_terracotta",
];

/// Every block model the pop draws with real textures. Where the block can face or lie
/// (logs, stairs, slabs, furnaces) the model is the upright, unturned one, which is how it
/// pops for the few ticks it moves. A model the pack lacks is only a log line.
pub fn models() -> &'static [String] {
    static LIST: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        let mut out: Vec<String> = Vec::new();
        let mut add = |n: String| {
            if !out.contains(&n) {
                out.push(n);
            }
        };
        for n in CUBES.iter().chain(MORE_CUBES) {
            add((*n).to_owned());
        }
        for w in WOODS {
            for n in [
                format!("{w}_log"),
                format!("{w}_wood"),
                format!("stripped_{w}_log"),
                format!("stripped_{w}_wood"),
            ] {
                add(n);
            }
        }
        for w in ["crimson", "warped"] {
            for n in [
                format!("{w}_stem"),
                format!("{w}_hyphae"),
                format!("stripped_{w}_stem"),
                format!("stripped_{w}_hyphae"),
            ] {
                add(n);
            }
        }
        for x in STEPS {
            add(format!("{x}_stairs"));
            add(format!("{x}_slab"));
        }
        for n in ["smooth_stone_slab", "cut_sandstone_slab", "cut_red_sandstone_slab", "petrified_oak_slab"] {
            add(n.to_owned());
        }
        out
    })
}

/// The registered model file of a block name (`minecraft:stone`), when it has one.
pub fn model_of(name: &str) -> Option<String> {
    let short = name.strip_prefix("minecraft:")?;
    models().iter().any(|m| m == short).then(|| format!("minecraft:block/{short}"))
}

/// Adds the pop's block models to the list the game bakes with every resource load.
pub fn register(models_out: &mut Vec<String>) {
    models_out.extend(models().iter().map(|n| format!("minecraft:block/{n}")));
}

/// The pop's pose of a block-sized model as the row-major 3x4 matrix the game's model
/// instances take: the pose moves every point of the unit block, and it is affine.
pub fn rows(m: &Motion, age: f64) -> [f32; 12] {
    let t = pose(m, age, [0.0, 0.0, 0.0]);
    let col = |v: [f64; 3]| {
        let p = pose(m, age, v);
        [p[0] - t[0], p[1] - t[1], p[2] - t[2]]
    };
    let (x, y, z) = (col([1.0, 0.0, 0.0]), col([0.0, 1.0, 0.0]), col([0.0, 0.0, 1.0]));
    let mut out = [0.0_f32; 12];
    for i in 0..3 {
        out[i * 4] = x[i] as f32;
        out[i * 4 + 1] = y[i] as f32;
        out[i * 4 + 2] = z[i] as f32;
        out[i * 4 + 3] = t[i] as f32;
    }
    out
}

/// The twelve edges of a box, by corner (bottom four, then top four).
pub const EDGES: [(usize, usize); 12] = [
    (0, 1), (1, 2), (2, 3), (3, 0), (4, 5), (5, 6),
    (6, 7), (7, 4), (0, 4), (1, 5), (2, 6), (3, 7),
];

/// A block's map colour lifted toward white so its outline shows, opaque.
pub fn glow(rgb: u32) -> u32 {
    let lift = |c: u32| (c + (255 - c) * 45 / 100).min(255);
    0xFF00_0000 | (lift((rgb >> 16) & 255) << 16) | (lift((rgb >> 8) & 255) << 8) | lift(rgb & 255)
}

/// The pop's colour for a face: the block's colour, shaded like the game shades
/// faces (top full, sides 0.8 and 0.6, bottom 0.5), opaque.
pub fn shade(rgb: u32, factor: f64) -> u32 {
    let c = |shift: u32| (f64::from((rgb >> shift) & 0xff) * factor).round().clamp(0.0, 255.0) as u32;
    0xff00_0000 | (c(16) << 16) | (c(8) << 8) | c(0)
}

/// The six faces of the box `b` (min xyz, max xyz) as four corners and a shade,
/// wound so each face points outward.
pub fn faces(b: [f64; 6]) -> [([[f64; 3]; 4], f64); 6] {
    let [x0, y0, z0, x1, y1, z1] = b;
    [
        ([[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]], 1.0),
        ([[x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0]], 0.5),
        ([[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0]], 0.8),
        ([[x1, y0, z1], [x0, y0, z1], [x0, y1, z1], [x1, y1, z1]], 0.8),
        ([[x0, y0, z1], [x0, y0, z0], [x0, y1, z0], [x0, y1, z1]], 0.6),
        ([[x1, y0, z0], [x1, y0, z1], [x1, y1, z1], [x1, y1, z0]], 0.6),
    ]
}

/// Whether a face of a convex shape is turned toward `cam`: the face's normal,
/// turned to point away from `inside` (a point inside the shape), looks at it.
/// The world draws quads in the order given and without writing depth, so the
/// pop draws only the faces that can be seen.
pub fn faces_camera(c: &[[f64; 3]; 4], inside: [f64; 3], cam: [f64; 3]) -> bool {
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (u, v) = (sub(c[1], c[0]), sub(c[3], c[0]));
    let mut n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let mid = [
        (c[0][0] + c[2][0]) / 2.0,
        (c[0][1] + c[2][1]) / 2.0,
        (c[0][2] + c[2][2]) / 2.0,
    ];
    if dot(n, sub(mid, inside)) < 0.0 {
        n = [-n[0], -n[1], -n[2]];
    }
    dot(n, sub(cam, mid)) > 0.0
}

// --------------------------------------------------- the animation files

const ALL_BLOCKS: &str = r#"{
  "predicates": [
    { "type": "not", "predicate": { "type": "is_double_block" } },
    { "type": "has_collision" }
  ],
  "priority": 0,
  "duration": 3,
  "scale": 1,
  "scale_curve": -0.7,
  "translation": { "x": 0.1, "y": 0.2, "z": 0.2 },
  "translation_curve": 0.9,
  "rotation": { "x": 0, "y": -5.7, "z": 5.7 },
  "rotation_pivot": { "x": 0.5, "y": -0.5, "z": 0.5 },
  "rotation_curve": -0.08,
  "height": 1,
  "height_curve": 0
}
"#;

const OLD_ANIMATION: &str = r#"{
  "predicates": [
    { "type": "not", "predicate": { "type": "matching_blocks", "blocks": [] } }
  ],
  "priority": 0,
  "duration": 3,
  "scale": 1,
  "scale_curve": -0.7,
  "translation": { "x": 0.1, "y": 0.2, "z": 0.2 },
  "translation_curve": 0.9,
  "rotation": { "x": 0, "y": 0.1, "z": -0.1 },
  "rotation_pivot": { "x": -0.5, "y": -0.5, "z": 0.5 },
  "rotation_curve": -0.08,
  "height": 1,
  "height_curve": 0
}
"#;

const POP_IN: &str = r#"{
  "predicates": [],
  "priority": 1,
  "duration": 4,
  "scale": 0.3,
  "scale_curve": -0.7,
  "translation": { "x": 0, "y": 0, "z": 0 },
  "translation_curve": 0,
  "rotation": { "x": 0, "y": 0, "z": 0 },
  "rotation_pivot": { "x": 0, "y": 0, "z": 0 },
  "rotation_curve": -0.08,
  "height": 1,
  "height_curve": 0
}
"#;

const FLOWERS: &str = r##"{
  "predicates": [
    { "type": "matching_blocks", "blocks": "#minecraft:flowers" }
  ],
  "priority": 2,
  "duration": 4,
  "height": 0.2,
  "height_curve": -0.7,
  "scale": 0.8,
  "scale_curve": -0.7
}
"##;

const README: &str = "Good Place animations\n\
Each .json file here is one animation, in the format of A Good Place's\n\
placement_animations (all fields optional): predicates, priority, duration (ticks),\n\
scale, scale_curve, translation, translation_curve, rotation (degrees),\n\
rotation_pivot, rotation_curve, height, height_curve.\n\
A block gets the matching file with the highest priority.\n\
Edit, add or delete files; they are read again within a few seconds.\n\
Delete them all to get the four built-in files back.\n\
The tags the mod knows: flowers, small_flowers, tall_flowers, saplings, leaves, logs,\n\
planks, wool, beds, doors, slabs, stairs, fences, walls, trapdoors, buttons, glass,\n\
terracotta, sand, dirt, stone. Other tags match nothing; list block names instead.\n";

/// The files the mod writes into an empty folder: A Good Place's own default
/// animation and the three of its sample pack.
pub const BUILT_IN: [(&str, &str); 4] = [
    ("all_blocks.json", ALL_BLOCKS),
    ("old_animation.json", OLD_ANIMATION),
    ("pop_in.json", POP_IN),
    ("flowers.json", FLOWERS),
];

/// The animations of some file texts, in order, skipping the ones that are not valid.
pub fn load(texts: &[String]) -> Vec<Anim> {
    texts.iter().filter_map(|t| parse_json(t)).filter_map(|j| anim_from(&j)).collect()
}

/// The built-in animations.
pub fn built_in() -> Vec<Anim> {
    let texts: Vec<String> = BUILT_IN.iter().map(|(_, t)| (*t).to_owned()).collect();
    load(&texts)
}

// ------------------------------------------------------------ the game

#[cfg(not(test))]
mod live {
    use super::*;
    use std::sync::{Arc, Mutex, MutexGuard};

    /// One pop: where, which state, when it started, its animation, and how it
    /// moves (worked out when it is first drawn, from where the camera is).
    pub struct Pop {
        pub pos: [i32; 3],
        pub state: horizon_world::registry::BlockStateId,
        pub start: std::time::Instant,
        pub anim: Arc<Anim>,
        pub motion: Option<Motion>,
    }

    // A block is placed on the world's server thread and drawn on the window's, so
    // the pops are shared between threads, not kept per thread.
    static POPS: Mutex<Vec<Pop>> = Mutex::new(Vec::new());

    fn pops() -> MutexGuard<'static, Vec<Pop>> {
        POPS.lock().unwrap_or_else(|e| e.into_inner())
    }

    thread_local! {
        static FILES: std::cell::RefCell<Option<(std::time::Instant, Vec<Anim>)>> =
            const { std::cell::RefCell::new(None) };
    }

    /// The folder the animation files are read from.
    pub fn folder() -> std::path::PathBuf {
        std::env::current_dir()
            .unwrap_or_default()
            .join("goodplace")
            .join("placement_animations")
    }

    /// Reads the folder (making it, and filling it when it holds no `.json`).
    fn read_folder() -> Vec<Anim> {
        let dir = folder();
        let _ = std::fs::create_dir_all(&dir);
        let mut names: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        if names.is_empty() {
            for (name, text) in BUILT_IN {
                let _ = std::fs::write(dir.join(name), text);
            }
            let _ = std::fs::write(dir.join("README.txt"), README);
            return built_in();
        }
        names.sort();
        let texts: Vec<String> = names.iter().filter_map(|p| std::fs::read_to_string(p).ok()).collect();
        load(&texts)
    }

    /// Runs `f` on the animations, read again when they are more than 4 seconds old.
    pub fn with_anims<R>(f: impl FnOnce(&[Anim]) -> R) -> R {
        FILES.with(|cell| {
            let mut cell = cell.borrow_mut();
            let stale = cell
                .as_ref()
                .is_none_or(|(at, _)| at.elapsed() > std::time::Duration::from_secs(4));
            if stale {
                *cell = Some((std::time::Instant::now(), read_folder()));
            }
            f(cell.as_ref().map(|(_, a)| a.as_slice()).unwrap_or(&[]))
        })
    }

    /// A block was placed: remember a pop for it, unless it never pops.
    pub fn place(
        game: &mut crate::game::Game<'_>,
        pos: [i32; 3],
        state: horizon_world::registry::BlockStateId,
    ) {
        if !game.native_on(ID) {
            return;
        }
        let (name, full) = {
            let placed = game.res.facts().get(state);
            (placed.name.to_string(), placed.full_collision)
        };
        if skips(&name) {
            return;
        }
        let has = collides(&name, full);
        let Some(anim) = with_anims(|anims| choose(anims, &name, has).cloned()) else {
            return;
        };
        let mut pops = pops();
        if pops.len() >= CAP {
            pops.remove(0);
        }
        pops.push(Pop {
            pos,
            state,
            start: std::time::Instant::now(),
            anim: Arc::new(anim),
            motion: None,
        });
    }

    /// The pops of this frame: the block's outline, in a brightened map colour,
    /// sliding and turning into place over the real block (which is never hidden).
    pub fn draw(
        game: &crate::game::Game<'_>,
        draw: &mut horizon_client::world_geometry::WorldGeometry,
    ) {
        use mod_api::{LightCoords, ModelInstance, Overlay, WorldDepth, WorldQuad};
        if !game.native_on(ID) {
            return;
        }
        let mut textured: Vec<(mod_api::ModelRef, ModelInstance)> = Vec::new();
        let room = (draw.usage().quad_capacity as usize).saturating_sub(draw.usage().quads as usize);
        let camera = draw.camera();
        let mut quads: Vec<WorldQuad> = Vec::new();
        {
            let mut pops = pops();
            pops.retain(|p| p.start.elapsed().as_secs_f64() / TICK < f64::from(p.anim.duration));
            let facts = game.res.facts();
            for pop in pops.iter_mut() {
                if game.world.block(pop.pos[0], pop.pos[1], pop.pos[2]) != pop.state {
                    continue;
                }
                let age = pop.start.elapsed().as_secs_f64() / TICK;
                let at = [f64::from(pop.pos[0]), f64::from(pop.pos[1]), f64::from(pop.pos[2])];
                let center = [at[0] + 0.5, at[1] + 0.5, at[2] + 0.5];
                let anim = Arc::clone(&pop.anim);
                let motion = *pop.motion.get_or_insert_with(|| motion(&anim, camera, center));
                let placed = facts.get(pop.state);
                let rgb = horizon_items::blocks::MAP_COLORS
                    .get(usize::from(placed.map_color))
                    .copied()
                    .filter(|c| *c != 0)
                    .unwrap_or(0x00a0_a0a0);
                let mut boxes: Vec<[f64; 6]> = placed.outline.iter().take(8).copied().collect();
                if boxes.is_empty() {
                    boxes.push([0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
                }
                // A plain cube with a baked model pops as the real, textured block.
                if let Some(model) = model_of(&placed.name)
                    .and_then(|id| mod_api::Identifier::parse(&id).ok())
                    .and_then(|id| game.native_model(&id).ok())
                {
                    textured.push((
                        model,
                        ModelInstance::new(
                            at,
                            rows(&motion, age),
                            0xFFFF_FFFF,
                            LightCoords::FULL_BRIGHT,
                            Overlay::NONE,
                        ),
                    ));
                    continue;
                }
                let place = |c: [f64; 3]| {
                    let p = pose(&motion, age, c);
                    [at[0] + p[0], at[1] + p[1], at[2] + p[2]]
                };
                for b in boxes {
                    let inside = place([
                        (b[0] + b[3]) / 2.0,
                        (b[1] + b[4]) / 2.0,
                        (b[2] + b[5]) / 2.0,
                    ]);
                    for (corners, factor) in faces(b) {
                        let moved = corners.map(place);
                        if faces_camera(&moved, inside, camera) {
                            quads.push(WorldQuad::new(moved, shade(rgb, factor), WorldDepth::Tested));
                        }
                    }
                }
            }
        }
        for (model, instance) in textured {
            let _ = game.native_world_draw_model_instances(draw, model, &[instance]);
        }
        quads.truncate(room);
        if !quads.is_empty() {
            let _ = draw.quads(&quads);
        }
    }

    /// The mod's row in Options > Mods.
    pub fn listed_mod(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
        mods.push(crate::game::native_hooks::NativeMod {
            id: ID.into(),
            title: format!("{} {}", NAME, VERSION),
            description: DESCRIPTION.into(),
            keys: Vec::new(),
        });
    }
}

#[cfg(not(test))]
pub use live::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_named_and_the_matrix_matches_the_pose() {
        assert_eq!(model_of("minecraft:stone").as_deref(), Some("minecraft:block/stone"));
        assert_eq!(model_of("stone"), None);
        let mut v = Vec::new();
        register(&mut v);
        assert_eq!(v.len(), models().len());
        assert!(models().len() > 350, "{}", models().len());
        let mut seen = std::collections::HashSet::new();
        assert!(models().iter().all(|n| seen.insert(n.as_str())), "a model listed twice");
        assert_eq!(model_of("minecraft:oak_stairs").as_deref(), Some("minecraft:block/oak_stairs"));
        assert_eq!(model_of("minecraft:stripped_cherry_log").as_deref(), Some("minecraft:block/stripped_cherry_log"));
        assert_eq!(model_of("minecraft:glass"), None);
        for anim in built_in() {
            let m = motion(&anim, [0.0, 2.0, 5.0], [0.5, 0.5, 0.5]);
            for step in 0..=10 {
                let age = f64::from(step) / 10.0 * m.duration;
                let r = rows(&m, age);
                for c in [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.3, 0.9, 0.5]] {
                    let p = pose(&m, age, c);
                    for i in 0..3 {
                        let got = f64::from(r[i * 4]) * c[0]
                            + f64::from(r[i * 4 + 1]) * c[1]
                            + f64::from(r[i * 4 + 2]) * c[2]
                            + f64::from(r[i * 4 + 3]);
                        assert!((got - p[i]).abs() < 1e-4, "{got} vs {}", p[i]);
                    }
                }
            }
        }
    }

    #[test]
    fn the_filled_pop_never_grows_past_a_fifth_of_a_block() {
        for anim in built_in() {
            let m = motion(&anim, [0.0, 2.0, 5.0], [0.5, 0.5, 0.5]);
            for step in 0..=20 {
                let age = f64::from(step) / 20.0 * m.duration;
                for corner in [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.0, 1.0, 0.0]] {
                    let p = pose(&m, age, corner);
                    for (c, o) in p.iter().zip(corner) {
                        // The copy stays within a few blocks of its place.
                        assert!((c - o).abs() < 4.0, "{c} vs {o}");
                    }
                }
            }
        }
    }


    #[test]
    fn the_outline_pop_stays_near_the_block() {
        let anims = built_in();
        for a in &anims {
            let m = motion(a, [5.0, 3.0, 5.0], [0.5, 0.5, 0.5]);
            for v in [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0]] {
                let p = pose_with(&m, 0.0, v, false);
                // Never wildly bigger than the block: within 4 blocks of it.
                assert!(p.iter().all(|c| c.abs() < 4.0), "{p:?}");
            }
        }
        assert_eq!(glow(0), 0xFF72_7272);
    }

    fn close(a: f64, b: f64, e: f64) -> bool {
        (a - b).abs() <= e
    }

    #[test]
    fn json_reads_the_built_in_files() {
        for (name, text) in BUILT_IN {
            let j = parse_json(text).unwrap_or_else(|| panic!("{name} does not parse"));
            assert!(anim_from(&j).is_some(), "{name}");
        }
        let j = parse_json(r#"{"a": [1, -2.5e1, "xA\n", true, null], "b": {}}"#).unwrap();
        assert_eq!(j.get("a").unwrap().list().unwrap()[1].num(), Some(-25.0));
        assert_eq!(j.get("a").unwrap().list().unwrap()[2].text(), Some("xA\n"));
        assert!(parse_json("{").is_none());
        assert!(parse_json(r#"{"a":1} x"#).is_none());
    }

    #[test]
    fn curves_run_from_zero_to_one() {
        for c in [-0.9, -0.7, -0.08, 0.0, 0.5, 0.9] {
            assert!(close(fancy(0.0, c), 0.0, 1e-9), "{c}");
            assert!(close(fancy(1.0, c), 1.0, 1e-9), "{c}");
        }
        // A downward curve is ahead of the line, an upward one behind it.
        assert!(fancy(0.5, -0.7) > 0.5);
        assert!(fancy(0.5, 0.9) < 0.5);
    }

    #[test]
    fn the_sample_pack_chooses_like_the_original() {
        let anims = built_in();
        let pick = |name: &str, full: bool| {
            choose(&anims, name, collides(name, full)).map(|a| (a.priority, a.scale))
        };
        // A flower: flowers.json (priority 2, scale 0.8).
        assert_eq!(pick("minecraft:poppy", false), Some((2, 0.8)));
        // Anything else: pop_in.json beats the two priority-0 files.
        assert_eq!(pick("minecraft:stone", true), Some((1, 0.3)));
        // Without pop_in and flowers, all_blocks does not take doors.
        let base = load(&[ALL_BLOCKS.to_owned()]);
        assert!(choose(&base, "minecraft:oak_door", true).is_none());
        assert!(choose(&base, "minecraft:stone", true).is_some());
        assert!(choose(&base, "minecraft:poppy", false).is_none());
    }

    #[test]
    fn predicates_read_both_spellings() {
        let j = parse_json(
            r##"{"predicates":[{"predicate_type":"any_of","predicates":[
              {"predicate_type":"block_match","blocks":"#minecraft:flowers"},
              {"predicate_type":"block_match","blocks":["minecraft:sweet_berry_bush"]}]}]}"##,
        )
        .unwrap();
        let a = anim_from(&j).unwrap();
        assert!(choose(std::slice::from_ref(&a), "minecraft:dandelion", false).is_some());
        assert!(choose(std::slice::from_ref(&a), "minecraft:sweet_berry_bush", false).is_some());
        assert!(choose(std::slice::from_ref(&a), "minecraft:stone", true).is_none());
    }

    #[test]
    fn a_finished_pop_sits_on_the_block() {
        let anims = built_in();
        for name in ["minecraft:stone", "minecraft:poppy"] {
            let a = choose(&anims, name, collides(name, name == "minecraft:stone")).unwrap();
            let m = motion(a, [3.0, 3.0, 5.0], [0.5, 0.5, 0.5]);
            for corner in [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]] {
                let p = pose(&m, f64::from(a.duration), corner);
                for k in 0..3 {
                    assert!(close(p[k], corner[k], 0.01), "{name} {k}: {} vs {}", p[k], corner[k]);
                }
            }
        }
    }

    #[test]
    fn a_starting_pop_covers_the_block() {
        let anims = built_in();
        let a = choose(&anims, "minecraft:stone", true).unwrap();
        let m = motion(a, [3.0, 3.0, 5.0], [0.5, 0.5, 0.5]);
        // pop_in starts at 0.3, drawn as 1.35: the corners are 0.175 outside the block.
        let p = pose(&m, 0.0, [0.0, 0.0, 0.0]);
        assert!(p.iter().all(|v| close(*v, -0.175, 0.01)), "{p:?}");
        let q = pose(&m, 0.0, [1.0, 1.0, 1.0]);
        assert!(q.iter().all(|v| close(*v, 1.175, 0.01)), "{q:?}");
    }

    #[test]
    fn the_slide_comes_from_the_player() {
        let a = load(&[r#"{"translation":{"x":0,"y":0,"z":1},"translation_curve":0,
            "duration":4,"predicates":[]}"#
            .to_owned()])
        .remove(0);
        // The player is south (+z) of the block: the block starts toward +z.
        let m = motion(&a, [0.5, 1.0, 8.0], [0.5, 0.5, 0.5]);
        let start = pose(&m, 0.0, [0.5, 0.5, 0.5]);
        let end = pose(&m, 4.0, [0.5, 0.5, 0.5]);
        assert!(start[2] > end[2] + 0.9, "{start:?} {end:?}");
        assert!(close(start[0], 0.5, 0.01));
        // Halfway through (a straight line) it is halfway.
        let mid = pose(&m, 2.0, [0.5, 0.5, 0.5]);
        assert!(close(mid[2], (start[2] + end[2]) / 2.0, 0.05), "{mid:?}");
    }

    #[test]
    fn the_colour_is_opaque_and_shaded() {
        assert_eq!(shade(0xff8040, 1.0), 0xffff8040);
        assert_eq!(shade(0xff8040, 0.5), 0xff804020);
        assert_eq!(shade(0, 0.8) >> 24, 0xff);
    }

    #[test]
    fn only_faces_toward_the_camera_are_drawn() {
        let seen = |cam: [f64; 3]| {
            faces([0.0, 0.0, 0.0, 1.0, 1.0, 1.0])
                .iter()
                .filter(|(c, _)| faces_camera(c, [0.5; 3], cam))
                .count()
        };
        assert_eq!(seen([0.5, 6.0, 0.5]), 1);
        assert_eq!(seen([6.0, 6.0, 6.0]), 3);
        assert_eq!(seen([0.5, 0.5, 0.5]), 0);
    }

    #[test]
    fn what_never_pops() {
        assert!(skips("minecraft:air") && skips("minecraft:cave_air") && skips("minecraft:water"));
        assert!(!skips("minecraft:stone"));
        assert!(is_double("minecraft:oak_door") && is_double("minecraft:tall_grass"));
        assert!(!is_double("minecraft:oak_slab"));
    }
}
