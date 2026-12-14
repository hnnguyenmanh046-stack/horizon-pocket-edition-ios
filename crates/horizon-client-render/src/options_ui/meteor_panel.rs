//! Touch-friendly ClickGUI. Tiles keep their original NativeSetting indices, even
//! when filtered, moved, or paged. All mutations go back through the mod's hooks.
use super::{rgba, HudAtlas, HudBatch, Page, Settings};
use crate::mod_list::{NativeSetting as Row, NativeSettingValue as Value};
type Pt = (f32, f32);
type Rect = [f32; 4];
const CATS: [&str; 5] = ["Movement", "Render", "World", "Player", "HUD"];
const BAR: u32 = rgba(17, 16, 24, 248);
const TILE: u32 = rgba(28, 27, 37, 246);
const LIGHT: u32 = rgba(246, 244, 255, 255);
const MUTED: u32 = rgba(184, 179, 203, 255);
const THEMES: [u32; 4] = [
    rgba(144, 82, 228, 255),
    rgba(29, 153, 134, 255),
    rgba(57, 117, 223, 255),
    rgba(203, 61, 107, 255),
];
pub(super) fn index(page: Page, s: &Settings) -> Option<usize> {
    let Page::NativeMod(i) = page else { return None };
    let m = s.mods.installed.get(i)?;
    let rows = &m.native.as_ref()?.settings;
    (m.id == "meteor_lite"
        && rows.len() == 66
        && rows[0].label == "Category >"
        && rows[65].label == "All off")
        .then_some(i)
}
fn rows(s: &Settings, i: usize) -> &[Row] {
    s.mods
        .installed
        .get(i)
        .and_then(|m| m.native.as_ref())
        .map_or(&[], |p| p.settings.as_slice())
}
fn category(name: &str) -> usize {
    match name {
        "Fly" | "Speed" | "No fall" | "Noclip" | "Auto walk" | "Auto sprint" | "Glide" | "Jetpack"
        | "Hover" | "Low gravity" | "Auto jump" | "Auto sneak" => 0,
        "Fullbright (game)" | "Tracers" | "Player tracers" | "Chest ESP" | "Spawner ESP" | "Portal ESP"
        | "Redstone ESP" | "Trap ESP" | "Bed ESP" | "Cobweb ESP" | "Rail ESP" => 1,
        "Search" | "Waypoint" | "Death point" => 2,
        "Auto respawn" | "Auto mine" | "Auto attack" | "Auto tool" => 3,
        n if n.ends_with(" ESP") => 2,
        _ => 4,
    }
}
fn on(r: &Row) -> bool {
    matches!(&r.value, Value::Toggle(true))
}
fn title(r: &Row) -> String {
    if let Some(short) = match r.label.as_str() {
        "Fullbright (game)" => Some("Fullbright"),
        "Active modules" => Some("Active list"),
        "Nether coords" => Some("Nether XYZ"),
        "Health and food" => Some("HP & food"),
        "Distance walked" => Some("Distance"),
        "Speed readout" => Some("Speed HUD"),
        "Player tracers" => Some("Player lines"),
        "Low Y warning" => Some("Low Y"),
        _ => None,
    } {
        return short.into();
    }
    match &r.value {
        Value::Choice { options, index } => {
            let v = options.get(*index).map_or("", String::as_str);
            if v.is_empty() {
                r.label.clone()
            } else {
                format!("{}: {v}", r.label.trim_end_matches(" >"))
            }
        }
        _ => r.label.clone(),
    }
}
#[derive(Default)]
pub(super) struct Panel {
    tab: usize,
    query: String,
    first: usize,
    offset: [usize; 8],
    collapsed: [bool; 5],
    pos: [Option<Pt>; 5],
    drag: Option<(usize, Pt)>,
    front: Option<usize>,
    detail: Option<usize>,
    theme: usize,
    confirm: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Idle,
    Exit,
    Tab(usize),
    Reset,
    Color,
    Page(bool),
    Header(usize),
    Fold(usize),
    Toggle(usize),
    More(usize),
    Dismiss,
    Scroll(usize, bool),
    Letter(char),
    Erase,
    Clear,
    Confirm,
}
pub(super) enum Reply {
    None,
    Exit,
    Switch(usize),
}
struct Node {
    rect: Rect,
    bg: u32,
    fg: u32,
    text: String,
    hit: Hit,
    center: bool,
}
fn contains([x, y, w, h]: Rect, p: Pt) -> bool {
    p.0 >= x && p.1 >= y && p.0 < x + w && p.1 < y + h
}
#[derive(Default)]
struct Layout(Vec<Node>);
impl Layout {
    fn add(&mut self, rect: Rect, bg: u32, fg: u32, text: impl Into<String>, hit: Hit) {
        self.0.push(Node {
            rect,
            bg,
            fg,
            text: text.into(),
            hit,
            center: true,
        });
    }
    fn left(&mut self, rect: Rect, bg: u32, fg: u32, text: impl Into<String>, hit: Hit) {
        self.add(rect, bg, fg, text, hit);
        self.0.last_mut().unwrap().center = false;
    }
    fn bg(&mut self, r: Rect, c: u32) {
        self.add(r, c, LIGHT, "", Hit::Idle);
    }
    fn hit(&self, p: Pt) -> Option<&Node> {
        self.0.iter().rev().find(|n| contains(n.rect, p))
    }
}
fn columns(w: f32) -> usize {
    (((w - 6.) / 101.) as usize).clamp(1, 5)
}
impl Panel {
    pub(super) fn reopen(&mut self) {
        self.detail = None;
        self.confirm = false;
        self.drag = None;
        self.tab = 0;
        self.query.clear();
        self.first = 0;
    }
    pub(super) fn release(&mut self) {
        self.drag = None;
    }
    pub(super) fn searching(&self) -> bool {
        self.tab == 3 && self.detail.is_none()
    }
    pub(super) fn type_in(&mut self, s: &str) {
        for c in s.chars().filter(|c| c.is_ascii_alphanumeric()) {
            if self.query.len() < 22 {
                self.query.push(c.to_ascii_lowercase());
            }
        }
        self.offset[7] = 0;
    }
    pub(super) fn erase(&mut self) {
        self.query.pop();
        self.offset[7] = 0;
    }
    pub(super) fn dismiss(&mut self) -> bool {
        if self.detail.take().is_some() || self.confirm {
            self.confirm = false;
            true
        } else if self.tab != 0 {
            self.tab = 0;
            true
        } else {
            false
        }
    }
    fn list(&mut self, l: &mut Layout, r: &[Row], ids: &[usize], slot: usize, [x, y, w, h]: Rect) {
        let accent = THEMES[self.theme];
        let row = 16.;
        let count = ids.len();
        let paginate = count as f32 * row > h;
        let visible = (((h - if paginate { 17. } else { 0. }) / row).floor() as usize).max(1);
        let start = self.offset[slot].min(count.saturating_sub(visible));
        self.offset[slot] = start;
        if ids.is_empty() {
            l.add([x, y, w, 16.], TILE, MUTED, "No matches", Hit::Idle);
        }
        for (n, &j) in ids.iter().skip(start).take(visible).enumerate() {
            let b = &r[j];
            let yy = y + n as f32 * row;
            let enabled = on(b);
            let has_detail = (4..61).contains(&j);
            let width = w - if has_detail { 17. } else { 0. };
            let bg = if enabled { accent } else { TILE };
            l.left(
                [x, yy, width, row],
                bg,
                LIGHT,
                title(b),
                if j == 65 { Hit::Confirm } else { Hit::Toggle(j) },
            );
            if has_detail {
                l.add(
                    [x + width, yy, 17., row],
                    bg,
                    if enabled { LIGHT } else { MUTED },
                    ">",
                    Hit::More(j),
                );
            }
        }
        if paginate {
            let yy = y + row * visible as f32;
            l.add([x, yy, 23., 17.], BAR, LIGHT, "^", Hit::Scroll(slot, false));
            l.add(
                [x + 23., yy, w - 46., 17.],
                BAR,
                MUTED,
                format!("{}-{}/{}", start + 1, (start + visible).min(count), count),
                Hit::Idle,
            );
            l.add(
                [x + w - 23., yy, 23., 17.],
                BAR,
                LIGHT,
                "v",
                Hit::Scroll(slot, true),
            );
        }
    }
    fn layout(&mut self, r: &[Row], (w, h): Pt) -> Layout {
        let mut l = Layout::default();
        if r.len() != 66 {
            return l;
        }
        let accent = THEMES[self.theme];
        let active = (4..61).filter(|&j| on(&r[j])).count();
        let bar_w = (w - 8.).min(434.);
        let left = ((w - bar_w) / 2.).floor();
        let brand = if w >= 405. { 75. } else { 21. };
        l.bg([left, 4., bar_w, 20.], BAR);
        l.add(
            [left, 4., brand, 20.],
            accent,
            LIGHT,
            if brand > 25. { "METEOR" } else { "M" },
            Hit::Tab(0),
        );
        let tw = (bar_w - brand - 22.) / 4.;
        for (i, t) in [
            "Modules".into(),
            format!("Active {active}"),
            "Config".into(),
            "Search".into(),
        ]
        .into_iter()
        .enumerate()
        {
            let x = left + brand + tw * i as f32;
            l.add(
                [x, 4., tw, 20.],
                if self.tab == i { TILE } else { BAR },
                if self.tab == i { LIGHT } else { MUTED },
                t,
                Hit::Tab(i),
            );
            if self.tab == i {
                l.bg([x, 22., tw, 2.], accent);
            }
        }
        l.add([left + bar_w - 22., 4., 22., 20.], BAR, LIGHT, "X", Hit::Exit);
        let top = 31.;
        let bottom = h - 25.;
        match self.tab {
            0 => {
                let n = columns(w);
                self.first = self.first.min(5 - n);
                let cw = ((w - 6.) / n as f32 - 5.).floor().min(131.);
                let x0 = (w - (cw + 5.) * n as f32 + 5.) * 0.5;
                let mut order: Vec<_> = (self.first..self.first + n).collect();
                order.sort_by_key(|i| Some(*i) == self.front);
                for c in order {
                    let ids: Vec<_> = (4..61).filter(|&j| category(&r[j].label) == c).collect();
                    let (x, y) = self.pos[c].unwrap_or((x0 + (c - self.first) as f32 * (cw + 5.), top));
                    let x = x.clamp(1., (w - cw - 1.).max(1.)).floor();
                    let y = y.clamp(27., (bottom - 54.).max(27.)).floor();
                    let height = if self.collapsed[c] {
                        0.
                    } else {
                        (bottom - y - 19.).min(ids.len() as f32 * 16.)
                    };
                    l.bg([x - 1., y - 1., cw + 2., 21. + height], rgba(5, 4, 9, 220));
                    l.left([x, y, cw - 18., 19.], BAR, LIGHT, CATS[c], Hit::Header(c));
                    l.add(
                        [x + cw - 18., y, 18., 19.],
                        BAR,
                        MUTED,
                        if self.collapsed[c] { "+" } else { "-" },
                        Hit::Fold(c),
                    );
                    l.bg([x, y, cw, 1.5], accent);
                    if !self.collapsed[c] {
                        self.list(&mut l, r, &ids, c, [x, y + 19., cw, height]);
                    }
                }
                if n < 5 {
                    l.add([5., h - 21., 28., 17.], BAR, LIGHT, "<", Hit::Page(false));
                    l.add([w - 33., h - 21., 28., 17.], BAR, LIGHT, ">", Hit::Page(true));
                }
                l.add(
                    [w / 2. - 69., h - 21., 78., 17.],
                    BAR,
                    MUTED,
                    "Reset layout",
                    Hit::Reset,
                );
                l.add(
                    [w / 2. + 11., h - 21., 58., 17.],
                    accent,
                    LIGHT,
                    "Theme",
                    Hit::Color,
                );
            }
            1 | 2 => {
                let ww = 202f32.min(w - 12.);
                let x = (w - ww) * 0.5;
                let ids: Vec<usize> = if self.tab == 1 {
                    (4..61).filter(|&j| on(&r[j])).collect()
                } else {
                    vec![1, 2, 3, 4, 61, 62, 63, 64, 65]
                };
                l.left(
                    [x, top, ww, 18.],
                    accent,
                    LIGHT,
                    if self.tab == 1 {
                        "Enabled modules"
                    } else {
                        "Settings & profiles"
                    },
                    Hit::Idle,
                );
                self.list(&mut l, r, &ids, self.tab + 4, [x, top + 18., ww, h - top - 23.]);
            }
            _ => {
                let ww = 258f32.min(w - 10.);
                let x = (w - ww) * 0.5;
                l.left(
                    [x, top, ww - 55., 18.],
                    BAR,
                    LIGHT,
                    format!("Find: {}_", self.query),
                    Hit::Idle,
                );
                l.add([x + ww - 55., top, 55., 18.], accent, LIGHT, "Clear", Hit::Clear);
                let ids: Vec<_> = (4..61)
                    .filter(|&j| {
                        r[j].label
                            .to_ascii_lowercase()
                            .replace(' ', "")
                            .contains(&self.query)
                    })
                    .collect();
                let kh = ((h - 95.) / 3.).clamp(12., 18.);
                let ky = h - 3. * kh - 3.;
                self.list(&mut l, r, &ids, 7, [x, top + 19., ww, (ky - top - 21.).max(33.)]);
                for (n, letters) in ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM<"].iter().enumerate() {
                    let kw = ww / 10.;
                    let x = (w - letters.len() as f32 * kw) / 2.;
                    for (u, ch) in letters.chars().enumerate() {
                        l.add(
                            [x + kw * u as f32, ky + n as f32 * kh, kw - 1., kh - 1.],
                            TILE,
                            LIGHT,
                            ch.to_string(),
                            if ch == '<' { Hit::Erase } else { Hit::Letter(ch) },
                        );
                    }
                }
            }
        }
        if self.confirm || self.detail.is_some() {
            l.add([0., 0., w, h], rgba(0, 0, 0, 176), LIGHT, "", Hit::Dismiss);
            let ww = 196f32.min(w - 14.);
            let x = (w - ww) / 2.;
            let y = (h - 90.) * 0.5;
            l.bg([x - 2., y - 2., ww + 4., 94.], BAR);
            if self.confirm {
                l.add([x, y, ww, 29.], TILE, LIGHT, "Disable all modules?", Hit::Idle);
                l.add(
                    [x, y + 30., ww, 28.],
                    accent,
                    LIGHT,
                    "Disable all",
                    Hit::Toggle(65),
                );
                l.add([x, y + 59., ww, 30.], BAR, LIGHT, "Cancel", Hit::Dismiss);
            } else if let Some(j) = self.detail {
                let b = &r[j];
                let name = b.label.as_str();
                l.left([x, y, ww - 21., 20.], accent, LIGHT, name, Hit::Idle);
                l.add([x + ww - 21., y, 21., 20.], accent, LIGHT, "X", Hit::Dismiss);
                l.add(
                    [x, y + 21., ww, 22.],
                    TILE,
                    LIGHT,
                    if on(b) { "Enabled: ON" } else { "Enabled: OFF" },
                    Hit::Toggle(j),
                );
                let setting = match name {
                    "Fly" => Some(1),
                    "Speed" => Some(2),
                    "Waypoint" => Some(61),
                    n if n.ends_with("ESP") || n == "Search" => Some(3),
                    _ => None,
                };
                if let Some(k) = setting {
                    l.add([x, y + 44., ww, 22.], TILE, LIGHT, title(&r[k]), Hit::Toggle(k));
                } else {
                    l.add([x, y + 44., ww, 22.], BAR, MUTED, CATS[category(name)], Hit::Idle);
                }
                l.add([x, y + 68., ww, 21.], BAR, LIGHT, "Done", Hit::Dismiss);
            }
        }
        l
    }
    pub(super) fn press(
        &mut self,
        s: &Settings,
        i: usize,
        size: Pt,
        p: Pt,
        drag: bool,
        right: bool,
    ) -> Reply {
        if drag {
            if let Some((c, (dx, dy))) = self.drag {
                self.pos[c] = Some((p.0 - dx, p.1 - dy));
            }
            return Reply::None;
        }
        self.drag = None;
        let layout = self.layout(rows(s, i), size);
        let Some(n) = layout.hit(p) else {
            return Reply::None;
        };
        match n.hit {
            Hit::Idle => {}
            Hit::Exit => {
                self.reopen();
                return Reply::Exit;
            }
            Hit::Dismiss => {
                self.dismiss();
            }
            Hit::Tab(t) => {
                self.tab = t;
                if t == 3 {
                    self.query.clear();
                    self.offset[7] = 0;
                }
            }
            Hit::Reset => {
                let theme = self.theme;
                *self = Self::default();
                self.theme = theme;
            }
            Hit::Color => self.theme = (self.theme + 1) % THEMES.len(),
            Hit::Page(next) => {
                self.first = if next {
                    (self.first + columns(size.0)).min(5 - columns(size.0))
                } else {
                    self.first.saturating_sub(columns(size.0))
                };
                self.pos = [None; 5];
            }
            Hit::Header(c) if !right => {
                self.front = Some(c);
                self.drag = Some((c, (p.0 - n.rect[0], p.1 - n.rect[1])));
            }
            Hit::Header(c) | Hit::Fold(c) => self.collapsed[c] = !self.collapsed[c],
            Hit::Toggle(j) if right && (4..61).contains(&j) => self.detail = Some(j),
            Hit::Toggle(j) => {
                self.confirm = false;
                return Reply::Switch(j);
            }
            Hit::More(j) => self.detail = Some(j),
            Hit::Confirm => self.confirm = true,
            Hit::Scroll(c, down) => {
                self.offset[c] = if down {
                    self.offset[c].saturating_add(3)
                } else {
                    self.offset[c].saturating_sub(3)
                };
            }
            Hit::Letter(ch) => self.type_in(&ch.to_string()),
            Hit::Clear => {
                self.query.clear();
                self.offset[7] = 0;
            }
            Hit::Erase => self.erase(),
        }
        Reply::None
    }
    pub(super) fn wheel(&mut self, s: &Settings, i: usize, size: Pt, p: Pt, amount: f32) {
        if self.confirm || self.detail.is_some() || amount == 0. {
            return;
        }
        let layout = self.layout(rows(s, i), size);
        let Some(n) = layout.hit(p) else {
            return;
        };
        let c = if self.tab != 0 {
            self.tab + 4
        } else {
            match n.hit {
                Hit::Header(c) | Hit::Fold(c) | Hit::Scroll(c, _) => c,
                Hit::Toggle(j) | Hit::More(j) => category(&rows(s, i)[j].label),
                _ => return,
            }
        };
        self.offset[c] = if amount < 0. {
            self.offset[c].saturating_add(1)
        } else {
            self.offset[c].saturating_sub(1)
        };
    }
    pub(super) fn paint(&mut self, s: &Settings, i: usize, b: &mut HudBatch, a: &HudAtlas, p: Pt) {
        let layout = self.layout(rows(s, i), (b.width, b.height));
        let hot = layout.0.iter().rposition(|n| contains(n.rect, p));
        for (idx, n) in layout.0.iter().enumerate() {
            let [x, y, w, h] = n.rect;
            b.fill(a, x, y, w, h, n.bg);
            if hot == Some(idx) && !matches!(n.hit, Hit::Idle | Hit::Dismiss) {
                b.fill(a, x, y, w, h, rgba(255, 255, 255, 33));
            }
            if n.text.is_empty() {
                continue;
            }
            let icon = if let Hit::Header(c) = n.hit {
                // Small pixel glyphs drawn with the GUI's white sprite, no asset dependency.
                let bits: [u8; 7] = [
                    [36, 18, 9, 4, 9, 18, 36],
                    [0, 28, 34, 73, 34, 28, 0],
                    [8, 54, 65, 73, 73, 54, 8],
                    [28, 28, 28, 0, 62, 127, 99],
                    [127, 65, 93, 65, 87, 65, 127],
                ][c];
                for (j, bits) in bits.iter().enumerate() {
                    for k in 0..7 {
                        if bits & (64 >> k) != 0 {
                            b.fill(
                                a,
                                x + 5. + k as f32,
                                y + 6. + j as f32,
                                1.,
                                1.,
                                THEMES[self.theme],
                            );
                        }
                    }
                }
                12.
            } else {
                0.
            };
            let padding = if n.center { 2. } else { 5. };

            let mut t = n.text.as_str();
            while !t.is_empty() && HudBatch::text_width(a, t) > w - 2. * padding - icon {
                t = &t[..t.char_indices().next_back().unwrap().0];
            }
            let dx = if n.center {
                (w - HudBatch::text_width(a, t)) * 0.5
            } else {
                padding + icon
            };
            b.text(a, t, (x + dx).floor(), (y + (h - 8.) * 0.5).floor(), n.fg, false);
        }
    }
}
