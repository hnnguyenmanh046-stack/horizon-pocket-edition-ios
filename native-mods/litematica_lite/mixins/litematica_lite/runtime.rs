// Litematica Lite: reads a .litematic schematic and previews its textured block models in the world.
// It only draws and chats; it never places or breaks a block.
// This file is both the mod's library (its tests) and the module the bundle adds.

use std::collections::HashMap;
use std::sync::Mutex;

/// The mod's id: its row in Options > Mods.
pub const ID: &str = "litematica_lite";
pub const NAME: &str = "Litematica Lite";
pub const VERSION: &str = "0.3.0";
pub const DESCRIPTION: &str =
    "Textured ghost blocks and build layers. Red = wrong block, orange = wrong orientation. /schem menu";

/// ARGB of a box for a block the schematic wants and the world lacks.
pub const MISSING: u32 = 0xCC3C_8CFF;
/// ARGB of a box where the world has a different block.
pub const WRONG: u32 = 0xCCFF_3C3C;

/// Most blocks a schematic may hold.
pub const MAX_BLOCKS: usize = 4_000_000;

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
    pub properties: Vec<Vec<(String, String)>>,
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
    let mut properties = Vec::new();
    let mut by_name = HashMap::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut min = [i32::MAX; 3];
    let mut max = [i32::MIN; 3];
    for (region_name, region) in regions {
        let at = |what: &str| format!("region '{region_name}': {what}");
        let pos = triple(region.get("Position")).ok_or_else(|| at("no Position"))?;
        let size = triple(region.get("Size")).ok_or_else(|| at("no Size"))?;
        if pos
            .iter()
            .chain(size.iter())
            .any(|x| x.unsigned_abs() > 64_000_000)
        {
            return Err(at("invalid extent"));
        }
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
        for (n, tag) in names.iter().zip(states) {
            if is_air(n) {
                ids.push(None);
                continue;
            }
            let mut props = Vec::new();
            if let Some(Nbt::Compound(values)) = tag.get("Properties") {
                for (key, value) in values {
                    if let Some(v) = value.str() {
                        props.push((key.clone(), v.to_owned()));
                    }
                }
            }
            props.sort();
            let key = ((*n).to_owned(), props.clone());
            let id = match by_name.get(&key) {
                Some(id) => *id,
                None => {
                    let id = u16::try_from(palette.len()).map_err(|_| at("too many kinds of block"))?;
                    palette.push((*n).to_owned());
                    properties.push(props);
                    by_name.insert(key, id);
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
    Ok(Schematic {
        name: name.to_owned(),
        palette,
        properties,
        blocks,
        min,
        size,
    })
}

/// A schematic placed in the world, with its blocks sorted into 16-wide columns so that
/// a frame only looks at the ones near the player.
pub struct Placed {
    pub schematic: Schematic,
    grid: HashMap<(i32, i32), Vec<u32>>,
    overview: std::cell::RefCell<Option<Overview>>,
}

impl Placed {
    pub fn new(schematic: Schematic) -> Placed {
        let mut grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, b) in schematic.blocks.iter().enumerate() {
            grid.entry((b.pos[0].div_euclid(16), b.pos[2].div_euclid(16)))
                .or_default()
                .push(i as u32);
        }
        Placed {
            schematic,
            grid,
            overview: Default::default(),
        }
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
                        each(
                            b,
                            [b.pos[0] + origin[0], b.pos[1] + origin[1], b.pos[2] + origin[2]],
                        );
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
    pub full: bool,
    pub through: bool,
    pub simplified: bool,
    pub shown: bool,
    pub mode: usize,
    pub alpha: u8,
    pub layer: Option<i32>,
    pub hints: bool,
    pub hint: String,
    /// What the last materials check found, for the settings page.
    pub summary: String,
}

pub static STATE: Mutex<State> = Mutex::new(State {
    placed: None,
    origin: [0; 3],
    radius: 16,
    full: true,
    simplified: false,
    through: false,
    shown: true,
    mode: 0,
    alpha: 45,
    layer: None,
    hints: true,
    hint: String::new(),
    summary: String::new(),
});

pub const MIN_RADIUS: i32 = 4;
pub const MAX_RADIUS: i32 = 48;

/// The lock, whatever happened to a thread that held it.
pub fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Reads and parses `path`, gzipped as a .litematic is, or plain NBT.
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
}

fn ints(words: &[&str]) -> Result<[i32; 3], String> {
    let [x, y, z] = words else {
        return Err("needs three numbers: x y z".into());
    };
    let n = |s: &str| {
        s.parse::<i32>()
            .ok()
            .filter(|x| x.unsigned_abs() <= 30_000_000)
            .ok_or_else(|| format!("Invalid coordinate: {s}"))
    };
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
        Some(other) => Err(format!("unknown /schem {other}. /schem lists them.")),
    }
}

pub const HELP: [&str; 10] = [
    "/schem through on/off | info",
    "/schem full: all layers, entire build | /schem near: local only",
    "/schem demo | menu | mode ghost/edges/boxes",
    "/schem opacity <10-90> | layer <world Y/all/up/down>",
    "/schem hud on/off: name and orientation under your crosshair",
    "/schem list | load <name> | clear",
    "/schem here | pos <x y z> | move <x y z>: where the schematic sits",
    "/schem radius <4-48>: preview distance",
    "/schem materials: blocks needed and still missing",
    "/schem on | off: show or hide the schematic",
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
    let mut merged = HashMap::new();
    for (n, (total, missing)) in schematic.palette.iter().zip(rows) {
        let counts = merged.entry(short(n)).or_insert((0u32, 0u32));
        counts.0 += total;
        counts.1 += missing;
    }
    let mut out: Vec<_> = merged
        .into_iter()
        .map(|(n, (t, m))| (n.to_owned(), t, m))
        .collect();
    out.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.cmp(&a.1)).then(a.0.cmp(&b.0)));
    out
}

/// The folder the schematics are read from.
pub fn folder() -> std::path::PathBuf {
    std::env::current_dir().unwrap_or_default().join("schematics")
}

/// The names (without `.litematic`) of the files in `folder`, sorted.
pub fn names(folder: &std::path::Path) -> Vec<String> {
    // Made here, so the player finds the folder to put files in.
    let _ = std::fs::create_dir_all(folder);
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
    [
        position[0].floor() as i32,
        position[1].floor() as i32,
        position[2].floor() as i32,
    ]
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
    st.origin = [
        at[0] - schematic.min[0],
        at[1] - schematic.min[1],
        at[2] - schematic.min[2],
    ];
    st.placed = Some(Placed::new(schematic));
    st.shown = true;
    st.full = true;
    st.simplified = false;
    st.mode = 0;
    st.summary.clear();
    st.layer = None;
    st.hint.clear();
    message
}

pub const RADII: [i32; 5] = [8, 16, 24, 32, 48];

/// The settings buttons, in the order `click` numbers them.
pub fn labels() -> Vec<String> {
    let st = state();
    let on = |v: bool| if v { "ON" } else { "OFF" };
    let loaded = st.placed.as_ref().map(|p| p.schematic.name.as_str());
    vec![
        format!("Schematic: {}", on(st.shown)),
        if st.full {
            "Range: Full (tap for local)".into()
        } else {
            format!("Radius: {}", st.radius)
        },
        format!("Schematic (tap = next file): {}", loaded.unwrap_or("none")),
        "Move schematic to my feet".to_owned(),
        if st.summary.is_empty() {
            "Check materials".to_owned()
        } else {
            format!("Check materials: {}", st.summary)
        },
        "Unload schematic".to_owned(),
        format!("Preview: {}", MODES[st.mode]),
        format!("Opacity: {}%", st.alpha),
        format!(
            "Layer Y: {}",
            st.layer.map_or_else(|| "All".into(), |y| y.to_string())
        ),
        "Layer +1".into(),
        "Layer -1".into(),
        format!("Target HUD: {}", on(st.hints)),
        "Show full build + all layers".into(),
        format!("Through terrain: {}", on(st.through)),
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
    let top: Vec<String> = rows
        .iter()
        .filter(|r| r.2 > 0)
        .take(3)
        .map(|r| format!("{} {}", r.2, r.0))
        .collect();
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
        assert_eq!(
            parse_command(&["load", "my", "house"]),
            Ok(Command::Load("my house".into()))
        );
        assert_eq!(
            parse_command(&["pos", "1", "-2", "3"]),
            Ok(Command::Pos([1, -2, 3]))
        );
        assert_eq!(parse_command(&["radius", "999"]), Ok(Command::Radius(MAX_RADIUS)));
        assert!(parse_command(&["move", "1", "2"]).is_err());
        assert!(parse_command(&["load"]).is_err());
        assert!(parse_command(&["nope"]).is_err());
        assert_eq!(safe_name("a/b"), None);
        assert_eq!(safe_name("..x"), None);
        assert_eq!(safe_name("house.litematic"), Some("house".into()));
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
        assert_eq!(labels().len(), 14);
        assert_eq!(summary(&[("stone".into(), 5, 0)]), "nothing missing");
        assert_eq!(
            summary(&[("stone".into(), 5, 3), ("dirt".into(), 2, 1)]),
            "4 missing (3 stone, 1 dirt)"
        );
    }

    #[test]
    fn statuses() {
        assert_eq!(status(None, "minecraft:stone"), Status::Correct);
        assert_eq!(
            status(Some("minecraft:stone"), "minecraft:stone"),
            Status::Correct
        );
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
        let expected =
            std::fs::read_to_string(format!("{}/expected.txt", std::env::var("LL_FIXTURE").unwrap()))
                .unwrap();
        let mut want: Vec<(i32, i32, i32, String)> = expected
            .lines()
            .map(|l| {
                let p: Vec<&str> = l.split(' ').collect();
                (
                    p[0].parse().unwrap(),
                    p[1].parse().unwrap(),
                    p[2].parse().unwrap(),
                    p[3].to_owned(),
                )
            })
            .collect();
        let mut got: Vec<(i32, i32, i32, String)> = s
            .blocks
            .iter()
            .map(|b| {
                (
                    b.pos[0],
                    b.pos[1],
                    b.pos[2],
                    s.palette[usize::from(b.name)].clone(),
                )
            })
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

pub const MODES: [&str; 3] = ["ghost", "edges", "boxes"];
pub const WRONG_AXIS: u32 = 0xFFFFAB26;
pub fn placement_key(s: &str) -> bool {
    matches!(
        s,
        "axis"
            | "facing"
            | "half"
            | "type"
            | "rotation"
            | "face"
            | "hinge"
            | "part"
            | "orientation"
            | "vertical_direction"
    )
}
pub fn layer_step(st: &mut State, step: i32) {
    let bottom = st
        .placed
        .as_ref()
        .map_or(st.origin[1], |p| st.origin[1] + p.schematic.min[1]);
    st.layer = Some(st.layer.map_or(bottom, |y| y.saturating_add(step)));
}
pub fn display(words: &[&str]) -> Option<String> {
    let mut st = state();
    Some(match words {
        ["full"] | ["radius", "all"] => {
            show_full(&mut st);
            "Full schematic, all layers".into()
        }
        ["through", v] if matches!(*v, "on" | "off") => {
            st.through = *v == "on";
            format!("Through terrain: {v}")
        }
        ["near"] => {
            st.full = false;
            format!("Local radius: {}", st.radius)
        }
        ["info"] => {
            let Some(p) = st.placed.as_ref() else {
                return Some("Load a schematic first".into());
            };
            let [x, y, z] = p.schematic.size;
            format!(
                "{x}x{y}x{z} | {} blocks | {} | {}",
                p.schematic.blocks.len(),
                if st.full { "Full" } else { "Local" },
                if st.simplified { "Overview LOD" } else { "Detail" }
            )
        }
        ["mode", name] => {
            let Some(i) = MODES.iter().position(|m| m == name) else {
                return Some("/schem mode ghost|edges|boxes".into());
            };
            st.mode = i;
            format!("Preview: {name}")
        }
        ["opacity", n] => {
            let Ok(v) = n.parse::<u8>() else {
                return Some("/schem opacity 10..90".into());
            };
            st.alpha = v.clamp(10, 90);
            format!("Opacity: {}%", st.alpha)
        }
        ["layer", arg] => {
            st.simplified = false;
            match *arg {
                "all" => st.layer = None,
                "up" => layer_step(&mut st, 1),
                "down" => layer_step(&mut st, -1),
                n => match n.parse::<i32>() {
                    Ok(y) => st.layer = Some(y),
                    Err(_) => return Some("/schem layer all|up|down|Y".into()),
                },
            };
            st.layer
                .map_or_else(|| "All layers".into(), |y| format!("Layer Y: {y}"))
        }
        ["hud", v] if matches!(*v, "on" | "off") => {
            st.hints = *v == "on";
            format!("Target HUD: {v}")
        }
        _ => return None,
    })
}
// Intersect the eye ray with a target cell, using absolute world coordinates.
pub fn ray_cell(eye: [f64; 3], dir: [f64; 3], at: [i32; 3]) -> Option<f64> {
    let (mut low, mut high) = (0.0_f64, 8.0_f64);
    for i in 0..3 {
        let a = f64::from(at[i]) - eye[i];
        let b = a + 1.;
        if dir[i].abs() < 1e-8 {
            if a > 0. || b < 0. {
                return None;
            }
            continue;
        }
        let (u, v) = (a / dir[i], b / dir[i]);
        low = low.max(u.min(v));
        high = high.min(u.max(v));
        if low > high {
            return None;
        }
    }
    (low > 0.).then_some(low)
}
// Boundary plane of a block-model face, if any. Leave interior geometry (slabs, stairs) intact.
pub fn boundary(pos: [[f32; 3]; 4]) -> Option<(usize, i32)> {
    for axis in 0..3 {
        for side in [0., 1.] {
            if pos.iter().all(|p| (p[axis] - side).abs() < 0.0001) {
                return Some((axis, if side == 0. { -1 } else { 1 }));
            }
        }
    }
    None
}
#[cfg(test)]
mod ghost_checks {
    use super::*;
    #[test]
    fn intersection() {
        assert_eq!(ray_cell([0.5; 3], [0., 0., 1.], [0, 0, 2]), Some(1.5));
        assert!(ray_cell([0.5; 3], [0., 0., 1.], [1, 0, 2]).is_none());
        assert!(ray_cell([0.5; 3], [0., 0., 1.], [0, 0, -2]).is_none());
    }
    #[test]
    fn slab_surface() {
        assert_eq!(
            boundary([[0., 0.5, 0.], [1., 0.5, 0.], [1., 0.5, 1.], [0., 0.5, 1.]]),
            None
        );
    }
    #[test]
    fn props() {
        assert!(placement_key("axis"));
        assert!(placement_key("facing"));
        assert!(!placement_key("powered"));
    }
}

/// Small original 5x3 doorway. Orient its long side across the player's view.
pub fn demo(yaw: f64, mut at: [i32; 3]) -> (Schematic, [i32; 3]) {
    let (sin, cos) = yaw.to_radians().sin_cos();
    let sideways = sin.abs() > cos.abs();
    let mut data = parse(
        "Demo",
        &[
            10, 0, 0, 3, 0, 7, 86, 101, 114, 115, 105, 111, 110, 0, 0, 0, 6, 3, 0, 20, 77, 105, 110, 101, 99,
            114, 97, 102, 116, 68, 97, 116, 97, 86, 101, 114, 115, 105, 111, 110, 0, 0, 14, 116, 10, 0, 8,
            77, 101, 116, 97, 100, 97, 116, 97, 8, 0, 4, 78, 97, 109, 101, 0, 10, 71, 104, 111, 115, 116, 32,
            100, 101, 109, 111, 8, 0, 6, 65, 117, 116, 104, 111, 114, 0, 12, 72, 111, 114, 105, 122, 111,
            110, 32, 100, 101, 109, 111, 10, 0, 13, 69, 110, 99, 108, 111, 115, 105, 110, 103, 83, 105, 122,
            101, 3, 0, 1, 120, 0, 0, 0, 5, 3, 0, 1, 121, 0, 0, 0, 3, 3, 0, 1, 122, 0, 0, 0, 1, 0, 3, 0, 11,
            82, 101, 103, 105, 111, 110, 67, 111, 117, 110, 116, 0, 0, 0, 1, 3, 0, 11, 84, 111, 116, 97, 108,
            86, 111, 108, 117, 109, 101, 0, 0, 0, 15, 3, 0, 11, 84, 111, 116, 97, 108, 66, 108, 111, 99, 107,
            115, 0, 0, 0, 12, 0, 10, 0, 7, 82, 101, 103, 105, 111, 110, 115, 10, 0, 4, 68, 101, 109, 111, 10,
            0, 8, 80, 111, 115, 105, 116, 105, 111, 110, 3, 0, 1, 120, 0, 0, 0, 0, 3, 0, 1, 121, 0, 0, 0, 0,
            3, 0, 1, 122, 0, 0, 0, 0, 0, 10, 0, 4, 83, 105, 122, 101, 3, 0, 1, 120, 0, 0, 0, 5, 3, 0, 1, 121,
            0, 0, 0, 3, 3, 0, 1, 122, 0, 0, 0, 1, 0, 9, 0, 17, 66, 108, 111, 99, 107, 83, 116, 97, 116, 101,
            80, 97, 108, 101, 116, 116, 101, 10, 0, 0, 0, 6, 8, 0, 4, 78, 97, 109, 101, 0, 13, 109, 105, 110,
            101, 99, 114, 97, 102, 116, 58, 97, 105, 114, 0, 8, 0, 4, 78, 97, 109, 101, 0, 17, 109, 105, 110,
            101, 99, 114, 97, 102, 116, 58, 111, 97, 107, 95, 108, 111, 103, 10, 0, 10, 80, 114, 111, 112,
            101, 114, 116, 105, 101, 115, 8, 0, 4, 97, 120, 105, 115, 0, 1, 121, 0, 0, 8, 0, 4, 78, 97, 109,
            101, 0, 15, 109, 105, 110, 101, 99, 114, 97, 102, 116, 58, 115, 116, 111, 110, 101, 0, 8, 0, 4,
            78, 97, 109, 101, 0, 17, 109, 105, 110, 101, 99, 114, 97, 102, 116, 58, 111, 97, 107, 95, 108,
            111, 103, 10, 0, 10, 80, 114, 111, 112, 101, 114, 116, 105, 101, 115, 8, 0, 4, 97, 120, 105, 115,
            0, 1, 120, 0, 0, 8, 0, 4, 78, 97, 109, 101, 0, 20, 109, 105, 110, 101, 99, 114, 97, 102, 116, 58,
            111, 97, 107, 95, 115, 116, 97, 105, 114, 115, 10, 0, 10, 80, 114, 111, 112, 101, 114, 116, 105,
            101, 115, 8, 0, 6, 102, 97, 99, 105, 110, 103, 0, 4, 101, 97, 115, 116, 8, 0, 4, 104, 97, 108,
            102, 0, 6, 98, 111, 116, 116, 111, 109, 8, 0, 5, 115, 104, 97, 112, 101, 0, 8, 115, 116, 114, 97,
            105, 103, 104, 116, 8, 0, 11, 119, 97, 116, 101, 114, 108, 111, 103, 103, 101, 100, 0, 5, 102,
            97, 108, 115, 101, 0, 0, 8, 0, 4, 78, 97, 109, 101, 0, 20, 109, 105, 110, 101, 99, 114, 97, 102,
            116, 58, 115, 116, 111, 110, 101, 95, 115, 108, 97, 98, 10, 0, 10, 80, 114, 111, 112, 101, 114,
            116, 105, 101, 115, 8, 0, 4, 116, 121, 112, 101, 0, 3, 116, 111, 112, 8, 0, 11, 119, 97, 116,
            101, 114, 108, 111, 103, 103, 101, 100, 0, 5, 102, 97, 108, 115, 101, 0, 0, 12, 0, 11, 66, 108,
            111, 99, 107, 83, 116, 97, 116, 101, 115, 0, 0, 0, 1, 0, 0, 13, 182, 200, 0, 155, 17, 9, 0, 8,
            69, 110, 116, 105, 116, 105, 101, 115, 10, 0, 0, 0, 0, 9, 0, 12, 84, 105, 108, 101, 69, 110, 116,
            105, 116, 105, 101, 115, 10, 0, 0, 0, 0, 9, 0, 17, 80, 101, 110, 100, 105, 110, 103, 66, 108,
            111, 99, 107, 84, 105, 99, 107, 115, 10, 0, 0, 0, 0, 9, 0, 17, 80, 101, 110, 100, 105, 110, 103,
            70, 108, 117, 105, 100, 84, 105, 99, 107, 115, 10, 0, 0, 0, 0, 0, 0, 0,
        ],
    )
    .expect("static demo NBT");
    if sideways {
        data.size.swap(0, 2);
        for block in &mut data.blocks {
            block.pos.swap(0, 2);
        }
        for (_, v) in data.properties.iter_mut().flatten() {
            match v.as_str() {
                "x" => *v = "z".into(),
                "east" => *v = "south".into(),
                _ => {}
            }
        }
    }
    at[0] += (-4. * sin).round() as i32 - data.size[0] / 2;
    at[2] += (4. * cos).round() as i32 - data.size[2] / 2;
    (data, at)
}

pub fn show_full(st: &mut State) {
    st.simplified = false;
    st.full = true;
    st.shown = true;
    st.layer = None;
    st.mode = 0;
}
// Cache one spatial overview per selected layer. Each occupied cell retains the
// real bounds of its contents (thin walls and roofs do not grow to fill a cube).
#[derive(Clone, Copy)]
pub struct Tile {
    pub lo: [i32; 3],
    pub hi: [i32; 3],
    pub sample: u32,
    pub count: u32,
}
struct Overview {
    layer: Option<i64>,
    step: i32,
    tiles: Vec<Tile>,
}
impl Placed {
    fn overview(&self, layer: Option<i64>) -> Overview {
        let blocks = &self.schematic.blocks;
        let mut step = if layer.is_some() { 1i32 } else { 2i32 };
        'size: loop {
            let mut map: HashMap<[i32; 3], Tile> = HashMap::new();
            for (idx, b) in blocks.iter().enumerate() {
                if layer.is_some_and(|y| y != i64::from(b.pos[1])) {
                    continue;
                }
                let key = std::array::from_fn(|a| (b.pos[a] - self.schematic.min[a]).div_euclid(step));
                let t = map.entry(key).or_insert(Tile {
                    lo: b.pos,
                    hi: b.pos,
                    sample: idx as u32,
                    count: 0,
                });
                if b.pos[1] > t.hi[1] {
                    t.sample = idx as u32;
                }
                t.count += 1;
                for a in 0..3 {
                    t.lo[a] = t.lo[a].min(b.pos[a]);
                    t.hi[a] = t.hi[a].max(b.pos[a]);
                }
                if map.len() > 8192 {
                    step *= 2;
                    continue 'size;
                }
            }
            return Overview {
                layer,
                step,
                tiles: map.into_values().collect(),
            };
        }
    }
    // Exact nearby models, one textured bounding solid per remaining occupied tile.
    pub fn overview_visit(
        &self,
        origin: [i32; 3],
        eye: [f64; 3],
        layer: Option<i32>,
        mut exact: impl FnMut(&Block, [i32; 3]),
        mut coarse: impl FnMut(Tile),
    ) {
        let y = layer.map(|v| i64::from(v) - i64::from(origin[1]));
        let mut cache = self.overview.borrow_mut();
        if cache.as_ref().is_none_or(|v| v.layer != y) {
            *cache = Some(self.overview(y));
        }
        let view = cache.as_ref().unwrap();
        let radius = 10;
        let center: [i32; 3] = std::array::from_fn(|a| eye[a].floor() as i32 - origin[a]);
        let detail = |p: [i32; 3]| {
            (0..3).all(|a| {
                let low =
                    (p[a] - self.schematic.min[a]).div_euclid(view.step) * view.step + self.schematic.min[a];
                low <= center[a] + radius && low + view.step > center[a] - radius
            })
        };
        let expand = view.step <= 16
            && view
                .tiles
                .iter()
                .filter(|t| detail(t.lo))
                .map(|t| t.count as usize)
                .sum::<usize>()
                < 12500;
        let close = |point: [i32; 3]| (0..3).all(|a| (point[a] - center[a]).abs() <= radius);
        for &tile in &view.tiles {
            if expand && detail(tile.lo) {
                continue;
            }
            if !expand && close(tile.lo) && close(tile.hi) {
                continue;
            }
            if tile.count == 1 {
                let b = &self.schematic.blocks[tile.sample as usize];
                exact(b, std::array::from_fn(|a| b.pos[a] + origin[a]));
            } else {
                coarse(tile);
            }
        }
        self.near(
            origin,
            eye,
            if expand { radius + view.step } else { radius },
            |b, at| {
                if (!expand || detail(b.pos)) && layer.is_none_or(|v| at[1] == v) {
                    exact(b, at);
                }
            },
        );
    }
}
