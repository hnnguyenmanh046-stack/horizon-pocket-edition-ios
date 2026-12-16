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
mod hud {
    pub struct HudBatch {
        pub width: f32,
        pub height: f32,
    }
}
pub enum InteractionAttempt {
    Press,
    Held,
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
        Mod,
    }
    pub mod native_hooks {
        pub struct NativeScreenView<'a> {
            pub id: &'static str,
            pub rect: [f32; 4],
            pub mouse: [f32; 2],
            pub marker: std::marker::PhantomData<&'a ()>,
        }
    }
    #[derive(Default)]
    struct Mock {
        wall: bool,
        held: Vec<KeyCode>,
        item_tags: std::collections::HashMap<String, std::collections::HashSet<String>>,
    }
    #[derive(Default)]
    struct V3 {
        x: f64,
        y: f64,
        z: f64,
    }
    struct Aabb {
        lo: [f64; 3],
        hi: [f64; 3],
    }
    impl Aabb {
        fn min_position(&self) -> V3 {
            V3 { x: self.lo[0], y: self.lo[1], z: self.lo[2] }
        }
        fn max_position(&self) -> V3 {
            V3 { x: self.hi[0], y: self.hi[1], z: self.hi[2] }
        }
    }
    #[derive(Default)]
    struct Kind {
        id: String,
        category: String,
    }
    #[derive(Default)]
    struct Mob {
        id: u32,
        removed: bool,
        invisible: bool,
        health: f32,
        death_time: i32,
        kind: Kind,
        at: [f64; 3],
    }
    impl Mob {
        fn bounds(&self) -> Aabb {
            Aabb { lo: self.at, hi: [self.at[0] + 0.6, self.at[1] + 1.8, self.at[2] + 0.6] }
        }
    }
    #[derive(Default)]
    struct Boat {
        id: u32,
        velocity: V3,
        fall_distance: f64,
    }
    #[derive(Default)]
    struct Boats(Vec<Boat>);
    impl Boats {
        fn iter(&self) -> std::slice::Iter<'_, Boat> {
            self.0.iter()
        }
        fn update<R>(&mut self, index: usize, edit: impl FnOnce(&mut Boat) -> R) -> R {
            edit(&mut self.0[index])
        }
    }
    #[derive(Default)]
    struct Food {
        food: i32,
    }
    #[derive(Default)]
    struct Health {
        food: Food,
    }
    #[derive(Default)]
    struct Ground {
        on_ground: bool,
    }
    #[derive(Default)]
    struct Body {
        health: Health,
        ground: Ground,
        velocity: V3,
        fall_distance: f64,
    }
    struct Stack {
        item: String,
        slot: usize,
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
        fn contains(&self, k: &KeyCode) -> bool {
            self.held.contains(k)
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
        fn correct_for_drops(&self, s: Option<&Stack>, n: &str) -> bool {
            true
        }
        fn mining_speed(&self, s: Option<&Stack>, n: &str) -> f32 {
            if s.map(|s| s.slot) == Some(3) {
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
        mod_screen: Option<String>,
        player: Option<Body>,
        player_model: Option<Mob>,
        mobs: Vec<Mob>,
        boats: Boats,
        riding: Option<u32>,
        using: Option<(usize, u32)>,
        stacks: Vec<Stack>,
        attacks: Vec<i32>,
        swings: u32,
        uses: u32,
        strength: f32,
        walls: bool,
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
        fn remote_player_uuid(&self, id: u32) -> Option<u128> {
            (id == 1).then_some(7)
        }
        fn attack_strength_scale(&self) -> f32 {
            self.strength
        }
        fn before_block(&self, d: f64) -> bool {
            !self.walls
        }
        fn remote_attack_entity(&mut self, id: i32, d: f64) -> bool {
            self.attacks.push(id);
            true
        }
        fn remote_swing_packet(&mut self) {
            self.swings += 1;
        }
        fn remote_use(&mut self, attempt: crate::InteractionAttempt) {
            self.uses += 1;
        }
        fn controls_boat(&self, id: u32) -> bool {
            self.riding == Some(id)
        }
        fn native_mod_screen_open(&mut self, id: &str) -> bool {
            if self.screen != Screen::Playing {
                return false;
            }
            self.mod_screen = Some(id.into());
            self.screen = Screen::Mod;
            true
        }
        fn native_mod_screen(&self) -> Option<&str> {
            self.mod_screen.as_deref().filter(|_| self.screen == Screen::Mod)
        }
        fn native_mod_screen_close(&mut self, id: &str) {
            if self.native_mod_screen() == Some(id) {
                self.mod_screen = None;
                self.screen = Screen::Playing;
            }
        }
        fn native_mod_screen_typing(&mut self, id: &str, typing: bool) {}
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
        fn stack_in(&self, i: usize) -> Option<&Stack> {
            self.stacks.get(i)
        }
        fn native_fill(&self, batch: &mut crate::hud::HudBatch, rect: [f32; 4], argb: u32) {}
        fn native_text(&self, batch: &mut crate::hud::HudBatch, text: &str, at: [f32; 2], argb: u32, shadow: bool) {}
        fn native_text_width(&self, batch: &crate::hud::HudBatch, text: &str) -> f32 {
            text.chars().count() as f32 * 6.0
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
    pub mod meteor_lite_gui {
        include!("../../meteor_lite/mixins/meteor_lite/gui.rs");
    }
    pub mod baritone_lite {
        include!("../../baritone_lite/mixins/baritone_lite/runtime.rs");
    }
    include!("../../meteor_lite/mixins/meteor_lite/command.rs");
    include!("../../baritone_lite/mixins/baritone_lite/command.rs");
    include!("../../meteor_lite/mixins/meteor_lite/key.rs");
    include!("../../meteor_lite/mixins/meteor_lite/screen.rs");
    include!("../../meteor_lite/mixins/meteor_lite/mouse.rs");
    include!("../../meteor_lite/mixins/meteor_lite/release.rs");
    include!("../../meteor_lite/mixins/meteor_lite/drag.rs");
    include!("../../meteor_lite/mixins/meteor_lite/scroll.rs");
    include!("../../meteor_lite/mixins/meteor_lite/keys.rs");
    include!("../../meteor_lite/mixins/meteor_lite/chars.rs");
    include!("../../meteor_lite/mixins/meteor_lite/ride.rs");
    include!("../../meteor_lite/mixins/meteor_lite/timer.rs");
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
        m::forget();
        let mut g = Game::default();
        g.settings.mods.installed = vec![Row { id: m::ID.into() }, Row { id: b::ID.into() }];
        // `/meteor` and the menu key open the ClickGUI over the world; the key closes it again.
        run(&mut g, "meteor");
        assert_eq!(g.native_mod_screen(), Some(m::ID));
        meteor_lite_key(&mut g, m::MENU_KEY, true);
        assert_eq!(g.native_mod_screen(), None);
        meteor_lite_key(&mut g, m::MENU_KEY, true);
        assert_eq!(g.native_mod_screen(), Some(m::ID));
        meteor_lite_key(&mut g, "key.keyboard.x", true);
        assert_eq!(g.native_mod_screen(), Some(m::ID));
        // With a screen that is not the world's, the Options page is the way in.
        g.screen = Screen::Options;
        run(&mut g, "meteor");
        assert_eq!(g.page, Some(0));
        g.screen = Screen::Playing;
        g.mod_screen = None;
        run(&mut g, "bt menu");
        assert_eq!(g.page, Some(1));
        let mut rows = vec![];
        m::menu(&g, &mut rows);
        assert_eq!(rows.len(), 81);
        m::click(&mut g, 1);
        rows.clear();
        m::menu(&g, &mut rows);
        assert!(rows[1].ends_with("Movement"));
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
        run(&mut g, "mt ka-range 5");
        assert_eq!(g.native_setting(m::ID, "ka-range").as_deref(), Some("5"));
        run(&mut g, "mt timer-multiplier 2");
        assert_eq!(g.native_setting(m::ID, "timer-multiplier").as_deref(), Some("2"));
    }
    #[test]
    fn the_clickgui_draws_and_takes_clicks() {
        use meteor_lite as m;
        use meteor_lite_gui as gui;
        gui::reset();
        m::forget();
        let mut g = Game::default();
        g.screen = Screen::Mod;
        g.mod_screen = Some(m::ID.into());
        let view = native_hooks::NativeScreenView {
            id: "mod",
            rect: [0.0, 0.0, 844.0, 390.0],
            mouse: [0.0, 0.0],
            marker: Default::default(),
        };
        let mut batch = crate::hud::HudBatch { width: 844.0, height: 390.0 };
        meteor_lite_screen(&g, &mut batch, &view);
        // A click on the Fly module of the Movement window toggles it.
        let fly = m::Module::ALL.iter().position(|module| *module == m::Module::Fly).unwrap();
        let rect = gui::widgets([844.0, 390.0]).into_iter().find(|w| w.kind == gui::Kind::Module(fly)).unwrap().rect;
        let mut canceled = false;
        let _ = meteor_lite_mouse(&g, &view, 0, &mut canceled);
        assert!(canceled);
        let at = [rect[0] + 4.0, rect[1] + 4.0];
        let view = native_hooks::NativeScreenView { mouse: at, ..view };
        let _ = meteor_lite_mouse(&g, &view, 0, &mut canceled);
        assert_eq!(g.native_setting(m::ID, "fly").as_deref(), Some("true"));
        // The Close button asks the next tick to close the menu.
        gui::gui().open = Some(fly);
        let close = gui::widgets([844.0, 390.0]).into_iter().find(|w| w.kind == gui::Kind::Close).unwrap().rect;
        let view = native_hooks::NativeScreenView { mouse: [close[0] + 2.0, close[1] + 2.0], ..view };
        let _ = meteor_lite_mouse(&g, &view, 0, &mut canceled);
        m::per_tick(&mut g);
        assert_eq!(g.native_mod_screen(), None);
    }
    #[test]
    fn killaura_hits_what_is_in_reach() {
        use meteor_lite as m;
        m::forget();
        let mut g = Game::default();
        g.strength = 1.0;
        g.player = Some(Body::default());
        let zombie = Mob { id: 5, health: 20.0, kind: Kind { id: "minecraft:zombie".into(), category: "monster".into() }, at: [1.0, 0.0, 1.0], ..Default::default() };
        let cow = Mob { id: 6, health: 10.0, kind: Kind { id: "minecraft:cow".into(), category: "creature".into() }, at: [1.0, 0.0, 1.0], ..Default::default() };
        let far = Mob { id: 7, health: 20.0, kind: Kind { id: "minecraft:zombie".into(), category: "monster".into() }, at: [40.0, 0.0, 1.0], ..Default::default() };
        g.mobs = vec![zombie, cow, far];
        run(&mut g, "mt on kill-aura");
        m::per_tick(&mut g);
        assert_eq!(g.attacks, vec![5]);
        assert_eq!(g.swings, 1);
        // It aims at the target: one block south-east of the eyes.
        assert!((g.yaw + 45.0).abs() < 0.01, "{}", g.yaw);
        // A wall in the way stops it, unless it is told to go through walls.
        g.walls = true;
        m::per_tick(&mut g);
        assert_eq!(g.attacks.len(), 1);
        run(&mut g, "mt on ka-walls");
        m::per_tick(&mut g);
        assert_eq!(g.attacks.len(), 2);
        // Passive mobs are left alone until they are asked for.
        run(&mut g, "mt on ka-passives");
        g.mobs[0].removed = true;
        m::per_tick(&mut g);
        assert_eq!(g.attacks.last(), Some(&6));
        // The weapon's own cooldown is respected.
        g.strength = 0.2;
        let before = g.attacks.len();
        m::per_tick(&mut g);
        assert_eq!(g.attacks.len(), before);
    }
    #[test]
    fn the_flying_boat_moves_the_boat() {
        use meteor_lite as m;
        m::forget();
        let mut g = Game::default();
        g.riding = Some(3);
        g.boats = Boats(vec![Boat { id: 3, velocity: V3 { x: 0.0, y: -1.0, z: 0.0 }, fall_distance: 4.0 }]);
        run(&mut g, "mt on flying-boat");
        meteor_lite_ride(&mut g);
        // Hovering: what was set is the wanted movement plus the gravity the boat's tick takes off.
        assert!((g.boats.0[0].velocity.y - 0.04).abs() < 1e-12);
        assert_eq!(g.boats.0[0].fall_distance, 0.0);
        run(&mut g, "mt boat-speed 0.9");
        g.keys.held = vec![KeyCode::Space];
        meteor_lite_ride(&mut g);
        assert!((g.boats.0[0].velocity.y - 0.94).abs() < 1e-6);
        // Sneaking sinks at the same speed.
        g.keys.held = vec![KeyCode::ShiftLeft];
        meteor_lite_ride(&mut g);
        assert!((g.boats.0[0].velocity.y + 0.86).abs() < 1e-6);
        // Not in a boat: nothing.
        g.riding = None;
        g.keys.held.clear();
        let before = g.boats.0[0].velocity.y;
        meteor_lite_ride(&mut g);
        assert_eq!(g.boats.0[0].velocity.y, before);
    }
    #[test]
    fn timer_shortens_the_tick() {
        use meteor_lite as m;
        m::forget();
        let g = Game::default();
        let mut millis = 50.0;
        meteor_lite_timer(&g, &mut millis);
        assert_eq!(millis, 50.0);
        m::write(&g, "timer", "true");
        m::write(&g, "timer-multiplier", "2");
        meteor_lite_timer(&g, &mut millis);
        assert_eq!(millis, 25.0);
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
        g.stacks = (0..9).map(|i| Stack { item: "minecraft:bread".into(), slot: i }).collect();
        run(&mut g, "mt on auto-tool");
        g.mining = Some(());
        meteor_lite::per_tick(&mut g);
        assert_eq!(g.selected, 3);
    }
}
