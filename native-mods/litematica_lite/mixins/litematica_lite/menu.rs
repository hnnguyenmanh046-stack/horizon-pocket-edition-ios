// Litematica Lite's main menu: the mod's own screen over the world, opened with M or
// `/schem menu`. Tabs across the top like the Java mod's main menu: the schematics and where
// they sit, the area to save, easy place, the render layers, and the material list.
//
// The layout is one function of the screen size, the menu's state and the game (`widgets`), so
// what is drawn and what a click hits agree, and the drawing is tested without a game.

use crate::game::litematica_lite as m;
use std::sync::Mutex;

pub const ACCENT: u32 = 0xFF46_CFFA;
pub const TEXT: u32 = 0xFFFF_FFFF;
pub const DIM: u32 = 0xFF96_A0A8;
pub const BACKDROP: u32 = 0xE014_202B;
pub const FIELD: u32 = 0xFF0C_141C;
pub const HOVER: u32 = 0x40FF_FFFF;
pub const OUTLINE: u32 = 0xFF00_0000;

pub const TABS: [&str; 5] = ["Schematics", "Area", "Easy place", "Layers", "Materials"];

const TOP: f32 = 22.0;
const ROW: f32 = 16.0;
const PAD: f32 = 4.0;
const MAX_ROWS: usize = 60;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    None,
    Load(String),
    Unload,
    Here,
    Show,
    Full,
    Near,
    Corner(usize),
    Name,
    Save,
    Easy,
    Reach(f32),
    Pick,
    LayerAll,
    LayerStep(i32),
    Mode,
    Opacity(f32),
    Radius(f32),
    Through,
    Hints,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    Slider,
    Text,
    Note,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub kind: Kind,
    pub action: Action,
}

impl Row {
    fn button(label: impl Into<String>, action: Action) -> Row {
        Row { label: label.into(), kind: Kind::Button, action }
    }
    fn note(label: impl Into<String>) -> Row {
        Row { label: label.into(), kind: Kind::Note, action: Action::None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Widget {
    pub rect: [f32; 4],
    /// A tab, the close button, or a row of the list.
    pub what: What,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Tab(usize),
    Close,
    Row(usize),
}

/// What the menu asks the next tick to do, because a click only reads the game.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Load(String),
    Save,
    Corner(usize),
    Here,
    Pick,
    Close,
}

#[derive(Default)]
pub struct Menu {
    pub tab: usize,
    pub scroll: f32,
    /// The slider row being dragged.
    pub drag: Option<usize>,
    /// The name field has the keyboard.
    pub typing: bool,
    pub typing_changed: bool,
    pub requests: Vec<Request>,
}

static MENU: Mutex<Menu> = Mutex::new(Menu {
    tab: 0,
    scroll: 0.0,
    drag: None,
    typing: false,
    typing_changed: false,
    requests: Vec::new(),
});

/// The lock, whatever happened to a thread that held it.
pub fn menu() -> std::sync::MutexGuard<'static, Menu> {
    MENU.lock().unwrap_or_else(|e| e.into_inner())
}

/// Back to the closed, empty menu (a new game, and the tests).
pub fn reset() {
    *menu() = Menu::default();
}

/// Something to draw on. The game's HUD batch is one; the tests record what is drawn.
pub trait Canvas {
    fn fill(&mut self, rect: [f32; 4], argb: u32);
    fn text(&mut self, text: &str, at: [f32; 2], argb: u32, shadow: bool);
    fn text_width(&self, text: &str) -> f32;
}

struct Hud<'a, 'b, 'c> {
    game: &'a crate::game::Game<'b>,
    batch: &'c mut horizon_client::hud::HudBatch,
}

impl Canvas for Hud<'_, '_, '_> {
    fn fill(&mut self, rect: [f32; 4], argb: u32) {
        self.game.native_fill(self.batch, rect, argb);
    }
    fn text(&mut self, text: &str, at: [f32; 2], argb: u32, shadow: bool) {
        self.game.native_text(self.batch, text, at, argb, shadow);
    }
    fn text_width(&self, text: &str) -> f32 {
        self.game.native_text_width(self.batch, text)
    }
}

// ---- the rows of each tab -----------------------------------------------------------

fn on(value: bool) -> &'static str {
    if value {
        "ON"
    } else {
        "OFF"
    }
}

fn point(p: Option<[i32; 3]>) -> String {
    p.map_or_else(|| "not set".to_owned(), |p| format!("{} {} {}", p[0], p[1], p[2]))
}

/// The rows of the open tab.
pub fn rows(game: &crate::game::Game<'_>) -> Vec<Row> {
    let tab = menu().tab;
    let st = m::state();
    let loaded = st.placed.as_ref().map(|p| &p.schematic);
    let mut rows = Vec::new();
    match tab {
        0 => {
            if let Some(s) = loaded {
                rows.push(Row::note(format!(
                    "Loaded {}: {} blocks, {}x{}x{}",
                    s.name,
                    s.blocks.len(),
                    s.size[0],
                    s.size[1],
                    s.size[2]
                )));
            }
            for name in m::names(&m::folder()).into_iter().take(MAX_ROWS - 8) {
                rows.push(Row::button(format!("Load {name}"), Action::Load(name)));
            }
            rows.push(Row::button("Move the schematic to my feet", Action::Here));
            rows.push(Row::button(format!("Preview: {}", on(st.shown)), Action::Show));
            rows.push(Row::button(
                if st.full {
                    "Range: the whole build".to_owned()
                } else {
                    format!("Range: {} blocks around me", st.radius)
                },
                Action::Full,
            ));
            rows.push(Row::button("Show only what is near me", Action::Near));
            rows.push(Row::button("Unload the schematic", Action::Unload));
        }
        1 => {
            rows.push(Row::button(format!("Corner 1: {}", point(st.corner1)), Action::Corner(1)));
            rows.push(Row::button(format!("Corner 2: {}", point(st.corner2)), Action::Corner(2)));
            rows.push(Row {
                label: format!("Name: {}", if st.save_name.is_empty() { "type a name" } else { &st.save_name }),
                kind: Kind::Text,
                action: Action::Name,
            });
            rows.push(Row::button("Save the area between the corners", Action::Save));
            rows.push(Row::note(format!("Schematics folder: {}", m::folder().display())));
        }
        2 => {
            rows.push(Row::button(format!("Easy place: {}", on(st.easy_place)), Action::Easy));
            rows.push(Row {
                label: format!("Reach: {:.1}", st.reach),
                kind: Kind::Slider,
                action: Action::Reach(st.reach),
            });
            rows.push(Row::button("Pick the block under the crosshair", Action::Pick));
            rows.push(Row::note("Easy place: hold the use key while looking at a ghost block."));
            rows.push(Row::note("It needs the block in the hotbar. Pick (P) selects it."));
            if !st.note.is_empty() {
                rows.push(Row::note(format!("Missing from the hotbar: {}", st.note)));
            }
        }
        3 => {
            rows.push(Row::button(
                st.layer.map_or_else(|| "Layer: all".to_owned(), |y| format!("Layer Y: {y}")),
                Action::LayerAll,
            ));
            rows.push(Row::button("Layer +1", Action::LayerStep(1)));
            rows.push(Row::button("Layer -1", Action::LayerStep(-1)));
            rows.push(Row::button(format!("Preview: {}", m::MODES[st.mode]), Action::Mode));
            rows.push(Row {
                label: format!("Opacity: {}%", st.alpha),
                kind: Kind::Slider,
                action: Action::Opacity(f32::from(st.alpha)),
            });
            rows.push(Row {
                label: format!("Radius: {}", st.radius),
                kind: Kind::Slider,
                action: Action::Radius(st.radius as f32),
            });
            rows.push(Row::button(format!("Through terrain: {}", on(st.through)), Action::Through));
            rows.push(Row::button(format!("Target HUD: {}", on(st.hints)), Action::Hints));
            rows.push(Row::button("The whole build, all layers", Action::Full));
        }
        _ => {
            let tally = st.placed.as_ref().map(|p| {
                m::tally(&p.schematic, st.origin, |at| {
                    let state = game.world.block(at[0], at[1], at[2]);
                    game.pack.assets.registry.state(state).map(|s| s.name.to_string())
                })
            });
            match tally {
                None => rows.push(Row::note("Load a schematic first.")),
                Some(list) => {
                    let missing: u32 = list.iter().map(|r| r.2).sum();
                    rows.push(Row::note(format!("{} kinds of block, {missing} still missing", list.len())));
                    for (name, total, left) in list.into_iter().take(MAX_ROWS - 2) {
                        rows.push(Row::note(format!("{name}: {left} of {total} missing")));
                    }
                }
            }
        }
    }
    rows
}

// ---- layout ---------------------------------------------------------------------------

pub fn inside(rect: [f32; 4], at: [f32; 2]) -> bool {
    at[0] >= rect[0] && at[0] < rect[0] + rect[2] && at[1] >= rect[1] && at[1] < rect[1] + rect[3]
}

fn list_rect(size: [f32; 2]) -> [f32; 4] {
    let w = (size[0] - 2.0 * PAD).min(250.0);
    [(size[0] - w) / 2.0, TOP + PAD, w, (size[1] - TOP - 2.0 * PAD).max(ROW)]
}

fn scroll_limit(size: [f32; 2], count: usize) -> f32 {
    (count as f32 * ROW - (list_rect(size)[3] - 2.0 * PAD)).max(0.0)
}

/// The slider's track inside its row: the label takes the first half, the value the last 34.
pub fn slider_track(rect: [f32; 4]) -> [f32; 4] {
    [rect[0] + rect[2] * 0.5, rect[1] + rect[3] / 2.0 - 1.0, rect[2] * 0.5 - 36.0, 2.0]
}

/// Every widget of the menu at this size, back to front.
pub fn widgets(size: [f32; 2], game: &crate::game::Game<'_>) -> Vec<Widget> {
    let w = size[0].max(1.0);
    let mut out = Vec::new();
    let tab_w = ((w - 20.0 - PAD) / TABS.len() as f32).max(8.0);
    for i in 0..TABS.len() {
        out.push(Widget { rect: [PAD + i as f32 * tab_w, 2.0, tab_w - 2.0, TOP - 4.0], what: What::Tab(i) });
    }
    out.push(Widget { rect: [w - 18.0, 2.0, 14.0, TOP - 4.0], what: What::Close });
    let list = list_rect(size);
    let count = rows(game).len();
    let scrolled = menu().scroll.clamp(0.0, scroll_limit(size, count));
    for i in 0..count {
        let y = list[1] + PAD + i as f32 * ROW - scrolled;
        if y + ROW > list[1] + PAD && y < list[1] + list[3] - PAD {
            out.push(Widget { rect: [list[0] + PAD, y, list[2] - 2.0 * PAD, ROW], what: What::Row(i) });
        }
    }
    out
}

/// The topmost widget under the pointer.
pub fn hit(size: [f32; 2], game: &crate::game::Game<'_>, at: [f32; 2]) -> Option<Widget> {
    widgets(size, game).into_iter().rev().find(|w| inside(w.rect, at))
}

// ---- input ----------------------------------------------------------------------------

/// What a row's action does to the mod's state at once; what it cannot do without the game is
/// the request it answers with.
fn act(action: Action) -> Option<Request> {
    let mut st = m::state();
    match action {
        Action::None | Action::Load(_) | Action::Name => {}
        Action::Unload => {
            st.placed = None;
            st.hint.clear();
            st.target = None;
        }
        Action::Here => return Some(Request::Here),
        Action::Show => st.shown = !st.shown,
        Action::Full => m::show_full(&mut st),
        Action::Near => st.full = false,
        Action::Corner(which) => return Some(Request::Corner(which)),
        Action::Save => return Some(Request::Save),
        Action::Easy => st.easy_place = !st.easy_place,
        Action::Reach(value) => st.reach = value.clamp(2.0, 6.0),
        Action::Pick => return Some(Request::Pick),
        Action::LayerAll => st.layer = None,
        Action::LayerStep(step) => m::layer_step(&mut st, step),
        Action::Mode => st.mode = (st.mode + 1) % m::MODES.len(),
        Action::Opacity(value) => st.alpha = value.round().clamp(10.0, 90.0) as u8,
        Action::Radius(value) => st.radius = value.round().clamp(4.0, 48.0) as i32,
        Action::Through => st.through = !st.through,
        Action::Hints => st.hints = !st.hints,
    }
    None
}

/// The value of a slider row whose track is `rect`, with the pointer at `x`.
fn slide(rect: [f32; 4], x: f32, action: &Action) -> Option<Action> {
    let track = slider_track(rect);
    let fraction = ((x - track[0]) / track[2].max(1.0)).clamp(0.0, 1.0);
    Some(match action {
        Action::Reach(_) => Action::Reach(2.0 + fraction * 4.0),
        Action::Opacity(_) => Action::Opacity(10.0 + fraction * 80.0),
        Action::Radius(_) => Action::Radius(4.0 + fraction * 44.0),
        _ => return None,
    })
}

/// A press at `at`: a tab, the close button or a row. A slider starts following the pointer.
pub fn press(game: &crate::game::Game<'_>, size: [f32; 2], at: [f32; 2]) {
    let Some(widget) = hit(size, game, at) else {
        let mut me = menu();
        me.typing = false;
        me.typing_changed = true;
        return;
    };
    match widget.what {
        What::Tab(i) => {
            let mut me = menu();
            me.tab = i;
            me.scroll = 0.0;
            me.typing = false;
            me.typing_changed = true;
        }
        What::Close => menu().requests.push(Request::Close),
        What::Row(i) => {
            let Some(row) = rows(game).get(i).cloned() else {
                return;
            };
            let request = match row.kind {
                Kind::Slider => {
                    menu().drag = Some(i);
                    slide(widget.rect, at[0], &row.action).and_then(act)
                }
                Kind::Text => {
                    let mut me = menu();
                    me.typing = true;
                    me.typing_changed = true;
                    None
                }
                Kind::Button => {
                    let mut me = menu();
                    me.typing = false;
                    me.typing_changed = true;
                    match row.action {
                        Action::Load(name) => Some(Request::Load(name)),
                        other => act(other),
                    }
                }
                Kind::Note => None,
            };
            if let Some(request) = request {
                menu().requests.push(request);
            }
        }
    }
}

/// A held move at `at`: the slider being dragged follows the pointer.
pub fn drag(game: &crate::game::Game<'_>, size: [f32; 2], at: [f32; 2]) {
    let Some(i) = menu().drag else {
        return;
    };
    let Some(widget) = widgets(size, game).into_iter().find(|w| w.what == What::Row(i)) else {
        return;
    };
    let list = rows(game);
    let Some(row) = list.get(i) else {
        return;
    };
    if let Some(request) = slide(widget.rect, at[0], &row.action).and_then(act) {
        menu().requests.push(request);
    }
}

/// The wheel over the list.
pub fn wheel(size: [f32; 2], game: &crate::game::Game<'_>, amount: f32) {
    let limit = scroll_limit(size, rows(game).len());
    let mut me = menu();
    me.scroll = (me.scroll - amount * 12.0).clamp(0.0, limit);
}

/// A key press: true when the menu took it. Escape leaves the name field; with no field it is
/// not taken, so the game closes the menu.
pub fn press_key(key: &str) -> bool {
    if !menu().typing {
        return false;
    }
    if key == "key.keyboard.escape" {
        let mut me = menu();
        me.typing = false;
        me.typing_changed = true;
    } else if key == "key.keyboard.backspace" {
        m::state().save_name.pop();
    }
    true
}

/// A typed character, into the name a save writes.
pub fn type_char(c: char) {
    if !menu().typing || c.is_control() {
        return;
    }
    let mut st = m::state();
    if st.save_name.chars().count() < 32 && !matches!(c, '/' | '\\') {
        st.save_name.push(c);
    }
}

// ---- the screen, from the game's side ----------------------------------------------

/// Opens the menu over the world; false when no screen of a mod's own can open here.
pub fn open(game: &mut crate::game::Game<'_>) -> bool {
    let opened = game.native_mod_screen_open(m::ID);
    if opened {
        let mut me = menu();
        me.typing = false;
        me.typing_changed = true;
        me.drag = None;
    }
    opened
}

/// Once a tick: what the menu asked for, then easy place.
pub fn tick(game: &mut crate::game::Game<'_>) {
    let requests: Vec<Request> = std::mem::take(&mut menu().requests);
    let typing = menu().typing;
    let changed = std::mem::take(&mut menu().typing_changed);
    let ours = game.native_mod_screen() == Some(m::ID);
    for request in requests {
        let line = match request {
            Request::Close => {
                if ours {
                    game.native_mod_screen_close(m::ID);
                }
                None
            }
            Request::Load(name) => {
                let at = game.native_player().map(|p| m::feet([p.x, p.y, p.z])).unwrap_or([0; 3]);
                match m::load_file(&name, &m::folder().join(format!("{name}.litematic"))) {
                    Ok(s) => Some(m::install(s, at)),
                    Err(e) => Some(format!("Cannot load {name}: {e}")),
                }
            }
            Request::Here => {
                let at = game.native_player().map(|p| m::feet([p.x, p.y, p.z]));
                let mut st = m::state();
                match (st.placed.as_ref().map(|p| p.schematic.min), at) {
                    (Some(min), Some(at)) => {
                        st.origin = [at[0] - min[0], at[1] - min[1], at[2] - min[2]];
                        Some("Moved the schematic to your feet".to_owned())
                    }
                    _ => Some("Load a schematic first".to_owned()),
                }
            }
            Request::Corner(which) => {
                // The block under the crosshair when there is one, else the block at the feet.
                let at = game
                    .pick()
                    .map(|hit| hit.pos)
                    .or_else(|| game.native_player().map(|p| m::feet([p.x, p.y, p.z])));
                let Some(at) = at else { continue };
                let mut st = m::state();
                if which == 1 {
                    st.corner1 = Some(at);
                } else {
                    st.corner2 = Some(at);
                }
                Some(format!("Corner {which} is {} {} {}", at[0], at[1], at[2]))
            }
            Request::Save => {
                let name = m::state().save_name.clone();
                Some(match m::save(game, &name) {
                    Ok(line) => line,
                    Err(e) => format!("Cannot save: {e}"),
                })
            }
            Request::Pick => m::pick(game),
        };
        if let Some(line) = line {
            game.native_chat(&line);
        }
    }
    if changed && ours {
        game.native_mod_screen_typing(m::ID, typing);
    }
    m::tick(game);
}

/// `native_screen_render_post`: the menu, when it is the mod's own screen that is open.
pub fn screen(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
) {
    if screen.id != "mod" || game.native_mod_screen() != Some(m::ID) || !game.native_on(m::ID) {
        return;
    }
    let size = [batch.width, batch.height];
    let mut hud = Hud { game, batch };
    render(&mut hud, size, screen.mouse, game);
}

fn is_ours(game: &crate::game::Game<'_>, screen: &crate::game::native_hooks::NativeScreenView<'_>) -> bool {
    screen.id == "mod" && game.native_mod_screen() == Some(m::ID) && game.native_on(m::ID)
}

/// `native_screen_mouse_button_pressed_pre`.
pub fn mouse_pressed(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    button: i32,
    canceled: &mut bool,
) {
    if !is_ours(game, screen) {
        return;
    }
    *canceled = true;
    if button == 0 {
        press(game, [screen.rect[2], screen.rect[3]], screen.mouse);
    }
}

/// `native_screen_mouse_button_released_pre`.
pub fn mouse_released(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    canceled: &mut bool,
) {
    if !is_ours(game, screen) {
        return;
    }
    *canceled = true;
    menu().drag = None;
}

/// `native_screen_mouse_dragged_pre`.
pub fn mouse_dragged(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    canceled: &mut bool,
) {
    if !is_ours(game, screen) {
        return;
    }
    *canceled = true;
    drag(game, [screen.rect[2], screen.rect[3]], screen.mouse);
}

/// `native_screen_mouse_scrolled_pre`.
pub fn mouse_scrolled(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    scroll: [f64; 2],
    canceled: &mut bool,
) {
    if !is_ours(game, screen) {
        return;
    }
    *canceled = true;
    wheel([screen.rect[2], screen.rect[3]], game, scroll[1] as f32);
}

/// `native_screen_key_pressed_pre`.
pub fn key_pressed(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    key: &str,
    canceled: &mut bool,
) {
    if !is_ours(game, screen) {
        return;
    }
    *canceled = press_key(key);
}

/// `native_screen_char_typed_pre`.
pub fn char_typed(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    c: char,
    canceled: &mut bool,
) {
    if !is_ours(game, screen) {
        return;
    }
    *canceled = true;
    type_char(c);
}

// ---- drawing --------------------------------------------------------------------------

/// The menu at `size` with the pointer at `mouse`.
pub fn render(canvas: &mut impl Canvas, size: [f32; 2], mouse: [f32; 2], game: &crate::game::Game<'_>) {
    let w = size[0].max(1.0);
    let list = list_rect(size);
    let rows = rows(game);
    let tab = menu().tab;
    canvas.fill([0.0, 0.0, w, TOP], BACKDROP);
    canvas.fill([0.0, TOP - 1.0, w, 1.0], OUTLINE);
    canvas.fill(list, BACKDROP);
    canvas.fill([list[0], list[1], list[2], 1.0], ACCENT);
    canvas.fill([list[0], list[1] + list[3] - 1.0, list[2], 1.0], ACCENT);
    canvas.fill([list[0], list[1], 1.0, list[3]], ACCENT);
    canvas.fill([list[0] + list[2] - 1.0, list[1], 1.0, list[3]], ACCENT);
    for widget in widgets(size, game) {
        let [x, y, rw, rh] = widget.rect;
        let over = inside(widget.rect, mouse);
        let text_y = y + (rh - 9.0) / 2.0;
        match widget.what {
            What::Tab(i) => {
                if i == tab {
                    canvas.fill([x, y + rh - 2.0, rw, 2.0], ACCENT);
                }
                if over {
                    canvas.fill(widget.rect, HOVER);
                }
                let width = canvas.text_width(TABS[i]);
                canvas.text(TABS[i], [x + (rw - width) / 2.0, text_y], if i == tab { TEXT } else { DIM }, false);
            }
            What::Close => {
                if over {
                    canvas.fill(widget.rect, HOVER);
                }
                canvas.text("x", [x + 4.0, text_y], TEXT, false);
            }
            What::Row(i) => {
                let Some(row) = rows.get(i) else { continue };
                if over && row.kind != Kind::Note {
                    canvas.fill(widget.rect, HOVER);
                }
                let color = if row.kind == Kind::Note { DIM } else { TEXT };
                match row.kind {
                    Kind::Slider => {
                        let (min, max, value) = match row.action {
                            Action::Reach(v) => (2.0, 6.0, v),
                            Action::Opacity(v) => (10.0, 90.0, v),
                            Action::Radius(v) => (4.0, 48.0, v),
                            _ => continue,
                        };
                        let track = slider_track(widget.rect);
                        let fraction = ((value - min) / (max - min)).clamp(0.0, 1.0);
                        canvas.fill([track[0], track[1], track[2], 2.0], FIELD);
                        canvas.fill([track[0], track[1], track[2] * fraction, 2.0], ACCENT);
                        canvas.fill([track[0] + track[2] * fraction - 1.0, track[1] - 2.0, 2.0, 6.0], TEXT);
                        canvas.text(&row.label, [x + PAD, text_y], color, false);
                    }
                    Kind::Text => {
                        let typing = menu().typing;
                        canvas.fill([x + rw * 0.3, y + 1.0, rw * 0.7, rh - 2.0], FIELD);
                        canvas.fill([x + rw * 0.3, y + rh - 2.0, rw * 0.7, 1.0], if typing { ACCENT } else { OUTLINE });
                        canvas.text(&row.label, [x + PAD, text_y], color, false);
                        if typing {
                            canvas.text("_", [x + rw - 10.0, text_y], ACCENT, false);
                        }
                    }
                    Kind::Button | Kind::Note => {
                        canvas.text(&row.label, [x + PAD, text_y], color, false);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliders_map_the_pointer_to_their_range() {
        let rect = [10.0, 20.0, 200.0, 16.0];
        let track = slider_track(rect);
        assert_eq!(slide(rect, track[0], &Action::Reach(0.0)), Some(Action::Reach(2.0)));
        assert_eq!(slide(rect, track[0] + track[2], &Action::Reach(0.0)), Some(Action::Reach(6.0)));
        assert_eq!(slide(rect, track[0] + track[2] / 2.0, &Action::Opacity(0.0)), Some(Action::Opacity(50.0)));
        assert_eq!(slide(rect, 0.0, &Action::Radius(0.0)), Some(Action::Radius(4.0)));
        assert_eq!(slide(rect, 500.0, &Action::Radius(0.0)), Some(Action::Radius(48.0)));
        assert_eq!(slide(rect, 0.0, &Action::Mode), None);
    }

    #[test]
    fn the_list_scrolls_only_as_far_as_it_is_long() {
        let size = [400.0, 100.0];
        assert_eq!(scroll_limit(size, 3), 0.0);
        assert!(scroll_limit(size, 20) > 0.0);
    }

    #[test]
    fn typing_goes_into_the_save_name_only_while_the_field_has_the_keyboard() {
        reset();
        type_char('a');
        assert_eq!(m::state().save_name, "");
        // With no field focused the key is not taken, so the game closes the menu.
        assert!(!press_key("key.keyboard.escape"));
        menu().typing = true;
        for c in "home/1".chars() {
            type_char(c);
        }
        assert_eq!(m::state().save_name, "home1");
        assert!(press_key("key.keyboard.backspace"));
        assert_eq!(m::state().save_name, "home");
        assert!(press_key("key.keyboard.escape"));
        assert!(!menu().typing);
        assert!(!press_key("key.keyboard.escape"));
        m::state().save_name.clear();
    }
}
