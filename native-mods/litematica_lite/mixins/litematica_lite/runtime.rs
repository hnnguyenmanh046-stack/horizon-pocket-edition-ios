// Litematica Lite: reads a .litematic schematic and shows it as boxes in the world.
// It only draws and chats; it never places or breaks a block.
// This file is both the mod's library (its tests) and the module the bundle adds.

use std::collections::HashMap;
use std::sync::Mutex;

/// The mod's id: its row in Options > Mods.
pub const ID: &str = "litematica_lite";
pub const NAME: &str = "Litematica Lite";
pub const VERSION: &str = "0.2.0";
pub const DESCRIPTION: &str =
    "Shows a .litematic schematic as boxes, one layer at a time if asked, with a material \
     list, and Easy Place puts the right block down for you. /schem";

/// ARGB of a box for a block the schematic wants and the world lacks.
pub const MISSING: u32 = 0xCC3C_8CFF;
/// ARGB of a box where the world has a different block.
pub const WRONG: u32 = 0xCCFF_3C3C;

/// Most boxes one frame draws (the nearest ones).
pub const MAX_BOXES: usize = 1200;
/// Most blocks a schematic may hold.
pub const MAX_BLOCKS: usize = 4_000_000;

// ---------------------------------------------------------------------------
// Easy Place (the printer): what a tick may do
// ---------------------------------------------------------------------------

/// How far Easy Place reaches, in blocks (vanilla's survival reach).
pub const REACH: f64 = 4.5;
/// Most blocks Easy Place puts down in one tick.
pub const MAX_PER_TICK: usize = 2;
/// Rows the material list's HUD shows at most (the rest stays in /schem materials).
pub const HUD_ROWS: usize = 8;
/// The material list's box.
pub const HUD_BG: u32 = 0x78_000000;
pub const HUD_INK: u32 = 0xFF_FFFF;
/// Seconds between two "this block is not in your hotbar" hints of one kind.
pub const HINT_EVERY: u64 = 10;

// ---------------------------------------------------------------------------
// NBT (just what a .litematic needs)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Nbt {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(usize),
    Str(String),
    List(Vec<Nbt>),
    Compound(Vec<(String, Nbt)>),
    IntArray(usize),
    LongArray(Vec<i64>),
}

impl Nbt {
    pub fn get(&self, key: &str) -> Option<&Nbt> {
        match self {
            Nbt::Compound(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn int(&self) -> Option<i32> {
        match self {
            Nbt::Int(v) => Some(*v),
            Nbt::Short(v) => Some(i32::from(*v)),
            Nbt::Byte(v) => Some(i32::from(*v)),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            Nbt::Str(s) => Some(s),
            _ => None,
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.data.len());
        let Some(end) = end else {
            return Err("the file ends too early".into());
        };
        let out = &self.data[self.at..end];
        self.at = end;
        Ok(out)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn i16(&mut self) -> Result<i16, String> {
        Ok(i16::from_be_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i64(&mut self) -> Result<i64, String> {
        Ok(i64::from_be_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<String, String> {
        let len = usize::from(self.i16()? as u16);
        Ok(String::from_utf8_lossy(self.take(len)?).into_owned())
    }
    fn length(&mut self, unit: usize) -> Result<usize, String> {
        let len = self.i32()?;
        let len = usize::try_from(len).map_err(|_| "a negative length".to_string())?;
        let bytes = len.checked_mul(unit).ok_or("a length that is too long")?;
        if bytes > self.data.len() - self.at {
            return Err("the file ends too early".into());
        }
        Ok(len)
    }
    fn payload(&mut self, kind: u8, depth: u32) -> Result<Nbt, String> {
        if depth > 64 {
            return Err("nested too deep".into());
        }
        Ok(match kind {
            1 => Nbt::Byte(self.u8()? as i8),
            2 => Nbt::Short(self.i16()?),
            3 => Nbt::Int(self.i32()?),
            4 => Nbt::Long(self.i64()?),
            5 => Nbt::Float(f32::from_bits(self.i32()? as u32)),
            6 => Nbt::Double(f64::from_bits(self.i64()? as u64)),
            7 => {
                let len = self.length(1)?;
                self.take(len)?;
                Nbt::ByteArray(len)
            }
            8 => Nbt::Str(self.string()?),
            9 => {
                let item = self.u8()?;
                let len = self.i32()?;
                let len = usize::try_from(len).map_err(|_| "a negative length".to_string())?;
                if item == 0 && len > 0 {
                    return Err("a list of nothing".into());
                }
                if len > self.data.len() - self.at {
                    return Err("the file ends too early".into());
                }
                let mut items = Vec::with_capacity(len.min(4096));
                for _ in 0..len {
                    items.push(self.payload(item, depth + 1)?);
                }
                Nbt::List(items)
            }
            10 => {
                let mut items = Vec::new();
                loop {
                    let kind = self.u8()?;
                    if kind == 0 {
                        break;
                    }
                    let name = self.string()?;
                    items.push((name, self.payload(kind, depth + 1)?));
                }
                Nbt::Compound(items)
            }
            11 => {
                let len = self.length(4)?;
                self.take(len * 4)?;
                Nbt::IntArray(len)
            }
            12 => {
                let len = self.length(8)?;
                let mut longs = Vec::with_capacity(len);
                for _ in 0..len {
                    longs.push(self.i64()?);
                }
                Nbt::LongArray(longs)
            }
            _ => return Err(format!("an unknown tag {kind}")),
        })
    }
}

/// The root compound of an uncompressed NBT file.
pub fn parse_nbt(data: &[u8]) -> Result<Nbt, String> {
    let mut r = Reader { data, at: 0 };
    if r.u8()? != 10 {
        return Err("not an NBT file".into());
    }
    r.string()?;
    r.payload(10, 0)
}

// ---------------------------------------------------------------------------
// The schematic
// ---------------------------------------------------------------------------

/// One block the schematic wants, relative to its placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub pos: [i32; 3],
    pub name: u16,
}

#[derive(Debug, Clone)]
pub struct Schematic {
    pub name: String,
    pub palette: Vec<String>,
    pub blocks: Vec<Block>,
    /// Lowest corner and the extent of everything in it, relative to the placement.
    pub min: [i32; 3],
    pub size: [i32; 3],
}

pub fn is_air(name: &str) -> bool {
    matches!(
        name,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" | "minecraft:structure_void"
    )
}

fn triple(nbt: Option<&Nbt>) -> Option<[i32; 3]> {
    let nbt = nbt?;
    Some([nbt.get("x")?.int()?, nbt.get("y")?.int()?, nbt.get("z")?.int()?])
}

/// Entry `index` of a Litematica bit array: `bits` wide, packed across the longs.
fn entry(longs: &[i64], bits: usize, index: usize) -> u64 {
    let start = index * bits;
    let word = start / 64;
    let offset = start % 64;
    let mut v = (longs[word] as u64) >> offset;
    if offset + bits > 64 {
        v |= (longs[word + 1] as u64) << (64 - offset);
    }
    v & ((1u64 << bits) - 1)
}

/// A schematic from the bytes of an uncompressed .litematic.
pub fn parse(name: &str, data: &[u8]) -> Result<Schematic, String> {
    let root = parse_nbt(data)?;
    let Some(Nbt::Compound(regions)) = root.get("Regions") else {
        return Err("no Regions: not a .litematic".into());
    };
    let mut palette: Vec<String> = Vec::new();
    let mut by_name: HashMap<String, u16> = HashMap::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut min = [i32::MAX; 3];
    let mut max = [i32::MIN; 3];
    for (region_name, region) in regions {
        let at = |what: &str| format!("region '{region_name}': {what}");
        let pos = triple(region.get("Position")).ok_or_else(|| at("no Position"))?;
        let size = triple(region.get("Size")).ok_or_else(|| at("no Size"))?;
        let Some(Nbt::List(states)) = region.get("BlockStatePalette") else {
            return Err(at("no BlockStatePalette"));
        };
        let Some(Nbt::LongArray(longs)) = region.get("BlockStates") else {
            return Err(at("no BlockStates"));
        };
        let names: Vec<&str> = states
            .iter()
            .map(|s| s.get("Name").and_then(Nbt::str).unwrap_or("minecraft:air"))
            .collect();
        if names.is_empty() {
            return Err(at("an empty palette"));
        }
        let bits = std::cmp::max(2, (usize::BITS - (names.len() - 1).leading_zeros()) as usize);
        let extent = [
            size[0].unsigned_abs() as usize,
            size[1].unsigned_abs() as usize,
            size[2].unsigned_abs() as usize,
        ];
        let total = extent[0]
            .checked_mul(extent[1])
            .and_then(|v| v.checked_mul(extent[2]))
            .ok_or_else(|| at("too big"))?;
        if total == 0 {
            continue;
        }
        if total > 64_000_000 || longs.len() * 64 < total * bits {
            return Err(at("its block data is the wrong length"));
        }
        // A negative size runs the region from its Position backwards.
        let low = [
            pos[0] + if size[0] < 0 { size[0] + 1 } else { 0 },
            pos[1] + if size[1] < 0 { size[1] + 1 } else { 0 },
            pos[2] + if size[2] < 0 { size[2] + 1 } else { 0 },
        ];
        for axis in 0..3 {
            min[axis] = min[axis].min(low[axis]);
            max[axis] = max[axis].max(low[axis] + extent[axis] as i32 - 1);
        }
        let mut ids: Vec<Option<u16>> = Vec::with_capacity(names.len());
        for n in &names {
            if is_air(n) {
                ids.push(None);
                continue;
            }
            let id = match by_name.get(*n) {
                Some(id) => *id,
                None => {
                    let id = u16::try_from(palette.len()).map_err(|_| at("too many kinds of block"))?;
                    palette.push((*n).to_owned());
                    by_name.insert((*n).to_owned(), id);
                    id
                }
            };
            ids.push(Some(id));
        }
        for y in 0..extent[1] {
            for z in 0..extent[2] {
                for x in 0..extent[0] {
                    let index = (y * extent[2] + z) * extent[0] + x;
                    let Some(Some(id)) = ids.get(entry(longs, bits, index) as usize) else {
                        continue;
                    };
                    if blocks.len() >= MAX_BLOCKS {
                        return Err(format!("more than {MAX_BLOCKS} blocks"));
                    }
                    blocks.push(Block {
                        pos: [low[0] + x as i32, low[1] + y as i32, low[2] + z as i32],
                        name: *id,
                    });
                }
            }
        }
    }
    if blocks.is_empty() {
        return Err("the schematic has no blocks".into());
    }
    let size = [max[0] - min[0] + 1, max[1] - min[1] + 1, max[2] - min[2] + 1];
    Ok(Schematic { name: name.to_owned(), palette, blocks, min, size })
}

/// A schematic placed in the world, with its blocks sorted into 16-wide columns so that
/// a frame only looks at the ones near the player.
pub struct Placed {
    pub schematic: Schematic,
    grid: HashMap<(i32, i32), Vec<u32>>,
}

impl Placed {
    pub fn new(schematic: Schematic) -> Placed {
        let mut grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, b) in schematic.blocks.iter().enumerate() {
            grid.entry((b.pos[0].div_euclid(16), b.pos[2].div_euclid(16)))
                .or_default()
                .push(i as u32);
        }
        Placed { schematic, grid }
    }

    /// Every block within `radius` of `center` once the schematic sits at `origin`, with
    /// its world position.
    pub fn near(
        &self,
        origin: [i32; 3],
        center: [f64; 3],
        radius: i32,
        mut each: impl FnMut(&Block, [i32; 3]),
    ) {
        let c = [
            center[0].floor() as i32 - origin[0],
            center[1].floor() as i32 - origin[1],
            center[2].floor() as i32 - origin[2],
        ];
        let (lo_x, hi_x) = ((c[0] - radius).div_euclid(16), (c[0] + radius).div_euclid(16));
        let (lo_z, hi_z) = ((c[2] - radius).div_euclid(16), (c[2] + radius).div_euclid(16));
        for cx in lo_x..=hi_x {
            for cz in lo_z..=hi_z {
                let Some(column) = self.grid.get(&(cx, cz)) else {
                    continue;
                };
                for &i in column {
                    let b = &self.schematic.blocks[i as usize];
                    let d = [b.pos[0] - c[0], b.pos[1] - c[1], b.pos[2] - c[2]];
                    if d.iter().all(|v| v.abs() <= radius) {
                        each(b, [b.pos[0] + origin[0], b.pos[1] + origin[1], b.pos[2] + origin[2]]);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// What a frame shows
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Correct,
    Missing,
    Wrong,
}

/// The block the world has (None where it is not loaded) against the one the schematic wants.
pub fn status(world: Option<&str>, wanted: &str) -> Status {
    match world {
        None => Status::Correct,
        Some(w) if w == wanted => Status::Correct,
        Some(w) if is_air(w) => Status::Missing,
        Some(_) => Status::Wrong,
    }
}

/// The twelve edges of the block at `at`, a hair larger than the block so they do not
/// flicker against its faces.
pub fn box_edges(at: [i32; 3]) -> [([f64; 3], [f64; 3]); 12] {
    let lo = [at[0] as f64 - 0.002, at[1] as f64 - 0.002, at[2] as f64 - 0.002];
    let hi = [at[0] as f64 + 1.002, at[1] as f64 + 1.002, at[2] as f64 + 1.002];
    let p = |x: usize, y: usize, z: usize| [[lo[0], hi[0]][x], [lo[1], hi[1]][y], [lo[2], hi[2]][z]];
    [
        (p(0, 0, 0), p(1, 0, 0)),
        (p(0, 1, 0), p(1, 1, 0)),
        (p(0, 0, 1), p(1, 0, 1)),
        (p(0, 1, 1), p(1, 1, 1)),
        (p(0, 0, 0), p(0, 1, 0)),
        (p(1, 0, 0), p(1, 1, 0)),
        (p(0, 0, 1), p(0, 1, 1)),
        (p(1, 0, 1), p(1, 1, 1)),
        (p(0, 0, 0), p(0, 0, 1)),
        (p(1, 0, 0), p(1, 0, 1)),
        (p(0, 1, 0), p(0, 1, 1)),
        (p(1, 1, 0), p(1, 1, 1)),
    ]
}

// ---------------------------------------------------------------------------
// The loaded schematic, shared between the frame and the commands
// ---------------------------------------------------------------------------

pub struct State {
    pub placed: Option<Placed>,
    pub origin: [i32; 3],
    pub radius: i32,
    pub shown: bool,
    /// One Y layer only, when set (`Layer mode`): the boxes and Easy Place work there alone.
    pub layer: Option<i32>,
    /// Easy Place: the tick puts the schematic's next blocks down itself.
    pub place: bool,
    /// The material list's box on the screen.
    pub hud: bool,
    /// The material list's rows as of `rows_at` (the tick recomputes them).
    pub rows: Option<Vec<(String, u32, u32)>>,
    pub rows_at: Option<std::time::Instant>,
    /// The block the last "not in your hotbar" hint named, and when it went out.
    pub hint: Option<(String, std::time::Instant)>,
    /// What the last materials check found, for the settings page.
    pub summary: String,
}

pub static STATE: Mutex<State> = Mutex::new(State {
    placed: None,
    origin: [0; 3],
    radius: 16,
    shown: true,
    layer: None,
    place: false,
    hud: true,
    rows: None,
    rows_at: None,
    hint: None,
    summary: String::new(),
});

pub const MIN_RADIUS: i32 = 4;
pub const MAX_RADIUS: i32 = 48;

/// The lock, whatever happened to a thread that held it.
pub fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------------------------------------------------------------------------
// Layer mode
// ---------------------------------------------------------------------------

/// The Y layer after `current`, `dir` steps of it: into the schematic from
/// `None` (its bottom when stepping up, its top when stepping down), then
/// clamped to it. `None` when there is nothing to step on.
pub fn layer_shift(min_y: i32, max_y: i32, current: Option<i32>, dir: i32) -> Option<i32> {
    if min_y > max_y {
        return None;
    }
    Some(match current {
        None if dir < 0 => max_y,
        None => min_y,
        Some(y) => (y + dir).clamp(min_y, max_y),
    })
}

/// The word a layer is named by: all of them, or its Y.
pub fn layer_label(layer: Option<i32>) -> String {
    layer.map_or_else(|| "all".to_owned(), |y| format!("y {y}"))
}

// ---------------------------------------------------------------------------
// Easy Place
// ---------------------------------------------------------------------------

/// Where a click has to land to put a block at `at`: a neighbour that can take
/// the click, the face of it that points at `at`, and that face's centre.
/// The floor first, then the four sides, then the ceiling, so a tower grows
/// from its bottom. `solid` says which neighbours can take the click.
pub fn support_face(
    at: [i32; 3],
    solid: impl Fn([i32; 3]) -> bool,
) -> Option<([i32; 3], [i32; 3], [f64; 3])> {
    const DIRS: [[i32; 3]; 6] = [
        [0, -1, 0],
        [-1, 0, 0],
        [1, 0, 0],
        [0, 0, -1],
        [0, 0, 1],
        [0, 1, 0],
    ];
    DIRS.iter().find_map(|d| {
        let n = [at[0] + d[0], at[1] + d[1], at[2] + d[2]];
        if !solid(n) {
            return None;
        }
        let face = [-d[0], -d[1], -d[2]];
        let point = [
            n[0] as f64 + 0.5 - d[0] as f64 * 0.5,
            n[1] as f64 + 0.5 - d[1] as f64 * 0.5,
            n[2] as f64 + 0.5 - d[2] as f64 * 0.5,
        ];
        Some((n, face, point))
    })
}

/// Whether `point` is within `reach` of `eye`.
pub fn in_reach(eye: [f64; 3], point: [f64; 3], reach: f64) -> bool {
    (0..3)
        .map(|i| point[i] - eye[i])
        .map(|d| d * d)
        .sum::<f64>()
        <= reach * reach
}

// ---------------------------------------------------------------------------
// The material list's HUD
// ---------------------------------------------------------------------------

/// (missing in total, `most` lines "name left/total", the most missing first).
pub fn hud_lines(rows: &[(String, u32, u32)], most: usize) -> (u32, Vec<String>) {
    let missing: u32 = rows.iter().map(|r| r.2).sum();
    let lines = rows
        .iter()
        .filter(|r| r.2 > 0)
        .take(most)
        .map(|(name, total, left)| format!("{name} {left}/{total}"))
        .collect();
    (missing, lines)
}

/// Whether the tick must count the schematic against the world again (once a
/// second, and only with one loaded).
pub fn rows_stale() -> bool {
    let st = state();
    st.placed.is_some()
        && st
            .rows_at
            .map_or(true, |t| t.elapsed() >= std::time::Duration::from_secs(1))
}

/// What the tick's count found, kept for the HUD.
pub fn store_rows(rows: Option<Vec<(String, u32, u32)>>) {
    let mut st = state();
    st.rows = rows;
    st.rows_at = Some(std::time::Instant::now());
}

/// The HUD's lines from the rows the tick last kept: `(missing in total, lines)`.
pub fn rows_view() -> Option<(u32, Vec<String>)> {
    let st = state();
    st.rows.as_ref().map(|rows| hud_lines(rows, HUD_ROWS))
}

/// Whether Easy Place is on.
pub fn placing() -> bool {
    state().place
}

/// Whether the material list's HUD is on.
pub fn hud_shown() -> bool {
    state().hud
}

/// Whether a "this block is not in your hotbar" hint may go out for `name`
/// now (its last one was another block, or more than `HINT_EVERY` ago).
pub fn hint_due(name: &str) -> bool {
    let mut st = state();
    let due = st.hint.as_ref().is_none_or(|(last, at)| {
        last != name || at.elapsed() >= std::time::Duration::from_secs(HINT_EVERY)
    });
    if due {
        st.hint = Some((name.to_owned(), std::time::Instant::now()));
    }
    due
}

/// Reads and parses `path`, gzipped as a .litematic is, or plain NBT.
#[cfg(not(test))]
pub fn load_file(name: &str, path: &std::path::Path) -> Result<Schematic, String> {
    use std::io::Read;
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut plain = Vec::new();
        flate2::read::GzDecoder::new(&bytes[..])
            .take(512 * 1024 * 1024)
            .read_to_end(&mut plain)
            .map_err(|e| format!("cannot unzip {name}: {e}"))?;
        parse(name, &plain)
    } else {
        parse(name, &bytes)
    }
}

// ---------------------------------------------------------------------------
// Commands: /schem ...
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    List,
    Load(String),
    Here,
    Pos([i32; 3]),
    Shift([i32; 3]),
    Radius(i32),
    Materials,
    On,
    Off,
    Clear,
    /// `layer all|next|prev|<y>`
    Layer(String),
    /// `place on|off`
    Place(bool),
    /// `hud on|off`
    Hud(bool),
}

/// A `on`/`off` word, for the switches a command sets.
pub fn on_off(word: &str) -> Option<bool> {
    match word {
        "on" | "true" | "yes" => Some(true),
        "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn ints(words: &[&str]) -> Result<[i32; 3], String> {
    let [x, y, z] = words else {
        return Err("needs three numbers: x y z".into());
    };
    let n = |s: &str| s.parse::<i32>().map_err(|_| format!("'{s}' is not a whole number"));
    Ok([n(x)?, n(y)?, n(z)?])
}

/// `words` are what follows "schem".
pub fn parse_command(words: &[&str]) -> Result<Command, String> {
    let rest = if words.is_empty() { &[][..] } else { &words[1..] };
    match words.first().copied() {
        None | Some("help") => Ok(Command::Help),
        Some("list") => Ok(Command::List),
        Some("load") if !rest.is_empty() => Ok(Command::Load(rest.join(" "))),
        Some("load") => Err("load needs a name: /schem load <name>".into()),
        Some("here") => Ok(Command::Here),
        Some("pos") => ints(rest).map(Command::Pos),
        Some("move") => ints(rest).map(Command::Shift),
        Some("radius") => match rest {
            [n] => n
                .parse::<i32>()
                .map(|n| Command::Radius(n.clamp(MIN_RADIUS, MAX_RADIUS)))
                .map_err(|_| format!("'{n}' is not a whole number")),
            _ => Err(format!("radius needs one number, {MIN_RADIUS} to {MAX_RADIUS}")),
        },
        Some("materials" | "mats") => Ok(Command::Materials),
        Some("on") => Ok(Command::On),
        Some("off") => Ok(Command::Off),
        Some("clear" | "unload") => Ok(Command::Clear),
        Some("layer") => match rest {
            ["all"] => Ok(Command::Layer("all".into())),
            [word @ ("next" | "prev")] => Ok(Command::Layer((*word).into())),
            [word] => word
                .parse::<i32>()
                .map(|y| Command::Layer(y.to_string()))
                .map_err(|_| format!("'{word}' is not a Y, or all | next | prev")),
            _ => Err("layer needs all | next | prev | a Y".into()),
        },
        Some("place") => match rest {
            [word] => on_off(word)
                .map(Command::Place)
                .ok_or_else(|| format!("place needs on or off, not '{word}'")),
            _ => Err("place needs on or off".into()),
        },
        Some("hud") => match rest {
            [word] => on_off(word)
                .map(Command::Hud)
                .ok_or_else(|| format!("hud needs on or off, not '{word}'")),
            _ => Err("hud needs on or off".into()),
        },
        Some(other) => Err(format!("unknown /schem {other}. /schem lists them.")),
    }
}

pub const HELP: [&str; 9] = [
    "/schem list | load <name> | clear",
    "/schem here | pos <x y z> | move <x y z>: where the schematic sits",
    "/schem radius <4-48>: how far boxes are drawn",
    "/schem materials: blocks needed and still missing",
    "/schem on | off: show or hide the boxes (blue = missing, red = wrong block)",
    "/schem layer all | next | prev | <y>: one Y layer of it at a time",
    "/schem place on | off: Easy Place puts the schematic's blocks down for you",
    "  (it picks the block from your hotbar; a block it needs but the hotbar",
    "   lacks is named in chat)",
];

/// A file name that stays inside the schematics folder, without its extension.
pub fn safe_name(name: &str) -> Option<String> {
    let name = name.trim().trim_end_matches(".litematic");
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return None;
    }
    Some(name.to_owned())
}

/// The name without its `minecraft:` namespace.
pub fn short(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

/// (block name, wanted, missing) for each kind, the most missing first.
pub fn tally(
    schematic: &Schematic,
    origin: [i32; 3],
    mut world: impl FnMut([i32; 3]) -> Option<String>,
) -> Vec<(String, u32, u32)> {
    let mut rows: Vec<(u32, u32)> = vec![(0, 0); schematic.palette.len()];
    for b in &schematic.blocks {
        let at = [b.pos[0] + origin[0], b.pos[1] + origin[1], b.pos[2] + origin[2]];
        let wanted = &schematic.palette[usize::from(b.name)];
        let row = &mut rows[usize::from(b.name)];
        row.0 += 1;
        if status(world(at).as_deref(), wanted) != Status::Correct {
            row.1 += 1;
        }
    }
    let mut out: Vec<(String, u32, u32)> = schematic
        .palette
        .iter()
        .zip(rows)
        .map(|(n, (total, missing))| (short(n).to_owned(), total, missing))
        .collect();
    out.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.cmp(&a.1)).then(a.0.cmp(&b.0)));
    out
}

/// The folder the schematics are read from.
#[cfg(not(test))]
pub fn folder() -> std::path::PathBuf {
    std::env::current_dir().unwrap_or_default().join("schematics")
}

/// The names (without `.litematic`) of the files in `folder`, sorted.
#[cfg(not(test))]
pub fn names(folder: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.strip_suffix(".litematic").map(str::to_owned)
        })
        .collect();
    names.sort();
    names
}

/// The block under a camera at `position`.
pub fn feet(position: [f64; 3]) -> [i32; 3] {
    [position[0].floor() as i32, position[1].floor() as i32, position[2].floor() as i32]
}

/// The name after `current` in `names`, wrapping; the first when `current` is not there.
pub fn next_name(names: &[String], current: Option<&str>) -> Option<String> {
    let at = current.and_then(|c| names.iter().position(|n| n == c));
    let next = match at {
        Some(i) => (i + 1) % names.len().max(1),
        None => 0,
    };
    names.get(next).cloned()
}

/// Makes `schematic` the loaded one with its lowest corner at `at`; the line to tell the player.
pub fn install(schematic: Schematic, at: [i32; 3]) -> String {
    let message = format!(
        "Loaded {}: {} blocks, {}x{}x{}, placed at your feet.",
        schematic.name,
        schematic.blocks.len(),
        schematic.size[0],
        schematic.size[1],
        schematic.size[2]
    );
    let mut st = state();
    st.origin = [at[0] - schematic.min[0], at[1] - schematic.min[1], at[2] - schematic.min[2]];
    st.placed = Some(Placed::new(schematic));
    st.shown = true;
    st.layer = None;
    st.rows = None;
    st.rows_at = None;
    st.summary.clear();
    message
}

pub const RADII: [i32; 5] = [8, 16, 24, 32, 48];

/// The settings buttons, in the order `click` numbers them.
pub fn labels() -> Vec<String> {
    let st = state();
    let on = |v: bool| if v { "ON" } else { "OFF" };
    let loaded = st.placed.as_ref().map(|p| p.schematic.name.as_str());
    vec![
        format!("Boxes: {}", on(st.shown)),
        format!("Radius: {}", st.radius),
        format!("Schematic (tap = next file): {}", loaded.unwrap_or("none")),
        "Move schematic to my feet".to_owned(),
        if st.summary.is_empty() {
            "Check materials".to_owned()
        } else {
            format!("Check materials: {}", st.summary)
        },
        "Unload schematic".to_owned(),
        format!(
            "Easy place: {} (picks the block from the hotbar)",
            on(st.place)
        ),
        format!("Layer: {} (tap = up one)", layer_label(st.layer)),
        "Layer down".to_owned(),
        "Layer: all".to_owned(),
        format!("Material list: {}", on(st.hud)),
    ]
}

/// The radius after `radius` in `RADII`, wrapping.
pub fn next_radius(radius: i32) -> i32 {
    RADII.iter().copied().find(|r| *r > radius).unwrap_or(RADII[0])
}

/// One line for the settings page from `tally` rows.
pub fn summary(rows: &[(String, u32, u32)]) -> String {
    let missing: u32 = rows.iter().map(|r| r.2).sum();
    if missing == 0 {
        return "nothing missing".to_owned();
    }
    let top: Vec<String> = rows.iter().filter(|r| r.2 > 0).take(3).map(|r| format!("{} {}", r.2, r.0)).collect();
    format!("{missing} missing ({})", top.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        std::fs::read(format!("{}/fixture.nbt", std::env::var("LL_FIXTURE").unwrap())).unwrap()
    }

    #[test]
    fn commands_parse() {
        assert_eq!(parse_command(&[]), Ok(Command::Help));
        assert_eq!(parse_command(&["load", "my", "house"]), Ok(Command::Load("my house".into())));
        assert_eq!(parse_command(&["pos", "1", "-2", "3"]), Ok(Command::Pos([1, -2, 3])));
        assert_eq!(parse_command(&["radius", "999"]), Ok(Command::Radius(MAX_RADIUS)));
        assert!(parse_command(&["move", "1", "2"]).is_err());
        assert!(parse_command(&["load"]).is_err());
        assert!(parse_command(&["nope"]).is_err());
        assert_eq!(safe_name("a/b"), None);
        assert_eq!(safe_name("..x"), None);
        assert_eq!(safe_name("house.litematic"), Some("house".into()));
        assert_eq!(parse_command(&["layer", "all"]), Ok(Command::Layer("all".into())));
        assert_eq!(parse_command(&["layer", "next"]), Ok(Command::Layer("next".into())));
        assert_eq!(parse_command(&["layer", "-3"]), Ok(Command::Layer("-3".into())));
        assert!(parse_command(&["layer", "up"]).is_err());
        assert!(parse_command(&["layer"]).is_err());
        assert_eq!(parse_command(&["place", "on"]), Ok(Command::Place(true)));
        assert_eq!(parse_command(&["hud", "off"]), Ok(Command::Hud(false)));
        assert!(parse_command(&["place", "maybe"]).is_err());
    }

    #[test]
    fn settings_helpers() {
        let n = vec!["a".to_owned(), "b".to_owned()];
        assert_eq!(next_name(&n, None), Some("a".into()));
        assert_eq!(next_name(&n, Some("a")), Some("b".into()));
        assert_eq!(next_name(&n, Some("b")), Some("a".into()));
        assert_eq!(next_name(&[], None), None);
        assert_eq!(next_radius(16), 24);
        assert_eq!(next_radius(48), 8);
        assert_eq!(feet([1.5, -0.2, 3.0]), [1, -1, 3]);
        assert_eq!(labels().len(), 11);
        assert_eq!(summary(&[("stone".into(), 5, 0)]), "nothing missing");
        assert_eq!(summary(&[("stone".into(), 5, 3), ("dirt".into(), 2, 1)]), "4 missing (3 stone, 1 dirt)");
    }

    #[test]
    fn layers_step_and_wrap() {
        // Into the schematic from all: up starts at its bottom, down at its top.
        assert_eq!(layer_shift(10, 20, None, 1), Some(10));
        assert_eq!(layer_shift(10, 20, None, -1), Some(20));
        assert_eq!(layer_shift(10, 20, Some(12), 1), Some(13));
        assert_eq!(layer_shift(10, 20, Some(12), -3), Some(10));
        assert_eq!(layer_shift(10, 20, Some(20), 5), Some(20));
        assert_eq!(layer_shift(10, 20, Some(10), -5), Some(10));
        assert_eq!(layer_shift(10, 9, None, 1), None);
        assert_eq!(layer_label(None), "all");
        assert_eq!(layer_label(Some(64)), "y 64");
        assert_eq!(on_off("on"), Some(true));
        assert_eq!(on_off("off"), Some(false));
        assert_eq!(on_off("maybe"), None);
    }

    #[test]
    fn a_support_face_faces_the_spot() {
        // No solid neighbour: nothing.
        assert_eq!(support_face([0, 0, 0], |_| false), None);
        // The floor first: the block above a solid floor is placed on it.
        let (n, face, point) = support_face([0, 0, 0], |p| p == [0, -1, 0]).unwrap();
        assert_eq!(n, [0, -1, 0]);
        assert_eq!(face, [0, 1, 0]);
        assert_eq!(point, [0.5, 0.0, 0.5]);
        // A wall to the -x takes it when there is no floor.
        let (n, face, point) =
            support_face([0, 0, 0], |p| p == [-1, 0, 0]).unwrap();
        assert_eq!(n, [-1, 0, 0]);
        assert_eq!(face, [1, 0, 0]);
        assert_eq!(point, [0.0, 0.5, 0.5]);
        // The ceiling last.
        let (n, face, _) = support_face([0, 0, 0], |p| p == [0, 1, 0]).unwrap();
        assert_eq!(n, [0, 1, 0]);
        assert_eq!(face, [0, -1, 0]);
    }

    #[test]
    fn reach_is_a_sphere() {
        let eye = [0.0, 0.0, 0.0];
        assert!(in_reach(eye, [3.0, 3.0, 3.0], 6.0));
        assert!(!in_reach(eye, [4.0, 4.0, 4.0], 6.0));
        assert!(in_reach(eye, [4.4, 0.0, 0.0], 4.5));
        assert!(!in_reach(eye, [4.6, 0.0, 0.0], 4.5));
    }

    #[test]
    fn the_hud_lists_the_missing() {
        let (missing, lines) = hud_lines(&[], 8);
        assert_eq!(missing, 0);
        assert!(lines.is_empty());
        // In tally's order already: the most missing first.
        let rows = vec![
            ("stone".to_owned(), 100, 20),
            ("dirt".to_owned(), 4, 0),
            ("oak_log".to_owned(), 10, 10),
        ];
        let (missing, lines) = hud_lines(&rows, 8);
        assert_eq!(missing, 30);
        assert_eq!(lines, vec!["stone 20/100", "oak_log 10/10"]);
        // Only the most missing ones when the box is short.
        let (_, lines) = hud_lines(&rows, 1);
        assert_eq!(lines, vec!["stone 20/100"]);
    }

    #[test]
    fn statuses() {
        assert_eq!(status(None, "minecraft:stone"), Status::Correct);
        assert_eq!(status(Some("minecraft:stone"), "minecraft:stone"), Status::Correct);
        assert_eq!(status(Some("minecraft:air"), "minecraft:stone"), Status::Missing);
        assert_eq!(status(Some("minecraft:dirt"), "minecraft:stone"), Status::Wrong);
    }

    #[test]
    fn box_has_twelve_distinct_edges() {
        let edges = box_edges([1, 2, 3]);
        for (a, b) in edges {
            let differing = (0..3).filter(|i| (a[*i] - b[*i]).abs() > 0.5).count();
            assert_eq!(differing, 1);
        }
    }

    #[test]
    #[ignore = "needs LL_FIXTURE, a folder made by the maker script"]
    fn reads_a_litematic() {
        let s = parse("t", &fixture()).unwrap();
        // The fixture is written by tests/make_fixture.py: see expected.txt next to it.
        let expected = std::fs::read_to_string(format!("{}/expected.txt", std::env::var("LL_FIXTURE").unwrap())).unwrap();
        let mut want: Vec<(i32, i32, i32, String)> = expected
            .lines()
            .map(|l| {
                let p: Vec<&str> = l.split(' ').collect();
                (p[0].parse().unwrap(), p[1].parse().unwrap(), p[2].parse().unwrap(), p[3].to_owned())
            })
            .collect();
        let mut got: Vec<(i32, i32, i32, String)> = s
            .blocks
            .iter()
            .map(|b| (b.pos[0], b.pos[1], b.pos[2], s.palette[usize::from(b.name)].clone()))
            .collect();
        want.sort();
        got.sort();
        assert_eq!(got, want);
        assert!(!got.is_empty());
        let placed = Placed::new(s);
        let mut n = 0;
        placed.near([100, 0, 100], [101.0, 0.0, 101.0], 48, |_, at| {
            assert!(at[0] >= 100 - 20 && at[0] <= 100 + 40);
            n += 1;
        });
        assert_eq!(n, got.len());
        let mut near = 0;
        placed.near([100, 0, 100], [101.0, 0.0, 101.0], 1, |_, _| near += 1);
        assert!(near < n);
    }
}
