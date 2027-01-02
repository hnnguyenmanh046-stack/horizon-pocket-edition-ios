//! Real mods from Modrinth on the real game: every jar in `HORIZON_TEST_MODS` (a folder),
//! with Fabric API and the platform mod, on this checkout's prepared 26.3. A player (Steve,
//! an operator) joins, then the script `HORIZON_TEST_SCRIPT` runs, one step per line:
//!
//! - `/command args`: Steve types it;
//! - `ticks N`: N server ticks pass;
//! - `move x y z`: Steve is now there (Horizon moved him);
//! - `break x y z state`: Steve breaks that block (PlayerBlockBreakEvents.BEFORE, then
//!   AFTER if no mod cancelled), in a world of an oak tree at 0 64 0 (logs to 69, leaves);
//! - `clear`: Steve's inventory is now empty (Horizon emptied it);
//! - `mode N`: Steve's game mode is now N (0 survival, 1 creative, 2 adventure, 3 spectator);
//! - `say text`: Steve chats.
//!
//! Every answer, teleport and failure is printed: this is how a mod's needs are found.
//!
//! With `HORIZON_TEST_FACADE=1` the same session boots on a generated facade of the
//! game (no platform mod), and `HORIZON_TEST_STUB_REPORT` gets the counted stub calls:
//! which game methods the mod (and Fabric API) reach for first, most called first.
//!
//! ```sh
//! HORIZON_TEST_MODS=/path/to/mods HORIZON_TEST_SCRIPT='/sethome base
//! move 100 70 100
//! /home base' cargo test -p horizon-jvm --test modrinth -- --ignored --nocapture
//! ```

use horizon_jvm::events::{Action, Event, Player};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn record(line: &str) {
    println!("[java] {line}");
    LINES.lock().unwrap().push(line.to_string());
}

#[test]
#[ignore = "needs HORIZON_TEST_MODS, the prepared game (.local/minecraft) and Java 25"]
fn real_mods_in_a_scripted_session() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let home = horizon_jvm::find_java_home().expect("Java 25 (HORIZON_JAVA_HOME)");
    let work = root.join(".local/bridge");
    let source = PathBuf::from(std::env::var_os("HORIZON_TEST_MODS").expect("HORIZON_TEST_MODS"));
    let dir = std::env::temp_dir().join(format!("horizon-modrinth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mods = dir.join("mods-java");
    std::fs::create_dir_all(&mods).unwrap();
    // Mods write relative paths (./config/...) where the process runs: keep them here.
    std::env::set_current_dir(&dir).unwrap();
    for jar in horizon_jvm::jars(&source) {
        std::fs::copy(&jar, mods.join(jar.file_name().unwrap())).unwrap();
    }
    let fabric_api = horizon_jvm::libs::ensure_fabric_api(&work.join("fabric-api")).unwrap();
    // HORIZON_TEST_FACADE=1: boot on a generated facade of the real game (platform mod
    // off) instead of the game itself, so every game call the mod makes is counted by
    // the stub counter — the evidence queue for which natives to wire next. The facade
    // jar is built once (HORIZON_TEST_FACADE_JAR or .local/bridge/facade-26.3.jar) and
    // reused; the real game libraries (gson, fastutil, ...) stay on the class path.
    let facade_mode = std::env::var_os("HORIZON_TEST_FACADE").is_some();
    // HORIZON_TEST_FACADE_REAL_API=1 loads Fabric API as a real mod (its mixins active)
    // on the facade. Since facade format 3 restored Bootstrap.bootStrap's
    // `invokestatic Bootstrap.wrapStreams()V` anchor, fabric-registry-sync-v0's
    // BootstrapMixin can apply instead of reporting "Scanned 0 target(s)".
    let facade_real_api = std::env::var_os("HORIZON_TEST_FACADE_REAL_API").is_some();
    let (game_jar, platform, add_mods, class_path) = if facade_mode {
        let jar = std::env::var_os("HORIZON_TEST_FACADE_JAR")
            .map(PathBuf::from)
            .unwrap_or_else(|| work.join("facade-26.3.jar"));
        if !jar.is_file() {
            if let Some(parent) = jar.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            // All prepared game jars, client first: the shared code (and classes like
            // SkipPacketDecoderException that mods link against) lives in server-game.jar.
            horizon_jvm::facade::build(&horizon_jvm::facade::game_jars(&root).unwrap(), &jar)
                .unwrap();
        }
        // By default Fabric API is a classpath library, not a mod: most of its
        // mixins target instructions or fields that facade stubs do not carry
        // (Bootstrap's wrapStreams anchor was restored in format 3, but the
        // other module mixins are still out of scope). With
        // HORIZON_TEST_FACADE_REAL_API=1 it is loaded as a real mod instead, to
        // prove BootstrapMixin applies on the facade. As a library its classes still
        // resolve for mods (a stand-in mod jar in the mods folder provides the ids
        // their depends name; see the host workflow's facade-demand step), and every
        // game call Fabric API forwards still lands in the stub counter. The API's
        // module classes live in nested jars (META-INF/jars/*.jar), which a plain
        // classpath entry does not open, so HORIZON_TEST_FACADE_CP may point at a
        // folder holding them unpacked, one jar per module.
        let mut class_path = vec![fabric_api.clone()];
        if let Some(dir) = std::env::var_os("HORIZON_TEST_FACADE_CP") {
            let unpacked = horizon_jvm::jars(&PathBuf::from(dir));
            if !unpacked.is_empty() {
                class_path = unpacked;
            }
        }
        // The game libraries on this class path too, not only on Knot's (the `libraries`
        // in the Config below): the API classes above are defined by the system loader,
        // and a class resolves its references through its own loader, so fastutil and
        // friends must be reachable from here or entrypoints die with
        // NoClassDefFoundError before the stub counter sees anything (try 3).
        class_path.extend(horizon_jvm::facade::game_libraries(&root).unwrap());
        let add_mods = if facade_real_api { vec![fabric_api] } else { Vec::new() };
        (jar, false, add_mods, class_path)
    } else {
        (
            horizon_jvm::facade::game_jar(&root).unwrap(),
            true,
            vec![fabric_api],
            Vec::new(),
        )
    };
    horizon_jvm::set_log_sink(Some(record));
    let started = std::time::Instant::now();
    let config = horizon_jvm::Config {
        home,
        work,
        jars: horizon_jvm::jars(&mods),
        class_path,
        class_archive: None,
        fabric: Some(horizon_jvm::Fabric {
            game_jar,
            libraries: horizon_jvm::facade::game_libraries(&root).unwrap(),
            add_mods,
            platform,
            mods: mods.clone(),
            game_dir: dir.clone(),
            version: "26.3".into(),
            side: horizon_jvm::Side::Server,
        }),
    };
    let bridge = match horizon_jvm::start(&config) {
        Ok(bridge) => bridge,
        Err(e) => panic!("Fabric did not start: {e}"),
    };
    println!("== started in {} ms", started.elapsed().as_millis());
    let loaded: Vec<&String> = bridge
        .mods()
        .iter()
        .filter(|m| !m.starts_with("fabric-") || m.starts_with("fabric-api "))
        .collect();
    println!("== mods: {loaded:?}");
    let names = horizon_jvm::events::command_names().unwrap();
    println!("== commands: {}", names.join(" "));

    let mut steve = Player {
        uuid: "00000000-0000-4000-8000-000000000001".into(),
        name: "Steve".into(),
        position: [0.5, 64.0, 0.5],
        yaw: 0.0,
        pitch: 0.0,
        dimension: "minecraft:overworld".into(),
        game_mode: 0,
        health: 20.0,
        food: 20,
        saturation: 5.0,
        exhaustion: 0.0,
        selected: 0,
        permission: 4,
        sneaking: false,
        input: 0,
        // An iron axe in hand (FallingTree fells with an axe), the rest empty.
        // HORIZON_TEST_EMPTY=1: nothing at all (a first join, for kit mods).
        inventory: Some(
            std::iter::once(if std::env::var_os("HORIZON_TEST_EMPTY").is_some() {
                String::new()
            } else {
                r#"{id:"minecraft:iron_axe",count:1}"#.to_string()
            })
            .chain(std::iter::repeat_n(
                String::new(),
                horizon_jvm::events::INVENTORY_SLOTS - 1,
            ))
            .collect(),
        ),
    };
    let uuid = steve.uuid.clone();
    let world = dir.join("world");
    // The world mods read: an oak tree on grass, its trunk at 0 64..=69 0 under leaves.
    struct Tree;
    impl horizon_jvm::world::Blocks for Tree {
        fn block(&self, _: &str, x: i32, y: i32, z: i32) -> Option<String> {
            Some(
                match (x, y, z) {
                    (0, 64..=69, 0) => "minecraft:oak_log[axis=y]",
                    (-2..=2, 67..=70, -2..=2) => {
                        "minecraft:oak_leaves[distance=1,persistent=false,waterlogged=false]"
                    }
                    (_, ..=63, _) => "minecraft:grass_block[snowy=false]",
                    _ => "minecraft:air",
                }
                .into(),
            )
        }
    }
    let world_view = Tree;
    let mut tick = 0i64;
    let step = |steve: &Player, events: &[Event], tick: &mut i64| {
        *tick += 1;
        horizon_jvm::events::server_tick(*tick, true, &world, std::slice::from_ref(steve), events)
            .unwrap();
        horizon_jvm::events::take_actions()
    };
    let show = |what: &str, actions: Vec<Action>| {
        println!("== {what}");
        for action in actions {
            println!("   {action:?}");
        }
    };
    show(
        "join",
        step(&steve, &[Event::Joined { uuid: uuid.clone() }], &mut tick),
    );
    let script = std::env::var("HORIZON_TEST_SCRIPT").unwrap_or_default();
    for line in script.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(command) = line.strip_prefix('/') {
            let ran = horizon_jvm::events::run_command(&uuid, command).unwrap();
            let mut actions = horizon_jvm::events::take_actions();
            // What a command schedules happens on the next tick.
            actions.extend(step(&steve, &[], &mut tick));
            show(&format!("/{command} (ran: {ran})"), actions);
        } else if let Some(n) = line.strip_prefix("ticks ") {
            let mut actions = Vec::new();
            for _ in 0..n.parse::<u32>().unwrap() {
                actions.extend(step(&steve, &[], &mut tick));
            }
            show(line, actions);
        } else if let Some(xyz) = line.strip_prefix("move ") {
            let v: Vec<f64> = xyz.split_whitespace().map(|v| v.parse().unwrap()).collect();
            steve.position = [v[0], v[1], v[2]];
            show(line, step(&steve, &[], &mut tick));
        } else if let Some(rest) = line.strip_prefix("break ") {
            let mut words = rest.split_whitespace();
            let mut n = || words.next().unwrap().parse::<i32>().unwrap();
            let position = [n(), n(), n()];
            let state = words.next().unwrap_or("minecraft:stone").to_string();
            let allowed = horizon_jvm::world::with_blocks(&world_view, || {
                horizon_jvm::events::before_break(&uuid, "minecraft:overworld", position, &state)
            })
            .unwrap();
            let mut actions = horizon_jvm::events::take_actions();
            let broke = Event::Block {
                uuid: uuid.clone(),
                position,
                state,
                placed: false,
            };
            if allowed {
                actions.extend(step(&steve, &[broke], &mut tick));
            }
            show(&format!("{line} (allowed: {allowed})"), actions);
        } else if line == "clear" {
            steve.inventory = Some(vec![String::new(); horizon_jvm::events::INVENTORY_SLOTS]);
            show(line, step(&steve, &[], &mut tick));
            steve.inventory = None;
        } else if let Some(mode) = line.strip_prefix("mode ") {
            steve.game_mode = mode.parse().unwrap();
            show(line, step(&steve, &[], &mut tick));
        } else if let Some(text) = line.strip_prefix("say ") {
            let chat = Event::Chat {
                uuid: uuid.clone(),
                text: text.into(),
            };
            show(line, step(&steve, &[chat], &mut tick));
        } else {
            panic!("unknown script line: {line}");
        }
    }
    show(
        "leave",
        step(&steve, &[Event::Left { uuid: uuid.clone() }], &mut tick),
    );
    let failures: Vec<String> = LINES
        .lock()
        .unwrap()
        .iter()
        .filter(|l| l.starts_with("A mod failed") || l.starts_with("An error occurred"))
        .cloned()
        .collect();
    println!("== {} failure(s)", failures.len());
    // Facade stubs this session called, most first: what to wire into natives next.
    // (On the real game jar this counts only the facade of a host test, so it stays
    // empty there; the fixture tests use a built facade.)
    match bridge.stub_report() {
        Ok(report) => {
            let mut lines: Vec<&str> = report.lines().filter(|l| !l.is_empty()).collect();
            println!("== facade stub calls: {} distinct", lines.len());
            lines.truncate(30);
            for line in lines {
                println!("== stub {line}");
            }
            if let Some(path) = std::env::var_os("HORIZON_TEST_STUB_REPORT") {
                let _ = std::fs::write(PathBuf::from(path), &report);
            }
        }
        Err(e) => println!("== stub report unavailable: {e}"),
    }
    // The same calls, classified: where each of those methods runs in Horizon (the 0b
    // report). The file the workflow reads carries the sides and the summary, so the
    // share of the calls that go through Horizon's own code is measured, not guessed.
    match bridge.stub_report_classified() {
        Ok(report) => {
            for line in report.lines() {
                if line.starts_with('#') {
                    println!("== stub summary {line}");
                }
            }
            if let Some(path) = std::env::var_os("HORIZON_TEST_STUB_REPORT") {
                let path = PathBuf::from(path);
                let classified = path.with_extension("classified.txt");
                let _ = std::fs::write(classified, &report);
            }
        }
        Err(e) => println!("== stub classification unavailable: {e}"),
    }
    std::fs::remove_dir_all(&dir).ok();
}
