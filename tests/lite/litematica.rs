//! Host-side logic checks for Litematica Lite with a minimal fake Game. Not an iOS or mixin
//! integration build. Run from the repository root:
//!
//! ```sh
//! rustc --edition=2021 --test tests/lite/litematica.rs -o /tmp/litematica-smoke
//! /tmp/litematica-smoke --test-threads=1
//! ```
#![allow(dead_code, unused_variables)]
extern crate self as horizon_client;
extern crate self as mod_api;
extern crate self as glam;
extern crate self as flate2;

// flate2's gzip, as a pass-through: the tests write and read their own files.
struct Compression;
impl Compression {
    fn default() -> Compression {
        Compression
    }
}
mod write {
    pub struct GzEncoder<W: std::io::Write>(W);
    impl<W: std::io::Write> GzEncoder<W> {
        pub fn new(inner: W, _level: super::Compression) -> Self {
            Self(inner)
        }
        pub fn finish(self) -> std::io::Result<W> {
            Ok(self.0)
        }
    }
    impl<W: std::io::Write> std::io::Write for GzEncoder<W> {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.write(bytes)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.0.flush()
        }
    }
}
mod read {
    pub struct GzDecoder<'a>(&'a [u8]);
    impl<'a> GzDecoder<'a> {
        pub fn new(bytes: &'a [u8]) -> Self {
            Self(bytes)
        }
    }
    impl std::io::Read for GzDecoder<'_> {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            self.0.read(out)
        }
    }
}

struct Mat4;
impl Mat4 {
    const IDENTITY: Mat4 = Mat4;
}

#[derive(Clone, Copy)]
pub enum InteractionAttempt {
    Press,
    Held,
}
pub mod first_person {
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum Hand { Main, Off }
}
#[derive(Clone, Copy)]
pub enum RenderLevelStage {
    AfterLevel,
}
#[derive(Clone, Copy)]
pub enum WorldDepth {
    ThroughWalls,
    Tested,
}
#[derive(Clone)]
pub struct WorldLine {
    pub from: [f64; 3],
    pub to: [f64; 3],
    pub color: u32,
    pub width: f32,
    pub depth: WorldDepth,
}
impl WorldLine {
    pub fn new(from: [f64; 3], to: [f64; 3], color: u32, width: f32, depth: WorldDepth) -> WorldLine {
        WorldLine { from, to, color, width, depth }
    }
}

mod hud {
    pub struct HudBatch {
        pub width: f32,
        pub height: f32,
    }
}
mod extras {
    #[derive(Clone, Copy)]
    pub enum Corner {
        TopLeft,
    }
}
mod extras_hud {
    use super::extras::Corner;
    #[derive(Default)]
    pub struct Corners;
    impl Corners {
        pub fn place(&mut self, _corner: Corner, _w: f32, _h: f32) -> (f32, f32) {
            (0.0, 0.0)
        }
    }
}
mod options_ui {
    pub enum Page {
        NativeMod(usize),
    }
}
mod world_geometry {
    #[derive(Clone, Copy, Default)]
    pub struct Vertex {
        pub pos: [f32; 3],
        pub uv: [f32; 2],
        pub layer: u32,
        pub color: u32,
        pub light: u32,
        pub normal: [i8; 4],
        pub glint_uv: [f32; 2],
    }
    pub struct Usage {
        pub lines: u32,
        pub line_capacity: u32,
    }
    #[derive(Default)]
    pub struct WorldGeometry {
        pub camera: [f64; 3],
        pub lines: Vec<mod_api::WorldLine>,
        pub faces: usize,
    }
    impl WorldGeometry {
        pub fn camera(&self) -> [f64; 3] {
            self.camera
        }
        pub fn usage(&self) -> Usage {
            Usage { lines: self.lines.len() as u32, line_capacity: 500 }
        }
        pub fn schematic_room(&self) -> usize {
            65_536 - self.faces
        }
        pub fn schematic_faces(&mut self, vertices: &[Vertex], _through: bool) -> bool {
            self.faces += vertices.len() / 4;
            true
        }
        pub fn lines(&mut self, lines: &[mod_api::WorldLine]) -> Result<(), ()> {
            if self.lines.len() + lines.len() > 500 {
                return Err(());
            }
            self.lines.extend_from_slice(lines);
            Ok(())
        }
    }
}

mod game {
    use super::{extras::Corner, hud::HudBatch, options_ui::Page, world_geometry::Vertex};
    use std::collections::{BTreeMap, HashSet};
    use std::marker::PhantomData;
    use std::sync::Arc;

    #[derive(Default, PartialEq, Clone, Copy)]
    pub enum Screen {
        #[default]
        Playing,
        Options,
        Mod,
    }

    pub mod native_hooks {
        use std::marker::PhantomData;
        pub struct NativeScreenView<'a> {
            pub id: &'static str,
            pub rect: [f32; 4],
            pub mouse: [f32; 2],
            pub marker: PhantomData<&'a ()>,
        }
        pub struct NativeMod {
            pub id: String,
            pub title: String,
            pub description: String,
            pub keys: Vec<[String; 3]>,
        }
    }

    /// As in the game: the fields the mod reads are crate-visible, `inside` is the module's own.
    #[derive(Clone, Copy)]
    pub struct Hit {
        pub pos: [i32; 3],
        pub face: [i32; 3],
        pub point: [f64; 3],
        inside: bool,
    }

    #[derive(Default)]
    struct World {
        solid: HashSet<[i32; 3]>,
    }
    impl World {
        /// 0 is air, 1 stone, 2 oak stairs facing north.
        fn block(&self, x: i32, y: i32, z: i32) -> i32 {
            match self.solid.get(&[x, y, z]) {
                Some(_) => 1,
                None => 0,
            }
        }
        fn loaded(&self, _x: i32, _z: i32) -> bool {
            true
        }
    }

    #[derive(Clone)]
    struct Known {
        name: String,
        properties: BTreeMap<String, String>,
    }
    #[derive(Clone, Copy, Default)]
    struct Registry;
    impl Registry {
        fn state(&self, id: i32) -> Option<Known> {
            let properties = |pairs: &[(&str, &str)]| {
                pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>()
            };
            match id {
                0 => Some(Known { name: "minecraft:air".into(), properties: properties(&[]) }),
                1 => Some(Known { name: "minecraft:stone".into(), properties: properties(&[]) }),
                2 => Some(Known {
                    name: "minecraft:oak_stairs".into(),
                    properties: properties(&[("facing", "north"), ("half", "bottom")]),
                }),
                _ => None,
            }
        }
        fn default_state(&self, name: &str) -> Option<i32> {
            match name {
                "minecraft:air" => Some(0),
                "minecraft:stone" => Some(1),
                "minecraft:oak_stairs" => Some(2),
                _ => None,
            }
        }
        fn id(&self, state: &Known) -> Option<i32> {
            self.default_state(&state.name)
        }
    }

    #[derive(Default)]
    struct Tables;
    impl Tables {
        fn opaque_cube(&self, _state: i32) -> bool {
            true
        }
    }

    #[derive(Default)]
    struct Assets {
        registry: Registry,
    }
    #[derive(Default)]
    struct Context {
        tables: Tables,
    }
    #[derive(Default)]
    struct Pack {
        assets: Assets,
        context: Context,
    }

    struct BlockFacts {
        item: Arc<str>,
        replaceable: bool,
    }
    #[derive(Default)]
    struct Facts;
    impl Facts {
        fn get(&self, id: i32) -> BlockFacts {
            BlockFacts {
                item: match id {
                    1 => "minecraft:stone",
                    2 => "minecraft:oak_stairs",
                    _ => "minecraft:air",
                }
                .into(),
                replaceable: id == 0,
            }
        }
        fn is_air(&self, id: i32) -> bool {
            id == 0
        }
    }
    #[derive(Default)]
    struct Res {
        facts: Facts,
    }
    impl Res {
        fn facts(&self) -> &Facts {
            &self.facts
        }
    }

    struct Stack {
        item: Arc<str>,
    }
    #[derive(Default)]
    struct Dimensions {
        eye_height: f32,
    }
    #[derive(Default)]
    struct Body {
        dimensions: Dimensions,
    }
    struct Player {
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
        dimension: &'static str,
    }

    #[derive(Default)]
    pub struct Game<'a> {
        screen: Screen,
        selected: usize,
        creative: bool,
        forced_hit: Option<Hit>,
        world: World,
        res: Res,
        pack: Pack,
        player: Option<Body>,
        at: [f64; 3],
        yaw: f32,
        pitch: f32,
        stacks: Vec<Stack>,
        mod_screen: Option<String>,
        chat: Vec<String>,
        uses: u32,
        held_use: bool,
        targeted: bool,
        place_hold_face: Option<[i32; 3]>,
        aim_face: [i32; 3],
        pick: Option<[i32; 3]>,
        marker: PhantomData<&'a ()>,
    }

    impl Game<'_> {
        fn native_on(&self, _id: &str) -> bool {
            true
        }
        fn native_chat(&mut self, line: &str) {
            self.chat.push(line.into());
        }
        fn native_player(&self) -> Option<Player> {
            Some(Player {
                x: self.at[0],
                y: self.at[1],
                z: self.at[2],
                yaw: self.yaw,
                pitch: self.pitch,
                dimension: "minecraft:overworld",
            })
        }
        fn native_corner_shown(&self, _corner: Corner) -> bool {
            true
        }
        fn native_text_width(&self, _batch: &HudBatch, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
        }
        fn native_fill(&self, _batch: &mut HudBatch, _rect: [f32; 4], _argb: u32) {}
        fn native_text(&self, _batch: &mut HudBatch, _text: &str, _at: [f32; 2], _argb: u32, _shadow: bool) {}
        fn native_mod_key(&self, _id: &str, _name: &str, default: &str) -> String {
            default.into()
        }
        fn native_mod_screen(&self) -> Option<&str> {
            self.mod_screen.as_deref().filter(|_| self.screen == Screen::Mod)
        }
        fn native_mod_screen_open(&mut self, id: &str) -> bool {
            if self.screen != Screen::Playing {
                return false;
            }
            self.mod_screen = Some(id.into());
            self.screen = Screen::Mod;
            true
        }
        fn native_mod_screen_close(&mut self, id: &str) {
            if self.native_mod_screen() == Some(id) {
                self.mod_screen = None;
                self.screen = Screen::Playing;
            }
        }
        fn native_mod_screen_typing(&mut self, _id: &str, _typing: bool) {}
        fn native_playing(&self) -> bool {
            self.screen == Screen::Playing
        }
        fn native_mapping(&self, name: &str) -> Option<(bool, String)> {
            (name == "key.use").then(|| (self.held_use, "key.mouse.right".to_owned()))
        }
        fn entity_targeted(&self) -> bool {
            self.targeted
        }
        fn native_give(&mut self, item: &str, _count: u32) -> Result<(), String> {
            if self.stacks.len() < 9 {
                self.stacks.push(Stack { item: item.into() });
            }
            Ok(())
        }
        fn stack_in(&self, slot: usize) -> Option<&Stack> {
            self.stacks.get(slot)
        }
        fn select_hotbar_slot(&mut self, slot: u8) -> Result<(), String> {
            self.selected = slot as usize;
            Ok(())
        }
        fn remote_use(&mut self, attempt: super::InteractionAttempt) {
            self.uses += 1;
            if self.targeted || matches!(attempt, super::InteractionAttempt::Held) && self.place_hold_face.is_some_and(|face| face != self.aim_face) { return; }
            litematica_lite::easy_place_before(self, super::first_person::Hand::Main);
            if let Some(hit) = &self.forced_hit {
                let at = [hit.pos[0] + hit.face[0], hit.pos[1] + hit.face[1], hit.pos[2] + hit.face[2]];
                self.world.solid.insert(at);
                self.place_hold_face.get_or_insert(self.aim_face);
            }
            let _ = litematica_lite::easy_place_restore(self, true);
        }
        fn pick(&self) -> Option<Hit> {
            self.pick.map(|pos| Hit {
                pos,
                face: [0, 1, 0],
                point: [f64::from(pos[0]) + 0.5, f64::from(pos[1]) + 1.0, f64::from(pos[2]) + 0.5],
                inside: false,
            })
        }
        fn block_model_vertices(
            &self,
            _state: i32,
            _seed: i64,
            _m: super::Mat4,
            _light: u32,
            _diffuse: bool,
            out: &mut Vec<Vertex>,
        ) {
            // One top face of a full cube.
            for [x, z] in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
                out.push(Vertex { pos: [x, 1.0, z], uv: [x, z], color: 0xFFFF_FFFF, ..Default::default() });
            }
        }
        fn native_settings_refresh(&mut self, _index: usize) {}
        fn open_options_at(&mut self, _from_title: bool, _page: Page) {}
    }

    pub mod litematica_lite {
        include!("../../native-mods/litematica_lite/mixins/litematica_lite/runtime.rs");
    }
    pub mod litematica_lite_menu {
        include!("../../native-mods/litematica_lite/mixins/litematica_lite/menu.rs");
    }
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/command.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/commands.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/list.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/settings.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/click.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/key.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/tick.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/screen.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/mouse.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/release.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/drag.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/scroll.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/keys.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/chars.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/hud.rs");
    include!("../../native-mods/litematica_lite/mixins/litematica_lite/render.rs");

    /// A flat world of stone at y = 63, the player standing on it and looking south.
    fn sandbox() -> Game<'static> {
        let folder = std::env::temp_dir().join("litematica-lite-smoke");
        let _ = std::fs::create_dir_all(&folder);
        std::env::set_current_dir(&folder).expect("a scratch folder to run in");
        let mut g = Game::default();
        for x in -8..=8 {
            for z in -8..=8 {
                g.world.solid.insert([x, 63, z]);
            }
        }
        g.at = [0.5, 64.0, 0.5];
        g.player = Some(Body { dimensions: Dimensions { eye_height: 1.62 } });
        litematica_lite_menu::reset();
        {
            let mut st = litematica_lite::state();
            st.placed = None;
            st.origin = [0; 3];
            st.radius = 24;
            st.full = false;
            st.through = false;
            st.simplified = false;
            st.shown = false;
            st.mode = 0;
            st.alpha = 45;
            st.layer = None;
            st.hints = true;
            st.hint.clear();
            st.summary.clear();
            st.easy_place = false;
            st.reach = 4.5;
            st.target = None;
            st.note.clear();
            st.corner1 = None;
            st.corner2 = None;
            st.save_name.clear();
        }
        g
    }

    /// Two stone blocks in a row, four and five blocks south of the player.
    fn load_two_blocks() {
        let palette = vec![
            ("minecraft:air".to_owned(), Vec::new()),
            ("minecraft:stone".to_owned(), Vec::new()),
        ];
        let bytes = litematica_lite::encode("Pair", "tests", [1, 1, 2], &palette, &[1, 1]);
        let schematic = litematica_lite::parse("Pair", &bytes).expect("the written schematic reads");
        litematica_lite::install(schematic, [0, 64, 3]);
    }

    fn run(g: &mut Game, line: &str) {
        let mut ran = false;
        litematica_lite_command(g, line, &mut ran);
        assert!(ran, "{line}");
    }

    #[test]
    fn the_menu_opens_with_its_key_and_takes_a_click() {
        use litematica_lite as m;
        use litematica_lite_menu::{menu, widgets, What};
        let mut g = sandbox();
        litematica_lite_key(&mut g, m::MENU_KEY, true);
        assert_eq!(g.native_mod_screen(), Some(m::ID));
        litematica_lite_key(&mut g, m::MENU_KEY, true);
        assert_eq!(g.native_mod_screen(), None);
        litematica_lite_key(&mut g, "key.keyboard.x", true);
        assert_eq!(g.native_mod_screen(), None);
        run(&mut g, "schem menu");
        assert_eq!(g.native_mod_screen(), Some(m::ID));
        // The screen draws over the world and a click on a tab is its own.
        let view = native_hooks::NativeScreenView {
            id: "mod",
            rect: [0.0, 0.0, 400.0, 300.0],
            mouse: [0.0, 0.0],
            marker: PhantomData,
        };
        let mut batch = HudBatch { width: 400.0, height: 300.0 };
        litematica_lite_screen(&g, &mut batch, &view);
        let tab = widgets([400.0, 300.0], &g).into_iter().find(|w| w.what == What::Tab(2)).unwrap().rect;
        let view = native_hooks::NativeScreenView { mouse: [tab[0] + 2.0, tab[1] + 2.0], ..view };
        let mut canceled = false;
        let _ = litematica_lite_mouse(&g, &view, 0, &mut canceled);
        assert!(canceled);
        assert_eq!(menu().tab, 2);
        // The close button asks the next tick to close the menu.
        let close = widgets([400.0, 300.0], &g).into_iter().find(|w| w.what == What::Close).unwrap().rect;
        let view = native_hooks::NativeScreenView { mouse: [close[0] + 2.0, close[1] + 2.0], ..view };
        let _ = litematica_lite_mouse(&g, &view, 0, &mut canceled);
        litematica_lite_tick(&mut g);
        assert_eq!(g.native_mod_screen(), None);
    }

    #[test]
    fn easy_place_runs_on_real_held_use_repeats_and_restores_the_hit() {
        use litematica_lite as m;
        let mut g = sandbox();
        load_two_blocks();
        g.stacks = vec![Stack { item: "minecraft:dirt".into() }, Stack { item: "minecraft:stone".into() }];
        m::state().easy_place = true;
        g.held_use = true;
        g.aim_face = [0, 1, 0];
        g.pitch = 20.5;
        g.remote_use(super::InteractionAttempt::Press);
        assert_eq!(g.uses, 1);
        assert_eq!(g.selected, 1);
        assert!(g.world.solid.contains(&[0, 64, 3]), "{:?}", g.world.solid);
        assert!(g.forced_hit.is_none());
        // Changing the held face blocks repeat placement; returning to it re-enters the real
        // use path and places the next schematic block without a tick timer.
        g.aim_face = [1, 0, 0];
        g.remote_use(super::InteractionAttempt::Held);
        assert_eq!(g.uses, 2);
        assert!(!g.world.solid.contains(&[0, 64, 4]));
        g.aim_face = [0, 1, 0];
        g.remote_use(super::InteractionAttempt::Held);
        assert_eq!(g.uses, 3);
        assert!(g.world.solid.contains(&[0, 64, 4]), "{:?}", g.world.solid);

        // An entity target bypasses easy place, but the game's regular use still runs.
        g.targeted = true;
        g.remote_use(super::InteractionAttempt::Held);
        assert_eq!(g.uses, 4);
        assert!(g.forced_hit.is_none());
    }

    #[test]
    fn the_pick_key_selects_the_block_under_the_crosshair() {
        use litematica_lite as m;
        let mut g = sandbox();
        load_two_blocks();
        g.pitch = 20.5;
        g.stacks = vec![Stack { item: "minecraft:dirt".into() }, Stack { item: "minecraft:stone".into() }];
        // The frame finds the ghost block under the crosshair; the key picks it.
        let mut draw = super::world_geometry::WorldGeometry { camera: g.at, ..Default::default() };
        litematica_lite_render(&g, super::RenderLevelStage::AfterLevel, &mut draw);
        assert!(!draw.lines.is_empty());
        assert_eq!(m::state().target, Some(([0, 64, 3], 0)));
        assert!(m::state().hint.starts_with("Place: stone"), "{}", m::state().hint);
        litematica_lite_key(&mut g, m::PICK_KEY, true);
        assert_eq!(g.selected, 1);
        assert!(g.chat.last().is_some_and(|line| line.starts_with("Picked stone for 0 64 3")));
        // In creative, with none in the hotbar, it is given.
        g.stacks.clear();
        g.creative = true;
        litematica_lite_key(&mut g, m::PICK_KEY, true);
        assert_eq!(g.selected, 0);
        assert!(g.world.solid.contains(&[0, 64, 3]) || g.stacks.len() == 1);
        // Nothing loaded: nothing to pick, and the frame forgets the old target.
        m::state().placed = None;
        litematica_lite_render(&g, super::RenderLevelStage::AfterLevel, &mut draw);
        assert_eq!(m::state().target, None);
        let said = g.chat.len();
        litematica_lite_key(&mut g, m::PICK_KEY, true);
        assert_eq!(g.chat.len(), said);
    }

    #[test]
    fn the_area_tab_saves_a_schematic_that_reads_back() {
        use litematica_lite as m;
        use litematica_lite_menu::{menu, press, widgets, Action, What};
        let mut g = sandbox();
        g.pick = Some([1, 63, 1]);
        // The commands set the corners: the block under the crosshair, else the block at the feet.
        run(&mut g, "schem pos1");
        assert_eq!(m::state().corner1, Some([1, 63, 1]));
        g.pick = None;
        run(&mut g, "schem pos2");
        assert_eq!(m::state().corner2, Some([0, 64, 0]));
        m::state().corner2 = Some([-1, 63, -1]);
        // The Area tab names the file and saves what is between the corners.
        menu().tab = 1;
        for c in "flat".chars() {
            litematica_lite_menu::type_char(c);
        }
        assert_eq!(m::state().save_name, "");
        let size = [400.0, 300.0];
        let row = |g: &Game, action: Action| {
            let index = litematica_lite_menu::rows(g).iter().position(|r| r.action == action).unwrap();
            widgets(size, g).into_iter().find(|w| w.what == What::Row(index)).unwrap().rect
        };
        let name = row(&g, Action::Name);
        press(&g, size, [name[0] + 2.0, name[1] + 2.0]);
        assert!(menu().typing);
        for c in "flat".chars() {
            litematica_lite_menu::type_char(c);
        }
        assert_eq!(m::state().save_name, "flat");
        let save = row(&g, Action::Save);
        press(&g, size, [save[0] + 2.0, save[1] + 2.0]);
        litematica_lite_tick(&mut g);
        assert!(g.chat.last().is_some_and(|line| line.starts_with("Saved flat: 3x1x3")), "{:?}", g.chat);
        let path = m::folder().join("flat.litematic");
        let read = m::load_file("flat", &path).expect("the saved schematic reads");
        assert_eq!(read.size, [3, 1, 3]);
        assert_eq!(read.blocks.len(), 9);
        assert_eq!(read.palette, vec!["minecraft:stone"]);
        assert_eq!(read.name, "flat");
        // The box of the area is drawn in the world.
        let mut draw = super::world_geometry::WorldGeometry { camera: g.at, ..Default::default() };
        litematica_lite_render(&g, super::RenderLevelStage::AfterLevel, &mut draw);
        assert_eq!(draw.lines.len(), 12);
        // A name that leaves the folder is refused, and so is a save with a corner missing.
        assert!(m::save(&g, "../escape").is_err());
        m::state().corner2 = None;
        assert!(m::save(&g, "flat").is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_old_settings_page_still_works() {
        use litematica_lite as m;
        let mut g = sandbox();
        let mut mods = Vec::new();
        litematica_lite_listed(&mut mods);
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].keys.len(), 2);
        let mut buttons = Vec::new();
        litematica_lite_page(&mut g, m::ID, &mut buttons);
        assert!(buttons.len() >= 14);
        let shown = m::state().shown;
        litematica_lite_click(&mut g, m::ID, 0);
        assert_eq!(m::state().shown, !shown);
        let mut commands = Vec::new();
        litematica_lite_commands(&mut commands);
        assert!(commands.contains(&"schem"));
        let mut batch = HudBatch { width: 400.0, height: 300.0 };
        let mut corners = super::extras_hud::Corners;
        litematica_lite_hud(&mut g, &mut batch, &mut corners);
    }
}
