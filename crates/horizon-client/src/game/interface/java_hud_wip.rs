// game-module-cfg: feature = "java-world-view-wip"
//! Limited experimental Java HUD frame decoder and drawing path; real game/iOS unverified.
//! Fill, gradient, bounded literal styled text, present GUI-atlas sprites and nested scissors
//! with translation-only pose are accepted. Unsupported operations reject the entire frame.

use super::Game;
use horizon_client::hud::{HudBatch, rgba};
use serde_json::Value;

/// Private to the experimental integrated-server/client pair; not a general mod channel.
pub(super) const HUD_CHANNEL: &str = "hrzbikini:java_hud_wip";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HudSendResult { NotHud, Queued, Unavailable, Invalid, Uncertain }

const MAX_FRAME_BYTES: usize = 256 * 1024;
const MAX_OPS: usize = 2048;
const MAX_TEXT_BYTES: usize = 4096;
const MAX_SCISSOR_DEPTH: usize = 16;
const MAX_COORD: f64 = 32768.0;

#[derive(Debug, PartialEq)]
enum Op {
    Fill { rect: [f32; 4], color: u32 },
    Gradient { rect: [f32; 4], top: u32, bottom: u32 },
    Sprite { rect: [f32; 4], name: String, uv: [f32; 4], color: u32 },
    Text { x: f32, y: f32, text: String, color: u32, shadow: bool },
    StyledText { x: f32, y: f32, component: Value, color: u32, shadow: bool },
    Scissor { rect: [f32; 4] },
    Unscissor,
}

/// Parsed before drawing, so rejection cannot leave a partially rendered frame.
pub(super) struct JavaHudFrame { ops: Vec<Op> }

fn coord(value: Option<&Value>) -> Result<f32, &'static str> {
    let n = value.and_then(Value::as_f64).ok_or("missing coordinate")?;
    if !n.is_finite() || n.abs() > MAX_COORD { return Err("coordinate out of range"); }
    Ok(n as f32)
}

fn color(value: Option<&Value>, default: i64) -> Result<u32, &'static str> {
    let n = match value { Some(v) => v.as_i64().ok_or("invalid color")?, None => default };
    if !(i64::from(i32::MIN)..=i64::from(u32::MAX)).contains(&n) { return Err("invalid color"); }
    let c = n as u32;
    Ok(rgba((c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8))
}

/// Java's GUI sprite identifier maps to the native atlas's texture key. Missing
/// sprites are rejected later against the actual client atlas, never silently hidden.
fn sprite_name(value: Option<&Value>) -> Result<String, &'static str> {
    let id = value.and_then(Value::as_str).ok_or("missing sprite identifier")?;
    if id.is_empty() || id.len() > 256 { return Err("invalid sprite identifier"); }
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    let allowed = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.');
    if namespace.is_empty() || !namespace.bytes().all(allowed) || path.is_empty()
        || !path.bytes().all(|b| allowed(b) || b == b'/')
        || path.split('/').any(|part| part.is_empty() || part == "." || part == "..")
    { return Err("invalid sprite identifier"); }
    if namespace == "minecraft" { Ok(format!("gui/sprites/{path}")) }
    else { Ok(format!("{namespace}:gui/sprites/{path}")) }
}

/// Atlas source definitions can map a sprite to a different texture path. The
/// Java capture supplies that resolved resource, so prefer it over the fallback.
fn sprite_texture(value: &Value) -> Result<String, &'static str> {
    let _ = sprite_name(Some(value))?; // validate the full identifier first
    let id = value.as_str().ok_or("invalid sprite texture")?;
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    let path = path.strip_prefix("textures/").and_then(|p| p.strip_suffix(".png"))
        .filter(|p| !p.is_empty()).ok_or("invalid sprite texture")?;
    if namespace == "minecraft" { Ok(path.to_owned()) } else { Ok(format!("{namespace}:{path}")) }
}

fn sprite_uv(op: &Value) -> Result<[f32; 4], &'static str> {
    let fields = ["u0", "v0", "u1", "v1"];
    if fields.iter().all(|key| op.get(*key).is_none()) { return Ok([0.0, 0.0, 1.0, 1.0]); }
    let mut uv = [0.0; 4];
    for (i, key) in fields.iter().enumerate() {
        let n = op.get(*key).and_then(Value::as_f64).ok_or("incomplete sprite UV")?;
        if !n.is_finite() || !(0.0..=1.0).contains(&n) { return Err("invalid sprite UV"); }
        uv[i] = n as f32;
    }
    // Reversed UV bounds intentionally flip the image; both endpoints still
    // stay within the atlas region, so clipping remains safe.
    Ok(uv)
}

fn sprite_color(op: &Value) -> Result<u32, &'static str> {
    let color = color(op.get("color"), -1)?;
    let alpha = match op.get("alpha") {
        None => 1.0,
        Some(value) => value.as_f64().filter(|a| a.is_finite() && (0.0..=1.0).contains(a))
            .ok_or("invalid sprite alpha")?,
    };
    let a = (f64::from(color >> 24) * alpha).round() as u32;
    Ok((color & 0x00ff_ffff) | (a << 24))
}

/// HorizonGraphics already resolved translations to literal runs. Accept only the
/// component subset this renderer understands; never discard unsupported interactions.
fn styled_component(json: &str) -> Result<Value, &'static str> {
    if json.len() > MAX_TEXT_BYTES { return Err("HUD component too long"); }
    let root: Value = serde_json::from_str(json).map_err(|_| "invalid HUD component JSON")?;
    let mut pending = vec![(&root, 0usize)];
    let mut visited = 0usize;
    while let Some((value, depth)) = pending.pop() {
        visited += 1;
        if depth > 16 || visited > 512 { return Err("HUD component too complex"); }
        match value {
            Value::String(_) => {}
            Value::Array(items) => {
                if items.is_empty() { return Err("empty HUD component array"); }
                pending.extend(items.iter().map(|item| (item, depth + 1)));
            }
            Value::Object(fields) => {
                if !fields.get("text").is_some_and(Value::is_string) { return Err("unsupported HUD component"); }
                for (key, value) in fields {
                    match key.as_str() {
                        "text" => {},
                        "extra" => {
                            let children = value.as_array().ok_or("invalid HUD component children")?;
                            pending.extend(children.iter().map(|child| (child, depth + 1)));
                        }
                        "bold" | "italic" | "underlined" | "strikethrough" | "obfuscated" => {
                            if !value.is_boolean() { return Err("invalid HUD component style"); }
                        }
                        "color" => {
                            let color = value.as_str().ok_or("invalid HUD component color")?;
                            let named = matches!(color, "black" | "dark_blue" | "dark_green" | "dark_aqua" | "dark_red" | "dark_purple" | "gold" | "gray" | "dark_gray" | "blue" | "green" | "aqua" | "red" | "light_purple" | "yellow" | "white");
                            let rgb = color.strip_prefix('#').is_some_and(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()));
                            if !named && !rgb { return Err("unsupported HUD component color"); }
                        }
                        "font" => if value.as_str() != Some("minecraft:default") { return Err("unsupported HUD font"); },
                        _ => return Err("unsupported HUD component property"),
                    }
                }
            }
            _ => return Err("unsupported HUD component"),
        }
    }
    Ok(root)
}

fn translation(op: &Value) -> Result<(f32, f32), &'static str> {
    let Some(pose) = op.get("pose") else { return Ok((0.0, 0.0)); };
    let p = pose.as_array().ok_or("invalid pose")?;
    if p.len() != 6 || p[..4].iter().map(Value::as_f64).ne([Some(1.0), Some(0.0), Some(0.0), Some(1.0)]) {
        return Err("unsupported HUD transform");
    }
    Ok((coord(p.get(4))?, coord(p.get(5))?))
}

fn offset(value: Option<&Value>, delta: f32) -> Result<f32, &'static str> {
    let n = coord(value)? + delta;
    if !n.is_finite() || f64::from(n).abs() > MAX_COORD { return Err("coordinate out of range"); }
    Ok(n)
}

fn rectangle(op: &Value, dx: f32, dy: f32) -> Result<[f32; 4], &'static str> {
    let x0 = offset(op.get("x0"), dx)?;
    let y0 = offset(op.get("y0"), dy)?;
    let x1 = offset(op.get("x1"), dx)?;
    let y1 = offset(op.get("y1"), dy)?;
    if x1 < x0 || y1 < y0 { return Err("inverted rectangle"); }
    Ok([x0, y0, x1 - x0, y1 - y0])
}

/// One hand as Java's client holds it. `swing` is vanilla's `getAttackAnim` (0 at rest, 1
/// through a punch); `using` says the item is being used and `use_ticks` how long it has run.
/// Everything is bounded at parse: a mod that sends a wild number cannot move the renderer far.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct JavaHand {
    pub item: Option<String>,
    pub count: i32,
    pub swing: f32,
    pub using: bool,
    pub use_ticks: i32,
    /// `mainHandHeight`/`oldMainHandHeight`: where the arm is in its raise-and-drop, the same
    /// 0..1 scale Horizon's own `HandHeights` uses, so the two interpolate identically. None when
    /// the bridge sent no render state (no frame extracted yet) - then Horizon keeps its own.
    pub height: Option<f32>,
    pub old_height: Option<f32>,
    /// The displayed stack's swap animation scale: 1 for most items, less for a spear.
    pub swap_scale: Option<f32>,
    /// `getUseDuration` for this hand's use, when the bridge extracted a render state.
    /// `None` keeps Horizon's own duration. A mod that stretches a use (a longer
    /// draw, a slower eat) shows up here before anywhere else.
    pub use_duration: Option<i32>,
    /// `CrossbowItem.getChargeDuration`: how long this crossbow takes to charge.
    pub charge: Option<i32>,
    /// `useItemRemainingTicks`: ticks left in this use, or -1 when not using.
    pub remaining: Option<i32>,
}

/// Both of the player's hands, as one message. `uuid` is checked against the client's own local
/// player, so a hand for another player can never drive this window's first-person view.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct JavaHandPose {
    pub uuid: String,
    pub main: JavaHand,
    pub off: JavaHand,
    /// Which hand swung (`attackHand == OFF_HAND`): a mod that swings the off hand shows it there.
    pub attack_left: bool,
    /// `isScoping`: the item is being aimed through.
    pub scoping: bool,
    /// `LocalPlayer.xBob`/`yBob` and the view rotations they lag behind, as extracted by
    /// `FirstPersonHandsAndItemsRenderState`. Both bobs are interpolated by Java already;
    /// `None` (no render state extracted) keeps Horizon's own sway.
    pub bob_x: Option<f32>,
    pub bob_y: Option<f32>,
    pub view_x_rot: Option<f32>,
    pub view_y_rot: Option<f32>,
}

const MAX_HAND_ITEM_BYTES: usize = 512;

fn hand_number(op: &Value, key: &str, low: f64, high: f64) -> Result<f64, &'static str> {
    match op.get(key) {
        None => Ok(0.0),
        Some(value) => value
            .as_f64()
            .filter(|number| number.is_finite() && (low..=high).contains(number))
            .ok_or("hand value out of range"),
    }
}

/// One hand object: `{ item, count, swing, using, useTicks }`. An absent hand object is an empty
/// hand rather than an error, because the message is sent whenever it changes and the off hand is
/// usually nothing at all.
/// An optional animation number: absent means the bridge had no render state for it, which is
/// different from a zero of it. Out of range is an error, not a clamp: a wild value must not move
/// the renderer far, and silently reading it as 0 would drop the hand to the floor instead.
fn hand_optional(op: &Value, key: &str, low: f64, high: f64) -> Result<Option<f32>, &'static str> {
    match op.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_f64()
            .filter(|number| number.is_finite() && (low..=high).contains(number))
            .map_or(Err("hand value out of range"), |number| Ok(Some(number as f32))),
    }
}

fn parse_hand(value: Option<&Value>) -> Result<JavaHand, &'static str> {
    let Some(op) = value else {
        return Ok(JavaHand {
            item: None, count: 0, swing: 0.0, using: false, use_ticks: 0,
            height: None, old_height: None, swap_scale: None,
            use_duration: None, charge: None, remaining: None,
        });
    };
    let item = match op.get("item") {
        None | Some(Value::Null) => None,
        Some(Value::String(name)) if !name.is_empty() && name.len() <= MAX_HAND_ITEM_BYTES => {
            if name.chars().all(|c| c.is_ascii_graphic()) { Some(name.clone()) } else { return Err("hand item id is not printable") }
        }
        Some(_) => return Err("hand item id must be a string"),
    };
    let count = hand_number(op, "count", 0.0, 997.0)? as i32;
    let swing = hand_number(op, "swing", -1.0, 2.0)? as f32;
    let use_ticks = hand_number(op, "useTicks", 0.0, 1.0e7)? as i32;
    Ok(JavaHand {
        item, count, swing,
        using: op.get("using").and_then(Value::as_bool).unwrap_or(false),
        use_ticks,
        height: hand_optional(op, "height", -4.0, 4.0)?,
        old_height: hand_optional(op, "oldHeight", -4.0, 4.0)?,
        swap_scale: hand_optional(op, "swapScale", 0.0, 16.0)?,
        use_duration: hand_optional(op, "useDuration", 0.0, 1.0e7)?.map(|n| n as i32),
        charge: hand_optional(op, "charge", 0.0, 1.0e7)?.map(|n| n as i32),
        remaining: hand_optional(op, "remaining", -1.0, 1.0e7)?.map(|n| n as i32),
    })
}

impl JavaHandPose {
    /// `{"uuid": "...", "main": {...}, "off": {...}}`, the shape HorizonClient.sendHand writes.
    pub(super) fn parse(json: &str) -> Result<Self, &'static str> {
        if json.len() > 16 * 1024 { return Err("hand pose too large"); }
        let root: Value = serde_json::from_str(json).map_err(|_| "invalid hand JSON")?;
        let uuid = root.get("uuid").and_then(Value::as_str).ok_or("hand pose needs a uuid")?;
        if !horizon_jvm::events::screen_commands::valid_uuid(uuid) { return Err("hand pose uuid is not canonical"); }
        Ok(Self {
            uuid: uuid.to_owned(),
            main: parse_hand(root.get("main"))?,
            off: parse_hand(root.get("off"))?,
            // A garbled `using` only means "no use animation", so it reads as false; a garbled
            // attackHand would move the arm to the wrong hand, so it is refused outright.
            attack_left: match root.get("attackHand") {
                None | Some(Value::Null) => false,
                Some(Value::String(hand)) if hand == "off" => true,
                Some(Value::String(hand)) if hand == "main" => false,
                Some(_) => return Err("hand attack hand is not a hand"),
            },
            scoping: root.get("scoping").and_then(Value::as_bool).unwrap_or(false),
            // The sway inputs: degrees, yaw unwrapped as vanilla keeps it, so the bound is wide.
            // Absent (no render state) stays None and Horizon keeps its own sway.
            bob_x: hand_optional(&root, "bobX", -1.0e6, 1.0e6)?,
            bob_y: hand_optional(&root, "bobY", -1.0e6, 1.0e6)?,
            view_x_rot: hand_optional(&root, "viewXRot", -1.0e6, 1.0e6)?,
            view_y_rot: hand_optional(&root, "viewYRot", -1.0e6, 1.0e6)?,
        })
    }
}

impl JavaHudFrame {
    pub(super) fn parse(json: &str) -> Result<Self, &'static str> {
        if json.len() > MAX_FRAME_BYTES { return Err("HUD frame too large"); }
        let root: Value = serde_json::from_str(json).map_err(|_| "invalid HUD JSON")?;
        let input = root.as_array().ok_or("HUD frame must be an array")?;
        if input.len() > MAX_OPS { return Err("too many HUD operations"); }
        let mut ops = Vec::with_capacity(input.len());
        let mut scissor_depth = 0usize;
        for op in input {
            let (dx, dy) = translation(op)?;
            let parsed = match op.get("op").and_then(Value::as_str) {
                Some("fill") => Op::Fill { rect: rectangle(op, dx, dy)?, color: color(op.get("color"), 0)? },
                Some("gradient") => Op::Gradient {
                    rect: rectangle(op, dx, dy)?, top: color(op.get("top"), 0)?, bottom: color(op.get("bottom"), 0)?,
                },
                Some("sprite") => {
                    let fallback = sprite_name(op.get("sprite"))?;
                    let name = match op.get("texture") {
                        Some(texture) => sprite_texture(texture)?,
                        None => fallback,
                    };
                    Op::Sprite { rect: rectangle(op, dx, dy)?, name, uv: sprite_uv(op)?, color: sprite_color(op)? }
                }
                Some("blit") => {
                    let name = sprite_texture(op.get("texture").ok_or("missing blit texture")?)?;
                    if ["u0", "v0", "u1", "v1"].iter().any(|key| op.get(*key).is_none()) {
                        return Err("incomplete blit UV");
                    }
                    Op::Sprite { rect: rectangle(op, dx, dy)?, name, uv: sprite_uv(op)?, color: sprite_color(op)? }
                }
                Some("text") => {
                    let x = offset(op.get("x"), dx)?;
                    let y = offset(op.get("y"), dy)?;
                    let color = color(op.get("color"), -1)?;
                    let shadow = match op.get("shadow") { Some(v) => v.as_bool().ok_or("invalid shadow")?, None => false };
                    match (op.get("text"), op.get("json")) {
                        (Some(Value::String(text)), None) if text.len() <= MAX_TEXT_BYTES =>
                            Op::Text { x, y, text: text.clone(), color, shadow },
                        (None, Some(Value::String(json))) =>
                            Op::StyledText { x, y, component: styled_component(json)?, color, shadow },
                        _ => return Err("unsupported HUD text"),
                    }
                }
                Some("scissor") => {
                    if scissor_depth >= MAX_SCISSOR_DEPTH { return Err("too many nested scissors"); }
                    scissor_depth += 1;
                    Op::Scissor { rect: rectangle(op, dx, dy)? }
                }
                Some("unscissor") => {
                    if scissor_depth == 0 { return Err("unmatched unscissor"); }
                    scissor_depth -= 1;
                    Op::Unscissor
                }
                _ => return Err("unsupported HUD operation"),
            };
            ops.push(parsed);
        }
        if scissor_depth != 0 { return Err("unclosed scissor"); }
        Ok(Self { ops })
    }

    fn validate_sprites(&self, exists: impl Fn(&str) -> bool) -> Result<(), &'static str> {
        for op in &self.ops {
            if let Op::Sprite { name, .. } = op {
                if !exists(name) { return Err("Java GUI sprite is not in the client atlas"); }
            }
        }
        Ok(())
    }
}

impl Game<'_> {
    /// Replace this client's HUD only after the entire frame validates. A bad frame leaves
    /// the previous one in place; the game clears it when the world is retired.
    pub(super) fn accept_java_hud_frame(&mut self, json: &str) -> Result<(), &'static str> {
        // Reject at the state-mutation boundary too: future callers must not be able
        // to retain a frame while the experimental live bridge is disabled.
        if !horizon_jvm::events::live_enabled() { return Err("Java live bridge is disabled"); }
        let frame = JavaHudFrame::parse(json)?;
        frame.validate_sprites(|name| self.gui.atlas.sprites.contains_key(name))?;
        self.java_hud_frame = Some(frame);
        Ok(())
    }

    /// Draw an already-validated frame through the game's ordinary HUD batch/atlas.
    /// This does not fetch frames, handle textures or input, or connect iOS GPU surfaces.
    pub(super) fn draw_java_hud_frame(&self, batch: &mut HudBatch, frame: &JavaHudFrame) {
        let atlas = &self.gui.atlas;
        let mut clips: Vec<[f32; 4]> = Vec::new();
        for op in &frame.ops {
            // Each supported drawing op emits quads; clip it once against the effective
            // intersection. Do not clip an already-clipped batch a second time.
            match op {
                Op::Scissor { rect: [x, y, w, h] } => {
                    let mut bounds = [*x, *y, *x + *w, *y + *h];
                    if let Some(parent) = clips.last() {
                        bounds = [bounds[0].max(parent[0]), bounds[1].max(parent[1]),
                                  bounds[2].min(parent[2]), bounds[3].min(parent[3])];
                    }
                    clips.push(bounds);
                    continue;
                }
                Op::Unscissor => { clips.pop(); continue; }
                _ => {}
            }
            let mark = batch.vertices.len();
            let blends = batch.blends.len();
            match op {
                Op::Fill { rect: [x, y, w, h], color } => batch.fill(atlas, *x, *y, *w, *h, *color),
                Op::Gradient { rect: [x, y, w, h], top, bottom } => batch.fill_gradient(atlas, (*x, *y, *w, *h), *top, *bottom),
                Op::Sprite { rect: [x, y, w, h], name, uv, color } => {
                    if let Some(mut region) = atlas.sprites.get(name).copied() {
                        let (u0, v0, du, dv) = (region.u0, region.v0, region.u1 - region.u0, region.v1 - region.v0);
                        region.u0 = u0 + du * uv[0]; region.v0 = v0 + dv * uv[1];
                        region.u1 = u0 + du * uv[2]; region.v1 = v0 + dv * uv[3];
                        batch.rect_uv(*x, *y, *w, *h, region, *color);
                    }
                }
                Op::Text { x, y, text, color, shadow } => { batch.text(atlas, text, *x, *y, *color, *shadow); }
                Op::StyledText { x, y, component, color, shadow } => {
                    let text = horizon_client::packs::component(component);
                    batch.text_styled(atlas, &text, *x, *y, *color, *shadow);
                }
                Op::Scissor { .. } | Op::Unscissor => unreachable!(),
            }
            if let Some([x0, y0, x1, y1]) = clips.last().copied() {
                let rect = [x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)];
                if !batch.clip_since_checked(mark, rect) {
                    // Reject the op's geometry rather than draw it outside its scissor.
                    batch.vertices.truncate(mark);
                    batch.blends.truncate(blends);
                }
            }
        }
    }
}

/// The client side of a Java mod screen: the open state, the last frame the bridge drew and
/// the input queued for it. The session is keyed to this world's epoch and the local player,
/// both read from the client's own state: nothing on the wire chooses them. Frames arrive on a
/// private channel inside an integrated world, exactly as the HUD channel's do.
impl Game<'_> {
    /// The epoch and canonical UUID a screen session belongs to: None while there is no
    /// native world epoch or no usable local identity to bind input and frames to.
    fn java_screen_identity(&self) -> Option<(u64, String)> {
        let epoch = self.native_lifecycle.epoch()?.get();
        let owner = horizon_protocol::crypto::uuid_string(self.own_uuid());
        if !horizon_jvm::events::screen_commands::valid_uuid(&owner) { return None; }
        Some((epoch, owner))
    }

    /// The GUI size to report to the bridge's client: the same logical size the game draws its
    /// interface in (`gui_size`), which is also the space `self.cursor` is kept in, so a click
    /// and the screen's layout agree. Java lays a mod's screen out in these units.
    pub(super) fn java_screen_gui_size(&self) -> Option<(u32, u32)> {
        let (width, height) = self.gui_size();
        if !width.is_finite() || !height.is_finite() { return None; }
        let (w, h) = (width.round() as i64, height.round() as i64);
        (w > 0 && h > 0 && w <= 16_384 && h <= 16_384).then_some((w as u32, h as u32))
    }

    /// Tell the bridge this client's GUI size, so a mod's screen lays out where the player
    /// can actually click it. Queued like any other input: the tick driver sends it.
    pub(super) fn java_screen_send_size(&mut self) -> Result<(), &'static str> {
        let Some((width, height)) = self.java_screen_gui_size() else {
            return Err("no drawing window size yet");
        };
        self.java_screen_input(&horizon_jvm::events::screen_commands::ScreenCommand::Size { width, height })
    }

    /// Apply the bridge's open/close notice. A close drops the session whole, so neither a
    /// frame nor a queued click from the screen that was open can outlive it.
    pub(super) fn java_screen_state(&mut self, open: bool) -> Result<(), &'static str> {
        if !horizon_jvm::events::live_enabled() { return Err("Java live bridge is disabled"); }
        let Some((epoch, owner)) = self.java_screen_identity() else {
            self.java_screen_retire();
            return Err("no native world session for a Java screen");
        };
        if !open {
            self.java_screen_retire();
            return Ok(());
        }
        // A screen the client cannot size is a screen whose clicks go nowhere, so it is
        // refused rather than half-opened.
        let size = self.java_screen_gui_size().ok_or("no drawing window size yet")?;
        let stale = self.java_screen.as_ref()
            .is_some_and(|session| session.epoch() != epoch || session.owner() != owner);
        if stale { self.java_screen_retire(); }
        if self.java_screen.is_none() {
            let mut session = horizon_jvm::events::screen_session::ScreenSession::new(epoch, &owner)?;
            session.open()?;
            Self::queue_size(&mut session, size)?;
            self.java_screen = Some(session);
            return Ok(());
        }
        let result = {
            let session = self.java_screen.as_mut().expect("a session exists here");
            session.open().and_then(|()| Self::queue_size(session, size))
        };
        if result.is_err() { self.java_screen_retire(); }
        result
    }

    /// The size message that opens a screen's input: queued like any other input, so the
    /// tick driver sends it in order ahead of any click.
    fn queue_size(
        session: &mut horizon_jvm::events::screen_session::ScreenSession<JavaHudFrame>,
        (width, height): (u32, u32),
    ) -> Result<(), &'static str> {
        session.queue_input(&horizon_jvm::events::screen_commands::ScreenCommand::Size { width, height })
    }

    /// Replace the drawn screen frame only after the whole frame validates against this
    /// client's GUI atlas. A rejected frame clears the screen and stops its input, so a
    /// player cannot keep clicking UI the game can no longer draw.
    pub(super) fn accept_java_screen_frame(&mut self, json: &str) -> Result<(), &'static str> {
        if !horizon_jvm::events::live_enabled() { return Err("Java live bridge is disabled"); }
        let Some((epoch, owner)) = self.java_screen_identity() else { return Err("no native world session") };
        let same = self.java_screen.as_ref()
            .is_some_and(|session| session.epoch() == epoch && session.owner() == owner);
        if !same {
            self.java_screen_retire();
            return Err("Java screen session changed");
        }
        let atlas = &self.gui.atlas;
        let session = self.java_screen.as_mut().expect("the same session matched above");
        session.set_frame(json, |json| {
            let frame = JavaHudFrame::parse(json)?;
            frame.validate_sprites(|name| atlas.sprites.contains_key(name))?;
            Ok(frame)
        })
    }

    /// Ask Java to open one mod's own settings screen - Punchy's, Mod Menu's own list, any mod
    /// that registers a Mod Menu config factory. This is the one command the client sends
    /// *without* a screen being open: it opens the local session with this client's GUI size,
    /// queues the request, and Java answers with `clientScreen(true)` and a frame on the way back.
    /// An unknown or malformed mod id is refused by the command's own validation, before anything
    /// reaches JNI.
    pub(super) fn java_request_mod_config(&mut self, mod_id: &str) -> Result<(), &'static str> {
        use horizon_jvm::events::screen_commands::ScreenCommand;
        if !horizon_jvm::events::live_enabled() { return Err("Java live bridge is disabled"); }
        if self.java_screen.is_none() { self.java_screen_state(true)?; }
        self.java_screen_input(&ScreenCommand::ModConfig { mod_id })
    }

    /// Ask Java to open its Mods page (the pause menu's Mods button): the same
    /// session opening as [`Self::java_request_mod_config`], for the page itself
    /// (every mod with a settings screen, as buttons).
    pub(super) fn java_request_mods_page(&mut self) -> Result<(), &'static str> {
        use horizon_jvm::events::screen_commands::ScreenCommand;
        if !horizon_jvm::events::live_enabled() { return Err("Java live bridge is disabled"); }
        if self.java_screen.is_none() { self.java_screen_state(true)?; }
        self.java_screen_input(&ScreenCommand::ModsPage)
    }

    /// The screen frame to draw now: only while live, open and fully supported.
    pub(super) fn java_screen_frame(&self) -> Option<&JavaHudFrame> {
        if !horizon_jvm::events::live_enabled() { return None; }
        self.java_screen.as_ref().and_then(|session| session.frame())
    }

    /// True while a Java mod screen is open: its taps must not also act as world clicks.
    pub(super) fn java_screen_takes_input(&self) -> bool {
        horizon_jvm::events::live_enabled()
            && self.java_screen.as_ref().is_some_and(|session| session.is_open())
    }

    /// Queue one validated input for the open screen, refusing rather than silently dropping
    /// it. The tick driver dispatches one item at a time and owns what Java returns.
    pub(super) fn java_screen_input(
        &mut self,
        command: &horizon_jvm::events::screen_commands::ScreenCommand<'_>,
    ) -> Result<(), &'static str> {
        if !horizon_jvm::events::live_enabled() { return Err("Java live bridge is disabled"); }
        let Some(session) = self.java_screen.as_mut() else { return Err("no open Java mod screen") };
        session.queue_input(command)
    }

    /// Route one pointer event to the open screen. A refused command is never dropped in
    /// silence: the player clicked and nothing received it, which the log says plainly. Moves
    /// come constantly and change nothing on their own, so they only leave a debug line.
    ///
    /// A move while the screen holds a button goes as a drag instead: vanilla's `Slider` follows
    /// `mouseDragged`, so a drag-less client shows Punchy's and Mod Menu's sliders but lets the
    /// pointer slide off them.
    pub(super) fn java_screen_pointer(
        &mut self,
        command: &horizon_jvm::events::screen_commands::ScreenCommand<'_>,
    ) {
        use horizon_jvm::events::screen_commands::ScreenCommand;
        // A move while the screen holds a button goes as a drag, measured from where the pointer
        // last was. Only a press the screen actually took can start that: a refused click leaves
        // no held button, or the moves that follow would turn into drags of a screen that never
        // saw the click.
        let drag = match *command {
            ScreenCommand::Move { x, y } => self
                .java_screen
                .as_mut()
                .and_then(|session| session.pointer_drag(x, y))
                .map(|(button, modifiers, dx, dy)| ScreenCommand::Drag {
                    x,
                    y,
                    dx,
                    dy,
                    button,
                    modifiers: (modifiers & 0x3F) as u8,
                }),
            _ => None,
        };
        let command = drag.as_ref().unwrap_or(command);
        let accepted = match self.java_screen_input(command) {
            Ok(()) => true,
            Err(error) => {
                if matches!(command, ScreenCommand::Move { .. }) {
                    log::debug!("Java screen move refused: {error}");
                } else {
                    log::warn!("Java screen input refused: {error}");
                }
                false
            }
        };
        if accepted || matches!(command, ScreenCommand::Release { .. }) {
            match *command {
                ScreenCommand::Press { button, modifiers, x, y, .. } if accepted => {
                    if let Some(session) = self.java_screen.as_mut() {
                        session.pointer_press(button, u32::from(modifiers), x, y);
                    }
                }
                ScreenCommand::Release { .. } => {
                    // Letting go always ends the hold: the finger or button is up whatever Java
                    // did with the message, and a phantom hold would drag on forever.
                    if let Some(session) = self.java_screen.as_mut() {
                        session.pointer_release();
                    }
                }
                _ => {}
            }
        }
    }

    /// Route the window's keyboard to the open screen: the key itself, then the character it
    /// types. While a screen is open the screen owns the keyboard - a search box's letters must
    /// not also walk the player, and `E` must not open the game's inventory behind it.
    ///
    /// Escape is the way out and is never taken away: it goes to the bridge as key 41, which
    /// closes a client-only screen there, and if that send is refused the game keeps the key so
    /// its own Escape handling still runs. The protocol carries a press only, so a release is
    /// swallowed rather than replayed to the world (which never saw the press), and a held
    /// backspace does not repeat - a text field's own repeat is what typing in it feels like.
    /// Returns whether the screen took the key.
    pub(super) fn java_screen_key(&mut self, event: &winit::event::KeyEvent, modifiers: u32) -> bool {
        use super::key_codes::java_screen_key_pair;
        use horizon_jvm::events::screen_commands::ScreenCommand;
        use winit::event::ElementState;
        use winit::keyboard::PhysicalKey;
        if !self.java_screen_takes_input() {
            return false;
        }
        if event.state == ElementState::Released {
            return true;
        }
        let PhysicalKey::Code(code) = event.physical_key else {
            log::debug!("Java screen: an unidentified physical key stays with the game");
            return false;
        };
        let modifiers = (modifiers & 0x3F) as u8;
        let escape = code == winit::keyboard::KeyCode::Escape;
        let mut took = false;
        match java_screen_key_pair(code) {
            Some((bridge_key, glfw)) => {
                match self.java_screen_input(&ScreenCommand::Key {
                    scancode: bridge_key,
                    keycode: glfw,
                    modifiers,
                }) {
                    Ok(()) => took = true,
                    Err(error) if escape => {
                        log::warn!("Java screen escape refused: {error}; the game keeps Escape");
                        return false;
                    }
                    Err(error) => log::warn!("Java screen key refused: {error}"),
                }
            }
            None => log::debug!("Java screen: no bridge code for this key; its character still goes"),
        }
        // What the key typed, as the window's character callback would give it: a mod's text
        // field reads this, not the key code. Repeats are the window's own business.
        if !event.repeat {
            if let Some(text) = event.text.as_ref() {
                for typed in text.chars().take(8) {
                    if !typed.is_control() || typed == '\t' {
                        if let Err(error) = self.java_screen_input(&ScreenCommand::Character(typed)) {
                            log::debug!("Java screen character refused: {error}");
                        }
                    }
                }
            }
        }
        took || !escape
    }

    /// Hand at most one queued input to Java under the bridge's session lease. The returned
    /// actions must be applied or retained before the next dispatch. A session the dispatch
    /// stopped is retired, so no later input or frame can land on half-known state.
    pub(super) fn java_screen_dispatch(
        &mut self,
        lease: &horizon_jvm::events::session_lease::BridgeLease,
    ) -> Result<Option<Vec<horizon_jvm::events::Action>>, String> {
        let Some(mut session) = self.java_screen.take() else { return Ok(None) };
        let result = horizon_jvm::events::screen_dispatch::dispatch_session_input(&mut session, lease);
        if session.is_open() { self.java_screen = Some(session); }
        result
    }

    /// Retire this client's Java screen session: world close, reconnect or identity change.
    pub(super) fn java_screen_retire(&mut self) {
        if let Some(mut session) = self.java_screen.take() { session.retire(); }
        if let Some(mut session) = self.java_overlay.take() { session.retire(); }
        self.java_hand = None;
        self.java_hand_at = None;
        // A world's mesh dies with its session: no mod geometry may outlive the epoch that
        // fenced it, even if the mailbox's own age window has not passed.
        horizon_jvm::mesh_input::clear();
    }

    /// Accept one of the client's own mod overlays (REI's, JEI's ingredient list). Unlike a
    /// screen an overlay never takes the pointer, so it needs no session lease: an unusable
    /// frame simply stops being drawn, and the screen path is untouched.
    pub(super) fn accept_java_overlay_frame(&mut self, json: &str) -> Result<(), &'static str> {
        if !horizon_jvm::events::live_enabled() { return Err("Java live bridge is disabled"); }
        let Some((epoch, owner)) = self.java_screen_identity() else { return Err("no native world session") };
        if self.java_overlay.is_none() {
            let mut session = horizon_jvm::events::screen_session::ScreenSession::new(epoch, &owner)?;
            session.open()?;
            self.java_overlay = Some(session);
        }
        let same = self.java_overlay.as_ref()
            .is_some_and(|session| session.epoch() == epoch && session.owner() == owner);
        if !same { return Err("Java overlay session belongs to another world or player"); }
        let atlas = &self.gui.atlas;
        let session = self.java_overlay.as_mut().expect("the overlay session was made above");
        session.set_frame(json, |json| {
            let frame = JavaHudFrame::parse(json)?;
            frame.validate_sprites(|name| atlas.sprites.contains_key(name))?;
            Ok(frame)
        })
    }

    /// The overlay frame to draw above the HUD, only while it is open and fully supported.
    pub(super) fn java_overlay_frame(&self) -> Option<&JavaHudFrame> {
        if !horizon_jvm::events::live_enabled() { return None; }
        self.java_overlay.as_ref().and_then(|session| session.frame())
    }

    /// Accept the hand Java's client is holding: validated, owned to this world, never trusted
    /// further than the newest message. A hand the client cannot parse is refused whole, so the
    /// renderer keeps drawing its own rather than half-applying a mod's.
    pub(super) fn accept_java_hand_pose(&mut self, json: &str) -> Result<(), &'static str> {
        if !horizon_jvm::events::live_enabled() { return Err("Java live bridge is disabled"); }
        let Some((_, owner)) = self.java_screen_identity() else { return Err("no native world session") };
        let pose = JavaHandPose::parse(json)?;
        if pose.uuid != owner { return Err("hand pose is not for this player"); }
        self.java_hand = Some(pose);
        self.java_hand_at = Some(std::time::Instant::now());
        Ok(())
    }

    /// The mod's hand state, if there is a current one. The renderer's business, not this file's.
    pub(super) fn java_hand_pose(&self) -> Option<&JavaHand> {
        if !horizon_jvm::events::live_enabled() { return None; }
        self.java_hand.as_ref().map(|pose| &pose.main)
    }

    /// Accept one mesh frame from Java: the same trust rules as the hand - this world, this
    /// player, every number inside the contract's bounds - and publish it to the fenced mailbox
    /// for the renderer to take with its own freshness limit. An unreadable frame is refused
    /// whole, so no consumer ever sees a half-parsed mesh.
    pub(super) fn accept_java_mesh_frame(&mut self, uuid: &str, json: &str) -> Result<(), &'static str> {
        if !horizon_jvm::events::live_enabled() { return Err("Java live bridge is disabled"); }
        let Some((_, owner)) = self.java_screen_identity() else { return Err("no native world session") };
        if uuid != owner { return Err("mesh frame is not for this player"); }
        let (epoch, player) = self.java_mesh_target(uuid)?;
        let parts = parse_mesh_parts(json, uuid)?;
        horizon_jvm::mesh_input::publish(horizon_jvm::mesh_input::MeshFrame { epoch, player, parts })
    }

    /// The world epoch and raw player id a mesh is fenced to. The uuid arrives canonical
    /// (`java_screen_identity` only ever produces that form); epoch 0 would let the mailbox
    /// accept a frame from a world that has no session, so no epoch is an error here.
    fn java_mesh_target(&self, uuid: &str) -> Result<(u64, u128), &'static str> {
        let epoch = self.native_lifecycle.epoch().ok_or("no native world epoch")?.get();
        let player = u128::from_str_radix(&uuid.replace('-', ""), 16).map_err(|_| "mesh uuid is not a number")?;
        Ok((epoch, player))
    }

    /// The off hand beside it.
    pub(super) fn java_hand_pose_off(&self) -> Option<&JavaHand> {
        if !horizon_jvm::events::live_enabled() { return None; }
        self.java_hand.as_ref().map(|pose| &pose.off)
    }

    /// How long a hand pose stays trusted after the bridge last sent it. A mod that mixes the hand
    /// sends a new pose whenever it moves, so a live animation never hits this; a bridge that
    /// stopped mid-swing leaves the hand to Horizon's own curve after this much time instead of
    /// holding the punch forever.
    const JAVA_HAND_FRESH: std::time::Duration = std::time::Duration::from_millis(1500);

    /// One frame of the hand animation as Java's client extracted it, for `hand_geometry`. Each
    /// piece is separate: a bridge that sends only the swing changes only the swing, and Horizon's
    /// own arm heights and swap scale stay in charge of the rest. `partial` is the frame's own
    /// interpolation, so both sides ease at the same rate.
    pub(super) fn java_hand_animation(
        &self, partial: f32,
    ) -> (Option<f32>, Option<[f32; 2]>, Option<[f32; 2]>, Option<[f32; 2]>) {
        let fresh = self.java_hand_at
            .is_some_and(|at| at.elapsed() <= Self::JAVA_HAND_FRESH);
        let pose = match self.java_hand.as_ref() {
            Some(pose) if fresh && horizon_jvm::events::live_enabled() => pose,
            _ => { return (None, None, None, None); }
        };
        let partial = partial.clamp(0.0, 1.0);
        let swing = pose.main.swing;
        // References, not clones: both closures below read the same two hands, and an owned array
        // would be moved by the first of them.
        let hands = [&pose.main, &pose.off];
        (
            // [swing, attacks, heights, swap_scales]: what the bridge sent, per piece.
            (swing.is_finite()).then_some(swing),
            // The swing belongs to one hand, as vanilla's does; `attacks` is [main, off].
            (swing.is_finite()).then(|| {
                [
                    if pose.attack_left { 0.0 } else { swing },
                    if pose.attack_left { swing } else { 0.0 },
                ]
            }),
            // The arm's raise, interpolated the way `HandHeights::interpolated` does it. Both hands
            // must be known: one hand falling to the floor while the mod says nothing about the
            // other would show a hand that no animation ever puts it in.
            hands.iter().all(|h| h.height.is_some() && h.old_height.is_some()).then(|| {
                hands.map(|h| {
                    let (now, then) = (h.height.unwrap_or(1.0), h.old_height.unwrap_or(1.0));
                    then + partial * (now - then)
                })
            }),
            hands.iter().all(|h| h.swap_scale.is_some()).then(|| {
                hands.map(|h| h.swap_scale.unwrap_or(1.0).max(f32::MIN_POSITIVE))
            }),
        )
    }

    /// The freshest accepted pose, if the bridge is live and the pose is still inside its
    /// freshness window: the one gate every hand accessor shares.
    fn java_hand_fresh_pose(&self) -> Option<&JavaHandPose> {
        let fresh = self.java_hand_at
            .is_some_and(|at| at.elapsed() <= Self::JAVA_HAND_FRESH);
        match self.java_hand.as_ref() {
            Some(pose) if fresh && horizon_jvm::events::live_enabled() => Some(pose),
            _ => None,
        }
    }

    /// The hands' world matrix from the bridge's own sway (`xBob`/`yBob` against the view
    /// rotations): `(viewXRot - xBob) * 0.1` and `(viewYRot - yBob) * 0.1`, vanilla's formula
    /// with the mod's numbers. Java interpolates the bobs itself, so Horizon's `HandSway` is
    /// copied and only its bobs replaced; the camera still supplies the view inverse it always
    /// has. `None` when the bridge sent no render state: Horizon's sway stands.
    pub(super) fn java_sway_world(
        &self, partial: f32, camera: &horizon_client::camera::Camera,
    ) -> Option<glam::Mat4> {
        let pose = self.java_hand_fresh_pose()?;
        let mut sway = self.sway;
        sway.x_bob = pose.bob_x?;
        sway.y_bob = pose.bob_y?;
        sway.x_bob_o = sway.x_bob;
        sway.y_bob_o = sway.y_bob;
        // The turn itself from the render state's own view rotations, the pair the bobs lag
        // behind; the camera inverse is the one piece Horizon always supplies.
        let [x, y] = sway.rotation(partial, pose.view_x_rot?, pose.view_y_rot?);
        Some(
            crate::camera::view_matrix(camera.y_rot, camera.x_rot).inverse()
                * glam::Mat4::from_rotation_x(x.to_radians())
                * glam::Mat4::from_rotation_y(y.to_radians()),
        )
    }

    /// One hand's use state as the bridge extracted it: (`getUseDuration`, crossbow charge
    /// duration, `useItemRemainingTicks`). A zero duration or charge and -1 remaining mean the
    /// bridge sent nothing for that piece, so the caller keeps its own value. Only a hand the
    /// bridge says is using reports here at all: a client-side animation never starts a use.
    pub(super) fn java_hand_use_at(&self, index: usize) -> Option<(i32, i32, i32)> {
        let pose = self.java_hand_fresh_pose()?;
        let hand = if index == 0 { &pose.main } else { &pose.off };
        hand.using.then_some((
            hand.use_duration.unwrap_or(0),
            hand.charge.unwrap_or(0),
            hand.remaining.unwrap_or(-1),
        ))
    }
}

/// The mod whose settings a chat line asks for, in the form Java's own client command takes
/// (`/modconfig punchy`). Anything else - a different word, an id this bridge would refuse, a
/// command merely starting with the same letters - is an ordinary chat line and goes unspecialised.
pub(super) fn java_mod_config_request(message: &str) -> Option<&str> {
    let rest = message.trim().strip_prefix("/modconfig")?;
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) { return None; }
    let mut words = rest.split_whitespace();
    let id = words.next()?;
    // More than one word is not this command; a name this long is not a mod id either.
    if words.next().is_some() || id.len() > 128 { return None; }
    let namespace = id.split_once(':').map_or(id, |(namespace, _)| namespace);
    let path = id.split_once(':').map_or("", |(_, path)| path);
    let allowed = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit()
        || matches!(byte, b'_' | b'-' | b'.');
    if namespace.is_empty() || !namespace.bytes().all(allowed) { return None; }
    if !path.is_empty() && (path.split('/').any(|part| part.is_empty())
        || !path.bytes().all(|byte| allowed(byte) || byte == b'/')) { return None; }
    Some(id)
}

/// What the bridge reported that belongs on screen. Every field is optional: a mod that only
/// renames players never touches the rest, and Horizon draws exactly what it was told.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct JavaModFeedback {
    /// A player's tab-list name as the mods set it, plain text: `uuid, name, removed`. Removed
    /// entries are kept so a rename back to the real name can undo the override.
    pub tab: Vec<(String, String, bool)>,
    /// The abilities the mods left a player in, as the bridge's game mode id and vanilla's flags
    /// (invulnerable 1, flying 2, may fly 4, instabuild 8).
    pub abilities: Vec<(String, i32, i8)>,
    /// The last hurt of the local player: when it arrived, how much, and who dealt it.
    pub hurt: Option<(std::time::Instant, f32, Option<String>)>,
    /// The chunks a mod's loader keeps alive in a dimension: `dimension, count`.
    pub tickets: Option<(String, usize)>,
}

/// The player a feedback record names, and only in the canonical form the session binds to: a
/// record for an unparseable uuid is refused rather than guessed at, because it would otherwise be
/// shown against the wrong head in the list.
fn feedback_uuid(value: &Value) -> Option<&str> {
    value.get("uuid").and_then(Value::as_str)
        .filter(|id| horizon_jvm::events::screen_commands::valid_uuid(id))
}

/// How long a damage flash lasts, in vanilla's units: `Gui.hurtTime` runs 10 ticks.
const HURT_FLASH: std::time::Duration = std::time::Duration::from_millis(500);

/// A JSON text component's words, without its styles: the tab list draws plain names, and a
/// component is what the bridge carries. Nested `extra` is concatenated, depth-bounded.
fn component_plain(value: &Value, depth: u8) -> Option<String> {
    if depth > 8 { return None; }
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Array(items) => items.iter()
            .map(|item| component_plain(item, depth + 1)).collect::<Option<Vec<_>>>()
            .map(|parts| parts.concat()),
        Value::Object(fields) => {
            // An object with neither word nor children carries no text: it is not a name, and
            // reading it as an empty one would clear the player's override by accident.
            if !fields.contains_key("text") && !fields.contains_key("extra") { return None; }
            let mut out = match fields.get("text") {
                Some(Value::String(text)) => text.clone(),
                Some(Value::Null) | None => String::new(),
                Some(_) => return None,
            };
            if let Some(extra) = fields.get("extra") {
                out.push_str(&component_plain(extra, depth + 1)?);
            }
            Some(out)
        }
        _ => None,
    }
}

impl Game<'_> {
    /// Read one mod-feedback record set and merge it. Malformed input is refused as a whole, so a
    /// half-applied burst can never leave a stale name on the list.
    pub(super) fn accept_java_mod_feedback(&mut self, json: &str) -> Result<(), &'static str> {
        if !horizon_jvm::events::live_enabled() { return Err("Java live bridge is disabled"); }
        if json.is_empty() || json.len() > horizon_jvm::events::screen_session::MAX_MOD_FEED_BYTES {
            return Err("mod feedback length is out of range");
        }
        let root: Value = serde_json::from_str(json).map_err(|_| "mod feedback is not JSON")?;
        let fields = root.as_object().ok_or("mod feedback is not an object")?;
        let mut feed = self.java_feedback.clone().unwrap_or_default();
        if let Some(entries) = fields.get("tab") {
            let items = entries.as_array().ok_or("tab names must be a list")?;
            if items.len() > 64 { return Err("too many tab names at once"); }
            for item in items {
                let uuid = feedback_uuid(item).ok_or("tab name needs a canonical uuid")?;
                let name = match item.get("name") {
                    None | Some(Value::Null) => String::new(),
                    Some(value) => component_plain(value, 0).ok_or("tab name is not text")?,
                };
                if name.len() > 512 { return Err("tab name is too long"); }
                let removed = name.is_empty();
                feed.tab.retain(|(id, _, _)| id != uuid);
                feed.tab.push((uuid.to_owned(), name, removed));
            }
        }
        if let Some(entries) = fields.get("abilities") {
            let items = entries.as_array().ok_or("abilities must be a list")?;
            if items.len() > 64 { return Err("too many abilities at once"); }
            for item in items {
                let uuid = feedback_uuid(item).ok_or("abilities need a canonical uuid")?;
                let mode = item.get("mode").and_then(Value::as_i64)
                    .filter(|mode| (0..=3).contains(mode)).ok_or("abilities game mode")? as i32;
                let flags = item.get("flags").and_then(Value::as_i64)
                    .filter(|flags| (0..=15).contains(flags)).ok_or("abilities flags")? as i8;
                if let Some(speed) = item.get("flyingSpeed")
                    && !(speed.is_null() || speed.as_f64().is_some_and(f64::is_finite))
                { return Err("abilities speed is not a number"); }
                feed.abilities.retain(|(id, _, _)| id != uuid);
                feed.abilities.push((uuid.to_owned(), mode, flags));
            }
        }
        if let Some(hurt) = fields.get("hurt") {
            let uuid = feedback_uuid(hurt).ok_or("hurt needs a canonical uuid")?;
            let owner = self.java_screen_identity().map(|(_, owner)| owner);
            // Only the local player's hurt belongs on this window's screen.
            if owner.as_deref() != Some(uuid) { return Err("hurt is not for this player"); }
            let amount = hurt.get("amount").and_then(Value::as_f64)
                .filter(|amount| amount.is_finite() && (0.0..=1000.0).contains(amount))
                .ok_or("hurt amount is out of range")? as f32;
            let by = match hurt.get("by") {
                None | Some(Value::Null) => None,
                Some(Value::String(name)) if name.len() <= 128 => Some(name.clone()),
                Some(_) => return Err("hurt source is not a name"),
            };
            feed.hurt = Some((std::time::Instant::now(), amount, by));
        }
        if let Some(tickets) = fields.get("tickets") {
            let dimension = tickets.get("dimension").and_then(Value::as_str)
                .filter(|id| !id.is_empty() && id.len() <= 256).ok_or("tickets dimension")?;
            let count = tickets.get("count").and_then(Value::as_u64)
                .filter(|count| *count <= 1_000_000).ok_or("tickets count")? as usize;
            feed.tickets = Some((dimension.to_owned(), count));
        }
        if feed.tab.is_empty() && feed.abilities.is_empty() && feed.hurt.is_none()
            && feed.tickets.is_none() { return Err("mod feedback records nothing"); }
        self.java_feedback = Some(feed);
        Ok(())
    }

    /// The tab-list name the mods gave `uuid`, if they overrode it. None means the player's own
    /// name stands, which is the usual case: most servers and mods never send one.
    pub(super) fn java_tab_name(&self, uuid: u128) -> Option<&str> {
        let id = horizon_protocol::crypto::uuid_string(uuid);
        self.java_feedback.as_ref()?.tab.iter().find(|(entry, _, _)| *entry == id)
            .filter(|(_, _, removed)| !*removed).map(|(_, name, _)| name.as_str())
    }

    /// The game mode the mods left `uuid` in, for the tab list's mode icon.
    pub(super) fn java_tab_game_mode(&self, uuid: u128) -> Option<i32> {
        let id = horizon_protocol::crypto::uuid_string(uuid);
        self.java_feedback.as_ref()?.abilities.iter().find(|(entry, _, _)| *entry == id)
            .map(|(_, mode, _)| *mode)
    }

    /// A frame's worth of mod feedback, in the same operation language as a mod overlay, so it
    /// draws through the same validated path. Returns None when there is nothing to show: the
    /// flash is gone once it has faded, and the two lines only exist while a mod says something.
    pub(super) fn java_feedback_frame(&self) -> Option<JavaHudFrame> {
        if !horizon_jvm::events::live_enabled() { return None; }
        let feed = self.java_feedback.as_ref()?;
        let (width, height) = self.gui_size();
        let mut ops = Vec::new();
        if let Some((at, amount, by)) = feed.hurt.as_ref() {
            let gone = at.elapsed();
            if gone < HURT_FLASH {
                // Vanilla's damage overlay: strongest at the edges, and weaker for a small hit.
                let fade = 1.0 - gone.as_secs_f32() / HURT_FLASH.as_secs_f32();
                let strength = fade * (1.0f32 - (-(amount / 6.0)).exp()).clamp(0.12, 1.0);
                let top = ((strength * 120.0) as u32) << 24;
                let bottom = ((strength * 40.0) as u32) << 24;
                ops.push(serde_json::json!({"op": "gradient", "x0": 0.0, "y0": 0.0,
                    "x1": width, "y1": height, "top": top, "bottom": bottom}));
                if let Some(attacker) = by {
                    let line = format!("{attacker} hits you");
                    ops.push(serde_json::json!({"op": "text",
                        "x": width / 2.0 - (line.len() as f32 * 3.0), "y": height - 58.0,
                        "text": line, "color": -65536i64, "shadow": true}));
                }
            }
        }
        // Only a disagreement is worth a line: while both sides agree, the game mode icon in the
        // tab list already says what the mods set.
        if let Some((_, mode, flags)) = feed.abilities.iter()
            .find(|(id, _, _)| self.java_screen_identity().is_some_and(|(_, owner)| id == &owner))
        {
            if self.mode_id() != *mode {
                let named = match mode { 0 => "survival", 1 => "creative", 2 => "adventure",
                    3 => "spectator", _ => "unknown" };
                let mut line = format!("Java has you in {named}");
                if flags & 2 != 0 { line.push_str(", flying"); }
                if flags & 8 != 0 { line.push_str(", instant build"); }
                if flags & 1 != 0 { line.push_str(", invulnerable"); }
                ops.push(serde_json::json!({"op": "text", "x": 4.0, "y": height - 96.0,
                    "text": line, "color": -256i64, "shadow": true}));
            }
        }
        if let Some((dimension, count)) = feed.tickets.as_ref() {
            if *count > 0 {
                ops.push(serde_json::json!({"op": "text", "x": 4.0, "y": height - 108.0,
                    "text": format!("Java chunk tickets: {count} in {dimension}"),
                    "color": -11240577i64, "shadow": true}));
            }
        }
        if ops.is_empty() { return None; }
        // A `Vec<Value>` has no Display of its own; as an array value it does.
        match JavaHudFrame::parse(&Value::Array(ops).to_string()) {
            Ok(frame) => Some(frame),
            Err(error) => {
                log::warn!("Java mod feedback could not be drawn: {error}");
                None
            }
        }
    }
}

impl Game<'_> {
    /// Experimental forwarding of Java-client sound packets to the integrated local owner.
    /// Only inline named events and stop packets are accepted: numeric registry IDs may
    /// not match between the Java mirror and Horizon. This does not load mod sound assets,
    /// support OpenAL effects, update moving loops, or acknowledge actual playback.
    pub(super) fn java_queue_local_sound(&mut self, action: &horizon_jvm::events::Action) -> HudSendResult {
        use horizon_jvm::events::Action;
        use horizon_protocol::{buf::Reader, packets::play::Clientbound};
        let Action::Packet { uuid, data } = action else { return HudSendResult::NotHud; };
        if !horizon_jvm::events::live_enabled() || !self.is_logical_server() || self.is_dedicated_server() { return HudSendResult::Unavailable; }
        if data.is_empty() || data.len() > 4096 { return HudSendResult::Invalid; }
        let mut reader = Reader::new(data);
        let Ok(id) = reader.varint() else { return HudSendResult::Invalid; };
        let Ok(packet) = Clientbound::decode(id, reader.rest()) else { return HudSendResult::Invalid; };
        let valid = match &packet {
            Clientbound::Sound(s) => s.sound.1.as_ref().is_some_and(|(name, range)| {
                !name.is_empty() && name.len() <= 256 && !name.contains('\0')
                    && range.is_none_or(|r| r.is_finite() && r >= 0.0)
            }) && (0..11).contains(&s.source) && s.volume.is_finite() && s.volume >= 0.0
                && s.pitch.is_finite() && s.pitch > 0.0,
            Clientbound::StopSound(s) => s.source.is_none_or(|v| (0..11).contains(&v))
                && s.sound.as_ref().is_none_or(|v| !v.is_empty() && v.len() <= 256 && !v.contains('\0')),
            _ => return HudSendResult::NotHud,
        };
        if !valid { return HudSendResult::Invalid; }
        let Some(host) = self.lan.as_ref() else { return HudSendResult::Unavailable; };
        let Some(owner) = host.hub.singleplayer_owner else { return HudSendResult::Unavailable; };
        if horizon_protocol::crypto::uuid_string(owner) != *uuid
            || !host.hub.guests.iter().any(|g| g.uuid == owner && g.placed && g.participates_online())
        { return HudSendResult::Unavailable; }
        if self.native_send(owner, packet) { HudSendResult::Queued } else { HudSendResult::Uncertain }
    }

    /// Queue a supported HUD frame only to this integrated world's local owner. The network
    /// send is not a delivery acknowledgment. Remote/multiplayer HUD remains unsupported.
    pub(super) fn java_queue_local_hud(&mut self, action: &horizon_jvm::events::Action) -> HudSendResult {
        use horizon_jvm::events::Action;
        use horizon_protocol::packets::{configuration::CustomPayload, play::Clientbound};
        let Action::HudFrame { uuid, frame } = action else { return HudSendResult::NotHud; };
        // Keep this private channel inactive unless both experimental opt-ins and the
        // Fabric platform readiness gate are satisfied for this process.
        if !horizon_jvm::events::live_enabled() { return HudSendResult::Unavailable; }
        if !self.is_logical_server() || self.is_dedicated_server() { return HudSendResult::Unavailable; }
        if JavaHudFrame::parse(frame).is_err() { return HudSendResult::Invalid; }
        let Some(host) = self.lan.as_ref() else { return HudSendResult::Unavailable; };
        let Some(owner) = host.hub.singleplayer_owner else { return HudSendResult::Unavailable; };
        if horizon_protocol::crypto::uuid_string(owner) != *uuid
            || !host.hub.guests.iter().any(|g| g.uuid == owner && g.placed && g.participates_online())
        { return HudSendResult::Unavailable; }
        let packet = Clientbound::CustomPayload(CustomPayload {
            channel: HUD_CHANNEL.into(), data: frame.as_bytes().to_vec(),
        });
        if self.native_send(owner, packet) { HudSendResult::Queued } else { HudSendResult::Uncertain }
    }

    /// Forward the bridge's mod-screen state and frames to this integrated world's local
    /// owner, in the order the bridge produced them. Like the HUD channel this only queues:
    /// it is not a delivery acknowledgment, and remote or dedicated servers stay off.
    pub(super) fn java_queue_local_screen(&mut self, action: &horizon_jvm::events::Action) -> HudSendResult {
        use horizon_jvm::events::Action;
        use horizon_jvm::events::screen_session::{
            MOD_FEED_CHANNEL, OVERLAY_CHANNEL, SCREEN_CHANNEL, SCREEN_STATE_CHANNEL,
            encode_state,
        };
        use horizon_protocol::packets::{configuration::CustomPayload, play::Clientbound};
        // Resolved before the match: a ticket set arrives with no player to address, so it is
        // addressed to this world's owner - which the checks below insist on either way.
        let owner_id = self.lan.as_ref().and_then(|host| host.hub.singleplayer_owner)
            .map(|id| horizon_protocol::crypto::uuid_string(id));
        let (uuid, channel, data) = match action {
            Action::ClientScreen { uuid, open } => (uuid, SCREEN_STATE_CHANNEL, encode_state(*open).to_vec()),
            Action::ScreenFrame { uuid, frame } => {
                // Validate before forwarding: a frame the client could never draw must not be
                // reported to Java as delivered.
                if JavaHudFrame::parse(frame).is_err() { return HudSendResult::Invalid; }
                (uuid, SCREEN_CHANNEL, frame.as_bytes().to_vec())
            }
            Action::HurtPlayer { uuid, amount, by, .. } => {
                // The record carries the player it names, so the client can check it against its
                // own owner rather than trusting the address it arrived on.
                (uuid, MOD_FEED_CHANNEL, serde_json::json!({"hurt": {
                    "uuid": uuid, "amount": amount, "by": by}}).to_string().into_bytes())
            }
            Action::Abilities { uuid, game_mode, flags, .. } => (uuid, MOD_FEED_CHANNEL,
                serde_json::json!({"abilities": [
                    {"uuid": uuid, "mode": game_mode, "flags": flags}]}).to_string().into_bytes()),
            Action::TabName { uuid, json } => (uuid, MOD_FEED_CHANNEL, match json {
                None => serde_json::json!({"tab": [{"uuid": uuid, "name": null}]})
                    .to_string().into_bytes(),
                Some(component) => {
                    // The component arrives as JSON text. Pass it on as a value, never as a bare
                    // string spliced into the record: a component that is not valid JSON goes out
                    // as a string instead, which the client reads as a plain name.
                    match serde_json::from_str::<serde_json::Value>(component) {
                        Ok(value) => serde_json::json!({"tab": [{"uuid": uuid, "name": value}]})
                            .to_string().into_bytes(),
                        Err(_) => serde_json::json!({"tab": [{"uuid": uuid, "name": component}]})
                            .to_string().into_bytes(),
                    }
                }
            }),
            Action::ChunkTickets { dimension, chunks } => {
                // No player is named by a ticket set: the integrated world has one owner, and this
                // is the diagnostic line for the chunks that owner's mods keep alive.
                let Some(uuid) = owner_id.as_ref() else { return HudSendResult::Unavailable };
                (uuid, MOD_FEED_CHANNEL, serde_json::json!({"tickets": {
                    "dimension": dimension, "count": chunks.len()}}).to_string().into_bytes())
            }
            Action::OverlayFrame { uuid, frame } => {
                // The same rule for an overlay: it rides its own channel so it can be drawn
                // beside the HUD without ever becoming the screen that takes input.
                if JavaHudFrame::parse(frame).is_err() { return HudSendResult::Invalid; }
                (uuid, OVERLAY_CHANNEL, frame.as_bytes().to_vec())
            }
            _ => return HudSendResult::NotHud,
        };
        if !horizon_jvm::events::live_enabled() { return HudSendResult::Unavailable; }
        if !self.is_logical_server() || self.is_dedicated_server() { return HudSendResult::Unavailable; }
        let Some(host) = self.lan.as_ref() else { return HudSendResult::Unavailable };
        let Some(owner) = host.hub.singleplayer_owner else { return HudSendResult::Unavailable };
        if horizon_protocol::crypto::uuid_string(owner) != *uuid
            || !host.hub.guests.iter().any(|g| g.uuid == owner && g.placed && g.participates_online())
        { return HudSendResult::Unavailable; }
        let packet = Clientbound::CustomPayload(CustomPayload { channel: channel.to_string(), data });
        if self.native_send(owner, packet) { HudSendResult::Queued } else { HudSendResult::Uncertain }
    }
}

// ─── Java mesh-frame wire parser (module scope; deliberately AFTER every impl Game block
// so marker-based source slices in the screen fixtures never swallow it — the mesh contract
// has its own fixture, java-mesh-contract-test.py).
/// One mesh part as `Natives.meshFrame` writes it. Shape errors are refused here; number ranges
/// are checked once, in `horizon_jvm::mesh_input`'s own `valid`, so the wire format and the
/// mailbox can never disagree about what a legal vertex is.
fn parse_mesh_part(value: &Value) -> Result<horizon_jvm::mesh_input::MeshPart, &'static str> {
    use horizon_jvm::mesh_input as mesh;
    let name = value.get("name").and_then(Value::as_str).ok_or("mesh part needs a name")?;
    let texture = value.get("texture").and_then(Value::as_str).ok_or("mesh part needs a texture")?;
    let flag = |key: &str| -> Result<bool, &'static str> {
        match value.get(key) {
            None | Some(Value::Null) => Ok(false),
            Some(Value::Bool(on)) => Ok(*on),
            Some(_) => Err("mesh blend flag is not a boolean"),
        }
    };
    let light = match value.get("light") {
        None | Some(Value::Null) => 0x0000_F0F0,
        Some(value) => u32::try_from(value.as_u64().ok_or("mesh light is not a number")?)
            .map_err(|_| "mesh light out of range")?,
    };
    let matrix = match value.get("matrix") {
        None | Some(Value::Null) => {
            let mut m = [0.0f32; 16];
            for i in 0..4 { m[i * 5] = 1.0; }
            m
        }
        Some(value) => {
            let raw = value.as_array().ok_or("mesh matrix is not an array")?;
            if raw.len() != 16 { return Err("mesh matrix is not 16 wide"); }
            raw.iter().map(Value::as_f64).collect::<Option<Vec<_>>>()
                .ok_or("mesh matrix holds a non-number")?
                .into_iter().map(|v| v as f32).collect::<Vec<_>>()
                .try_into().map_err(|_| "mesh matrix is not 16 wide")?
        }
    };
    let floats = |key: &str| -> Result<Vec<f32>, &'static str> {
        let raw = value.get(key).and_then(Value::as_array).ok_or("mesh geometry is not an array")?;
        raw.iter().map(|v| v.as_f64().map(|v| v as f32).ok_or("mesh number is not finite"))
            .collect::<Result<Vec<_>, _>>()
    };
    let vertices = floats("vertices")?;
    if vertices.len() % mesh::FLOATS_PER_VERTEX != 0 || vertices.is_empty() {
        return Err("mesh vertices are not whole");
    }
    let indices = match value.get("indices").and_then(Value::as_array) {
        None => return Err("mesh part has no indices"),
        Some(raw) => raw.iter().map(|v| {
            v.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or("mesh index is not a u32")
        }).collect::<Result<Vec<_>, _>>()?,
    };
    Ok(mesh::MeshPart {
        name: name.to_owned(), texture: texture.to_owned(),
        translucent: flag("translucent")?, two_sided: flag("twoSided")?,
        light, matrix, vertices, indices,
    })
}

/// `{"uuid": "...", "parts": [ ... ]}`: the shape the Natives.meshFrame doc declares. A uuid
/// that disagrees with the message's own owner argument is refused, because the caller has
/// already trusted that one.
fn parse_mesh_parts(json: &str, uuid: &str) -> Result<Vec<horizon_jvm::mesh_input::MeshPart>, &'static str> {
    if json.len() > 256 * 1024 { return Err("mesh frame too large"); }
    let root: Value = serde_json::from_str(json).map_err(|_| "invalid mesh JSON")?;
    if let Some(inner) = root.get("uuid") {
        if inner.as_str() != Some(uuid) { return Err("mesh uuid disagrees with its owner"); }
    }
    let parts = root.get("parts").and_then(Value::as_array).ok_or("mesh frame has no parts")?;
    if parts.is_empty() || parts.len() > horizon_jvm::mesh_input::MAX_PARTS {
        return Err("mesh part count is out of range");
    }
    parts.iter().map(parse_mesh_part).collect()
}

/// One mesh part as camera-relative, atlas-mapped quads, ready for the view's custom-geometry
/// channel. Pure: no game state, no Java, so the arithmetic can be tested on its own.
///
/// The wire carries triangles and the channel takes whole quads (`WorldGeometry::schematic_faces`
/// refuses a length that is not a multiple of four), so each triangle becomes a quad whose fourth
/// corner repeats its own last vertex: the added triangle encloses no area and costs one vertex.
///
/// `rect` is the texture's region in Horizon's atlas, which is what the part's own `u`/`v` are
/// interpolated across. A part whose texture the atlas does not hold never reaches here: the
/// caller drops it, because a mesh wearing the wrong sprite is worse than one missing.
///
/// Positions arrive in Java's model space with the part's `matrix` as its pose. They are used
/// exactly as sent, with no handedness or axis flip invented here; the Java side that produces a
/// pose is responsible for expressing it in Horizon's space, and that has not been tested on a
/// device, so an upside-down mesh would be a producer bug, not a correction to make twice.
fn java_mesh_part_faces(
    part: &horizon_jvm::mesh_input::MeshPart,
    rect: (f32, f32, f32, f32),
    anchor: [f64; 3],
    camera: [f64; 3],
) -> Vec<horizon_client::mesher::Vertex> {
    use horizon_client::mesher::Vertex;
    let pose = glam::Mat4::from_cols_array(&part.matrix);
    // The channel's own precondition: nothing un-finite survives into a submitted batch.
    if !part.vertices.iter().all(|x| x.is_finite()) || !part.matrix.iter().all(|x| x.is_finite()) {
        return Vec::new();
    }
    let light = mod_api::LightCoords::new((part.light >> 16) as u8, (part.light & 0xFF) as u8)
        .map(horizon_client::world_geometry::pack_light)
        .unwrap_or(0);
    // `normal`'s fourth byte tells the shader how to light the face; -127 means draw it from
    // either side, which is what GeckoLib's single-sided boxes need, and 0 is the baked value.
    let facing = if part.two_sided { -127 } else { 0 };
    let (u0, v0, u1, v1) = rect;
    let mut out = Vec::with_capacity(part.indices.len() / 3 * 4);
    for triangle in part.indices.chunks_exact(3) {
        for index in [triangle[0], triangle[1], triangle[2], triangle[2]] {
            // `(i + 1) * 12`, not `i * 12`: the twelve floats must all be there, so an index
            // that would read one vertex past the end refuses the part instead of panicking.
            let Some(start) = usize::try_from(index).ok()
                .and_then(|i| i.checked_mul(12))
                .filter(|end| end + 12 <= part.vertices.len())
            else {
                return Vec::new(); // an index past the end refuses the part, never a partial face
            };
            let v = &part.vertices[start..start + 12];
            let placed = pose.transform_point3(glam::Vec3::new(v[0], v[1], v[2]));
            let pos = [
                (anchor[0] + placed.x as f64 - camera[0]) as f32,
                (anchor[1] + placed.y as f64 - camera[1]) as f32,
                (anchor[2] + placed.z as f64 - camera[2]) as f32,
            ];
            if !pos.iter().all(|x| x.is_finite()) {
                return Vec::new();
            }
            let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u32;
            let color = horizon_client::world_primitives::vertex_color(
                byte(v[8]) << 24 | byte(v[5]) << 16 | byte(v[6]) << 8 | byte(v[7]),
                255,
            );
            let axis = |x: f32| (x.clamp(-1.0, 1.0) * 127.0).round() as i8;
            out.push(Vertex {
                pos,
                uv: [u0 + (u1 - u0) * v[3], v0 + (v1 - v0) * v[4]],
                // 0 is this channel's only accepted layer, and the atlas holds the texture.
                layer: 0,
                color,
                light,
                normal: [axis(v[9]), axis(v[10]), axis(v[11]), facing],
                glint_uv: [0.0; 2],
            });
        }
    }
    out
}

impl Game<'_> {
    /// How long a mesh frame stays drawable after the bridge sent it. Tighter than the hand
    /// pose's allowance on purpose: a hand can be posed once and held, while a mesh that stops
    /// being sent is a mesh whose mod stopped drawing it, and freezing it in the world is worse
    /// than letting Horizon's own renderer take the space back.
    const JAVA_MESH_FRESH: std::time::Duration = std::time::Duration::from_millis(250);

    /// This view's mod mesh, for the ungated entry point in `native_custom_geometry.rs` (which
    /// is what the render path calls; this name says plainly that it only exists with the
    /// bridge compiled in). Every part of the freshest frame the bridge published for this
    /// player and this world, as one vertex batch, or `None` when there is nothing to draw.
    ///
    /// The frame is read with the same fence the contract was written with, so a mesh cannot
    /// outlive its world session or arrive for another player. `false` for `through`: a mod's
    /// geometry belongs behind the world's walls, whatever its `translucent` flag said, because
    /// this channel has no blending to offer it yet, and drawing through walls is not what a
    /// translucent part asked for.
    pub(super) fn java_mesh_faces_wip(
        &self, camera: [f64; 3],
    ) -> Option<(Vec<horizon_client::mesher::Vertex>, bool)> {
        use horizon_client::mesher::Vertex;
        let (_, owner) = self.java_screen_identity()?;
        let (epoch, player) = self.java_mesh_target(&owner).ok()?;
        let frame = horizon_jvm::mesh_input::latest(epoch, player, Self::JAVA_MESH_FRESH).ok()??;
        let player_model = self.player.as_ref()?;
        let anchor = [
            player_model.position.x as f64,
            player_model.position.y as f64,
            player_model.position.z as f64,
        ];
        let mut faces: Vec<Vertex> = Vec::new();
        let mut untextured = 0usize;
        // The atlas carries GUI sprites, which is what a mod's screen already draws with. An
        // entity texture (`punchy:textures/entity/arm.png`) is not stitched there, so a part
        // without an atlas entry falls back to the white texel and keeps its own vertex colours:
        // geometry the player can see beats a frame silently dropped because of a texture. This
        // is a colour-only mesh, not the mod's skin, and the log says so once a frame.
        let white = self.gui.atlas.sprites.get("horizon/white").copied();
        for part in &frame.parts {
            let rect = match self.gui.atlas.sprites.get(&part.texture).copied() {
                Some(rect) => rect,
                None => {
                    let Some(white) = white else {
                        untextured += 1;
                        continue;
                    };
                    untextured += 1;
                    white
                }
            };
            faces.extend(java_mesh_part_faces(
                part,
                (rect.u0, rect.v0, rect.u1, rect.v1),
                anchor,
                camera,
            ));
        }
        if untextured != 0 {
            log::debug!(
                "Java mesh: {untextured} part(s) drew with Horizon's white texel, their textures are not in the GUI atlas"
            );
        }
        if faces.is_empty() {
            return None;
        }
        Some((faces, false))
    }
}
