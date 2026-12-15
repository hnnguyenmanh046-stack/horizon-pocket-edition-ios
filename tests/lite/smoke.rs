//! Host-side logic checks with a minimal fake Game. Not an iOS or mixin integration build.
#![allow(dead_code, unused_variables)]
extern crate self as horizon_client;
extern crate self as mod_api;
extern crate self as winit;
mod keyboard {
    #[derive(PartialEq, Copy, Clone)]
    pub enum KeyCode {
        KeyW,
        KeyA,
        KeyS,
        KeyD,
        ControlLeft,
        ShiftLeft,
        Space,
    }
}
mod held {
    pub enum Source {
        Keyboard,
        Pad,
        Mod,
    }
}
mod options_ui {
    pub enum Page {
        NativeMod(usize),
    }
}
struct WorldLine;
enum WorldDepth {
    ThroughWalls,
}
impl WorldLine {
    fn new(a: [f64; 3], b: [f64; 3], c: u32, d: f32, e: WorldDepth) -> Self {
        Self
    }
}
mod world_geometry {
    pub struct WorldGeometry;
    pub struct Usage {
        pub line_capacity: u32,
        pub lines: u32,
    }
    impl WorldGeometry {
        pub fn usage(&self) -> Usage {
            Usage {
                line_capacity: 500,
                lines: 0,
            }
        }
        pub fn camera(&self) -> [f64; 3] {
            [0.; 3]
        }
        pub fn lines(&mut self, l: &[crate::WorldLine]) {}
    }
}
mod motion {
    pub mod meteor_lite_body {
        include!("../../meteor_lite/mixins/meteor_lite/body.rs");
    }
}
mod game {
    use super::{held::Source, keyboard::KeyCode, options_ui::Page};
    use std::{cell::RefCell, collections::HashMap};
    #[derive(Default, PartialEq)]
    pub enum Screen {
        #[default]
        Playing,
        Dead,
        Options,
    }
    #[derive(Default)]
    struct Mock {
        wall: bool,
    }
    #[derive(Default)]
    struct Player {
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
        dimension: &'static str,
    }
    struct Hit {
        pos: [i32; 3],
    }
    struct Block {
        full_collision: bool,
        hardness: f32,
        name: String,
        requires_tool: bool,
    }
    #[derive(Default)]
    struct Row {
        id: String,
    }
    #[derive(Default)]
    struct Settings {
        mods: Mods,
        extras: Extras,
    }
    #[derive(Default)]
    struct Extras {
        fullbright: bool,
    }
    #[derive(Default)]
    struct Mods {
        installed: Vec<Row>,
    }
    impl Mock {
        fn press(&mut self, k: KeyCode, s: Source) {}
        fn release(&mut self, k: &KeyCode, s: Source) {}
        fn held_by(&self, k: &KeyCode, s: Source) -> bool {
            false
        }
        fn block(&self, x: i32, y: i32, z: i32) -> i32 {
            if self.wall && [x, y, z] == [1, 1, 0] {
                -12
            } else {
                y
            }
        }
        fn facts(&self) -> &Self {
            self
        }
        fn get(&self, s: i32) -> Block {
            Block {
                full_collision: s < 0,
                hardness: 1.,
                requires_tool: false,
                name: if s == -12 { "minecraft:oak_log" } else { "stone" }.into(),
            }
        }
        fn is_air(&self, s: i32) -> bool {
            s >= 0
        }
        fn correct_for_drops(&self, s: Option<usize>, n: &str) -> bool {
            true
        }
        fn mining_speed(&self, s: Option<usize>, n: &str) -> f32 {
            if s == Some(3) {
                5.
            } else {
                1.
            }
        }
    }
    #[derive(Default)]
    pub struct Game<'a> {
        key: &'a str,
        keys: Mock,
        screen: Screen,
        yaw: f32,
        pitch: f32,
        settings: Settings,
        selected: usize,
        mining: Option<()>,
        world: Mock,
        res: Mock,
        store: RefCell<HashMap<(String, String), String>>,
        chat: String,
        page: Option<usize>,
    }
    impl Game<'_> {
        fn native_playing(&self) -> bool {
            self.screen == Screen::Playing
        }
        fn native_mod_key(&self, id: &str, name: &str, default: &str) -> String {
            default.into()
        }
        fn native_world_key(&self) -> Option<(&'static str, String)> {
            Some(("world", self.key.into()))
        }
        fn native_player(&self) -> Option<Player> {
            Some(Player {
                dimension: "overworld",
                ..Default::default()
            })
        }
        fn native_setting(&self, id: &str, k: &str) -> Option<String> {
            self.store.borrow().get(&(id.into(), k.into())).cloned()
        }
        fn native_set_setting(&self, id: &str, k: &str, v: &str) {
            self.store.borrow_mut().insert((id.into(), k.into()), v.into());
        }
        fn native_on(&self, id: &str) -> bool {
            true
        }
        fn native_chat(&mut self, s: &str) {
            self.chat = s.into()
        }
        fn remote_continue_attack(&mut self, b: bool) {}
        fn remote_start_attack(&mut self) -> bool {
            self.world.wall = false;
            true
        }
        fn remote_player_names(&self) -> Vec<(u32, String)> {
            vec![(1, "Alex".into())]
        }
        fn entity(&self, id: u32) -> Option<u32> {
            Some(id)
        }
        fn entity_position(&self, id: u32) -> Option<[f64; 3]> {
            Some([7., 0., 0.])
        }
        fn eye_position(&self) -> Option<[f64; 3]> {
            Some([0., 1.62, 0.])
        }
        fn pick(&self) -> Option<Hit> {
            if self.world.wall {
                return Some(Hit { pos: [1, 1, 0] });
            }
            Some(Hit { pos: [0, -1, 0] })
        }
        fn items(&self) -> &Mock {
            &self.res
        }
        fn stack_in(&self, i: usize) -> Option<usize> {
            Some(i)
        }
        fn select_hotbar_slot(&mut self, i: u8) {
            self.selected = i as usize;
        }
        fn native_settings_refresh(&mut self, i: usize) {}
        fn open_options_at(&mut self, b: bool, Page::NativeMod(i): Page) {
            self.page = Some(i);
            self.screen = Screen::Options;
        }
        fn hold_fullbright(&mut self) {}
    }
    pub mod meteor_lite {
        include!("../../meteor_lite/mixins/meteor_lite/runtime.rs");
    }
    pub mod baritone_lite {
        include!("../../baritone_lite/mixins/baritone_lite/runtime.rs");
    }
    include!("../../meteor_lite/mixins/meteor_lite/command.rs");
    include!("../../baritone_lite/mixins/baritone_lite/command.rs");
    include!("../../meteor_lite/mixins/meteor_lite/key.rs");
    include!("../../baritone_lite/mixins/baritone_lite/key.rs");
    include!("../../meteor_lite/mixins/meteor_lite/commands.rs");
    include!("../../baritone_lite/mixins/baritone_lite/commands.rs");
    fn run(g: &mut Game, cmd: &str) {
        let mut ran = false;
        meteor_lite_command(g, cmd, &mut ran);
        baritone_lite_command(g, cmd, &mut ran);
        assert!(ran, "{cmd}");
    }
    #[test]
    fn menus_and_profiles() {
        use baritone_lite as b;
        use meteor_lite as m;
        let mut g = Game::default();
        g.settings.mods.installed = vec![Row { id: m::ID.into() }, Row { id: b::ID.into() }];
        run(&mut g, "meteor");
        assert_eq!(g.page, Some(0));
        run(&mut g, "bt menu");
        assert_eq!(g.page, Some(1));
        g.screen = Screen::Playing;
        meteor_lite_key(&mut g, m::MENU_KEY, true);
        assert_eq!(g.page, Some(0));
        g.screen = Screen::Playing;
        baritone_lite_key(&mut g, b::MENU_KEY, true);
        assert_eq!(g.page, Some(1));
        let mut rows = vec![];
        m::menu(&g, &mut rows);
        assert_eq!(rows.len(), 73);
        m::click(&mut g, 0);
        rows.clear();
        m::menu(&g, &mut rows);
        assert!(rows[0].ends_with("Movement"));
        let index = |s: &str| rows.iter().position(|r| r.starts_with(s)).unwrap();
        m::click(&mut g, index("Fly:"));
        m::click(&mut g, index("Save switches"));
        m::click(&mut g, index("All off"));
        assert_eq!(g.native_setting(m::ID, "fly").as_deref(), Some("false"));
        m::click(&mut g, index("Load switches"));
        assert_eq!(g.native_setting(m::ID, "fly").as_deref(), Some("true"));
        run(&mut g, "mt speed 3");
        run(&mut g, "meteor speed");
        assert_eq!(g.native_setting(m::ID, "speed").as_deref(), Some("3"));
        assert_eq!(g.native_setting(m::ID, "speed-boost").as_deref(), Some("true"));
    }
    #[test]
    fn pilot_lifecycle() {
        use baritone_lite as b;
        let mut g = Game::default();
        let mut rows = vec![];
        b::menu(&g, &mut rows);
        assert_eq!(rows.len(), 31);
        b::click(&mut g, 5);
        b::drive(&mut g);
        b::release(&mut g);
        run(&mut g, "bt status");
        assert!(g.chat.contains("goto"));
        run(&mut g, "bt pause");
        assert!(g.chat.contains("paused"));
        run(&mut g, "bt resume");
        assert!(!g.chat.contains("paused"));
        run(&mut g, "bt follow Alex");
        b::drive(&mut g);
        run(&mut g, "bt status");
        assert!(g.chat.contains("follow Alex"));
        run(&mut g, "bt stop");
        run(&mut g, "bt status");
        assert!(g.chat.contains("idle"));
        run(&mut g, "mt waypoint set");
        run(&mut g, "bt waypoint");
        assert!(g.chat.contains("going"));
        g.key = "other";
        run(&mut g, "bt waypoint");
        assert!(g.chat.contains("not set"));
        run(&mut g, "bt sethome");
        run(&mut g, "bt home");
        assert!(g.chat.contains("going"));
        run(&mut g, "bt mine iron_ore NaN");
        assert!(g.chat.contains("1000"));
        b::reset(&mut g);
    }
    #[test]
    fn general_mining() {
        let mut g = Game::default();
        run(&mut g, "bt mine all");
        assert!(g.chat.contains("radius 5"));
        run(&mut g, "bt mine bedrock 5");
        assert!(g.chat.contains("breakable"));
        run(&mut g, "bt mine stone,dirt 9");
        run(&mut g, "bt status");
        assert!(g.chat.contains("stone,dirt x9"));
        run(&mut g, "bt mine look 1");
        assert!(g.chat.contains("Unsafe target"));
        run(&mut g, "bt mine all 20");
        baritone_lite::drive(&mut g);
        assert!(g.chat.contains("no safe route"));
        run(&mut g, "bt stop");
    }
    #[test]
    fn mine_wall() {
        for cmd in [
            "bt mine look 1",
            "bt mine logs 1",
            "bt mine oak_log 1",
            "bt mine stone,oak_log 1",
            "bt mine all 1",
        ] {
            let mut g = Game::default();
            g.world.wall = true;
            run(&mut g, cmd);
            for _ in 0..3 {
                baritone_lite::drive(&mut g);
            }
            assert!(!g.world.wall, "{cmd}");
            assert!(g.chat.contains("done"), "{cmd} {}", g.chat);
            baritone_lite::reset(&mut g);
        }
    }
    #[test]
    fn walks_to_the_drop() {
        let mut g = Game::default();
        g.world.wall = true;
        run(&mut g, "bt mine look 2");
        baritone_lite::drive(&mut g); // aims and swings: the wall block breaks
        baritone_lite::drive(&mut g); // block gone: aim at the drop spot next
        baritone_lite::drive(&mut g); // walking onto the broken block
        assert!(!g.chat.contains("no safe route"), "{}", g.chat);
        for _ in 0..60 {
            baritone_lite::drive(&mut g);
            if g.chat.contains("no safe route") {
                break;
            }
        }
        // The pickup detour never wedges the task: it moves on to the next target.
        assert!(g.chat.contains("no safe route"), "{}", g.chat);
        baritone_lite::reset(&mut g);
    }
    #[test]
    fn bounded_scan_and_goal() {
        let mut g = Game::default();
        run(&mut g, "bt find stone");
        assert!(g.chat.contains("stone:"));
        run(&mut g, "bt goal 12 8");
        run(&mut g, "bt path");
        run(&mut g, "bt status");
        assert!(g.chat.contains("goto 12 8"));
        run(&mut g, "bt stop");
        g.key = "another";
        run(&mut g, "bt path");
        assert!(g.chat.contains("set a goal"));
    }
    #[test]
    fn choose_hotbar_tool() {
        let mut g = Game::default();
        run(&mut g, "mt on auto-tool");
        g.mining = Some(());
        meteor_lite::per_tick(&mut g);
        assert_eq!(g.selected, 3);
    }
}
