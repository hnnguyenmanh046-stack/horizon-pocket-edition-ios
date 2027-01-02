//! Mod settings screens on the real 26.3 game (mission step 1 evidence): boot the headless
//! client with the mods in `HORIZON_TEST_MODS` (Mod Menu + Cloth Config + AppleSkin),
//! list the mods that offer a settings screen, open one through the same `ModConfig`
//! screen input Horizon's Mods page sends, read the drawn frame back, click a boolean
//! toggle and Done at the coordinates the frame itself gives, and prove the change
//! landed in the mod's config file and survived a reopen — the host equivalent of
//! "open the menu, open a configuration, change a value, leave, reopen: it is saved".
//!
//! Every keyboard/mouse step goes through `events::screen_input` with the validated
//! `ScreenCommand`s, exactly as the client's live bridge sends them; the assertions
//! are on the frame ops, the config folder under the game dir, and the reopened frame.
//!
//! ```sh
//! HORIZON_TEST_MODS=/path/to/mods cargo test -p horizon-jvm --test screens -- --ignored --nocapture
//! ```

use horizon_jvm::events::{Action, Event, Player};
use horizon_jvm::events::screen_commands::ScreenCommand;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const STEVE_UUID: &str = "00000000-0000-4000-8000-000000000001";

#[derive(Debug)]
struct TextOp {
    text: String,
    cx: f64,
    cy: f64,
    /// The text's own origin (its baseline start), for a retry click on the glyphs.
    ox: f64,
    oy: f64,
}

/// The plain text of a component JSON value (`text`/`extra` trees), as `plainText` in
/// `HorizonClient` reads it.
fn plain(v: &serde_json::Value, out: &mut String) {
    match v {
        serde_json::Value::String(s) => out.push_str(s),
        serde_json::Value::Array(a) => {
            for x in a {
                plain(x, out);
            }
        }
        serde_json::Value::Object(o) => {
            if let Some(t) = o.get("text") {
                plain(t, out);
            }
            if let Some(e) = o.get("extra") {
                plain(e, out);
            }
        }
        _ => {}
    }
}

/// Applies an op's pose matrix ([m00,m01,m10,m11,m20,m21], when it carries one) to a point.
fn posed(o: &serde_json::Map<String, serde_json::Value>, x: f64, y: f64) -> (f64, f64) {
    if let Some(p) = o.get("pose").and_then(|p| p.as_array()) {
        let g = |i: usize| p.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0);
        (g(0) * x + g(2) * y + g(4), g(1) * x + g(3) * y + g(5))
    } else {
        (x, y)
    }
}

/// Every text op of a screen frame with a click point in GUI pixels: the centre of
/// the smallest drawn rect (a button's sprite) containing the text, else a point
/// just inside the text itself. Text ops carry their baseline origin (`x`/`y`) and
/// an optional pose matrix, never a rect of their own.
fn texts(frame: &str) -> Vec<TextOp> {
    let Ok(serde_json::Value::Array(ops)) = serde_json::from_str::<serde_json::Value>(frame) else {
        return Vec::new();
    };
    let mut rects: Vec<(f64, f64, f64, f64)> = Vec::new();
    for op in &ops {
        let Some(o) = op.as_object() else {
            continue;
        };
        let num = |k: &str| o.get(k).and_then(|v| v.as_f64());
        if let (Some(x0), Some(y0), Some(x1), Some(y1)) =
            (num("x0"), num("y0"), num("x1"), num("y1"))
        {
            let (ax, ay) = posed(o, x0, y0);
            let (bx, by) = posed(o, x1, y1);
            rects.push((ax.min(bx), ay.min(by), ax.max(bx), ay.max(by)));
        }
    }
    let mut out = Vec::new();
    for op in &ops {
        let Some(o) = op.as_object() else {
            continue;
        };
        let mut text = o
            .get("text")
            .and_then(|t| t.as_str())
            .map(str::to_owned)
            .unwrap_or_default();
        if text.is_empty() {
            if let Some(j) = o.get("json").and_then(|j| j.as_str()) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(j) {
                    plain(&v, &mut text);
                }
            }
        }
        if text.trim().is_empty() {
            continue;
        }
        let num = |k: &str| o.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
        let (tx, ty) = posed(o, num("x"), num("y"));
        // The text sits on its widget: the smallest rect holding the text's first
        // glyph row is that widget (a button sprite around its label).
        let click = rects
            .iter()
            .filter(|&&(x0, y0, x1, y1)| tx >= x0 && tx <= x1 && ty >= y0 - 2.0 && ty <= y1)
            .min_by_key(|&&(x0, y0, x1, y1)| ((x1 - x0) * (y1 - y0)) as i64)
            .map(|&(x0, y0, x1, y1)| ((x0 + x1) / 2.0, (y0 + y1) / 2.0))
            .unwrap_or((tx + 3.0 * text.chars().count() as f64, ty + 4.0));
        out.push(TextOp {
            text,
            cx: click.0,
            cy: click.1,
            ox: tx,
            oy: ty,
        });
    }
    out
}

/// The frame's screen extent: its background blit (the largest drawn rect).
/// Content beyond it is scrolled off-screen (a tall config list draws its
/// entries past the bottom), and a click there reaches nothing.
fn frame_bounds(frame: &str) -> (f64, f64) {
    let Ok(serde_json::Value::Array(ops)) = serde_json::from_str::<serde_json::Value>(frame) else {
        return (0.0, 0.0);
    };
    let (mut w, mut h, mut area) = (0.0f64, 0.0f64, 0.0f64);
    for op in &ops {
        let Some(o) = op.as_object() else {
            continue;
        };
        let num = |k: &str| o.get(k).and_then(|v| v.as_f64());
        if let (Some(x0), Some(y0), Some(x1), Some(y1)) =
            (num("x0"), num("y0"), num("x1"), num("y1"))
        {
            let a = (x1 - x0) * (y1 - y0);
            if a > area {
                let (bx, by) = posed(o, x1, y1);
                area = a;
                w = bx;
                h = by;
            }
        }
    }
    (w, h)
}

fn is_toggle(text: &str) -> bool {
    matches!(
        text.trim().to_ascii_lowercase().as_str(),
        "true" | "false" | "on" | "off" | "yes" | "no" | "enabled" | "disabled"
    )
}

/// The screen's save button. Cloth Config's is "Save & Quit"
/// (`text.cloth-config.save_and_done`), not "Done": a test that looks for "Done"
/// finds nothing, closes the screen instead, and the edit is discarded (Cloth
/// Config's screen saves only through this button, which is enabled only once
/// an entry was edited). Vanilla's and other mods' are "Done", "Save", "Apply",
/// "Finish", "OK" or "Confirm".
fn is_save_button(text: &str) -> bool {
    matches!(
        text.trim().to_ascii_lowercase().as_str(),
        "done" | "save" | "save & quit" | "save and quit" | "save changes" | "apply"
            | "finish" | "ok" | "confirm"
    )
}

/// The toggle text nearest a point (its own glyphs' origin), the value it shows.
/// The value's label is centred in its button, so it moves a little when the
/// text changes ("Yes" is wider than "No"): the entry is found by its glyphs.
fn toggle_near(frame: &str, near: (f64, f64)) -> Option<TextOp> {
    texts(frame)
        .into_iter()
        .filter(|t| is_toggle(&t.text))
        .filter(|t| (t.ox - near.0).abs() < 24.0 && (t.oy - near.1).abs() < 8.0)
        .min_by_key(|t| {
            (((t.ox - near.0).powi(2) + (t.oy - near.1).powi(2)) * 100.0) as i64
        })
}

fn send(uuid: &str, command: &ScreenCommand) {
    let json = command.to_json().unwrap();
    horizon_jvm::events::screen_input(uuid, &json).unwrap();
}

fn click(uuid: &str, x: f64, y: f64) {
    click_button(uuid, x, y, 0);
}

fn click_button(uuid: &str, x: f64, y: f64, button: u8) {
    send(
        uuid,
        &ScreenCommand::Press {
            x,
            y,
            button,
            modifiers: 0,
            double: false,
        },
    );
    send(
        uuid,
        &ScreenCommand::Release {
            x,
            y,
            button,
            modifiers: 0,
        },
    );
}

/// Ticks the server (which ticks the headless client and its screens) and collects
/// every screen frame the client sends back.
fn pump(steve: &Player, world: &Path, tick: &mut i64, frames: &mut Vec<String>, rounds: u32) {
    for _ in 0..rounds {
        *tick += 1;
        horizon_jvm::events::server_tick(*tick, true, world, std::slice::from_ref(steve), &[])
            .unwrap();
        let _ = horizon_jvm::events::client_hud_frame(&steve.uuid, [steve.yaw, steve.pitch]);
        for action in horizon_jvm::events::take_actions() {
            if let Action::ScreenFrame { frame, .. } = action {
                frames.push(frame);
            }
        }
    }
}

fn dump(label: &str, frame: &str) {
    println!("== {label}: {} chars, {} text ops", frame.len(), texts(frame).len());
    for t in texts(frame) {
        println!("==   text {:?} @ ({:.0},{:.0})", t.text, t.cx, t.cy);
    }
}

fn snapshot_config(game_dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    if let Ok(entries) = std::fs::read_dir(game_dir.join("config")) {
        for entry in entries.flatten() {
            if let Ok(bytes) = std::fs::read(entry.path()) {
                out.insert(entry.path(), bytes);
            }
        }
    }
    out
}

#[test]
#[ignore = "needs HORIZON_TEST_MODS (Mod Menu + Cloth Config), the prepared game (.local/minecraft) and Java 25"]
fn mod_settings_screens_open_click_and_persist() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let home = horizon_jvm::find_java_home().expect("Java 25 (HORIZON_JAVA_HOME)");
    let work = root.join(".local/bridge");
    let source = PathBuf::from(std::env::var_os("HORIZON_TEST_MODS").expect("HORIZON_TEST_MODS"));
    let dir = std::env::temp_dir().join(format!("horizon-screens-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mods = dir.join("mods-java");
    std::fs::create_dir_all(&mods).unwrap();
    std::env::set_current_dir(&dir).unwrap();
    for jar in horizon_jvm::jars(&source) {
        std::fs::copy(&jar, mods.join(jar.file_name().unwrap())).unwrap();
    }
    let fabric_api = horizon_jvm::libs::ensure_fabric_api(&work.join("fabric-api")).unwrap();
    horizon_jvm::set_client_session("Steve", STEVE_UUID, "", "", "");
    horizon_jvm::set_log_sink(Some(|line: &str| println!("[java] {line}")));
    let started = std::time::Instant::now();
    let config = horizon_jvm::Config {
        home,
        work,
        jars: horizon_jvm::jars(&mods),
        class_path: Vec::new(),
        class_archive: None,
        fabric: Some(horizon_jvm::Fabric {
            game_jar: horizon_jvm::facade::game_jar(&root).unwrap(),
            libraries: horizon_jvm::facade::game_libraries(&root).unwrap(),
            add_mods: vec![fabric_api],
            platform: true,
            mods: mods.clone(),
            game_dir: dir.clone(),
            version: "26.3".into(),
            side: horizon_jvm::Side::Client,
        }),
    };
    let bridge = match horizon_jvm::start(&config) {
        Ok(bridge) => bridge,
        Err(e) => panic!("Fabric did not start: {e}"),
    };
    println!("== started in {} ms", started.elapsed().as_millis());
    println!("== mods: {:?}", bridge.mods());

    let steve = Player {
        uuid: STEVE_UUID.into(),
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
        inventory: Some(vec![String::new(); horizon_jvm::events::INVENTORY_SLOTS]),
    };
    let world = dir.join("world");
    let mut failures: Vec<String> = Vec::new();
    let mut tick = 0i64;
    let mut frames: Vec<String> = Vec::new();
    tick += 1;
    horizon_jvm::events::server_tick(
        tick,
        true,
        &world,
        std::slice::from_ref(&steve),
        &[Event::Joined {
            uuid: STEVE_UUID.into(),
        }],
    )
    .unwrap();
    let _ = horizon_jvm::events::take_actions();
    pump(&steve, &world, &mut tick, &mut frames, 3);

    let listed = horizon_jvm::events::config_mods().unwrap();
    println!("== SCREEN config mods listed: {listed:?}");
    if listed.is_empty() {
        failures.push("config_mods listed no mod with a settings screen".into());
    }
    // Cloth Config first (its screen is the flow under test), then the rest.
    let mut candidates: Vec<String> = listed.iter().map(|(id, _)| id.clone()).collect();
    candidates.sort_by_key(|id| !id.contains("cloth"));

    let before = snapshot_config(&dir);
    println!("== SCREEN config files before: {:?}", before.keys().collect::<Vec<_>>());
    send(STEVE_UUID, &ScreenCommand::Size { width: 854, height: 480 });

    let mut proved = false;
    let mut tried: Vec<String> = Vec::new();
    for id in &candidates {
        if proved {
            break;
        }
        tried.push(id.clone());
        frames.clear();
        send(STEVE_UUID, &ScreenCommand::ModConfig { mod_id: id });
        pump(&steve, &world, &mut tick, &mut frames, 3);
        let Some(frame) = frames.last().cloned() else {
            failures.push(format!("{id}: opening its settings screen drew no frame"));
            continue;
        };
        println!("== SCREEN {id} screen opened");
        dump(&format!("{id} frame 1"), &frame);
        let (bw, bh) = frame_bounds(&frame);
        let Some(toggle) = texts(&frame)
            .into_iter()
            .find(|t| is_toggle(&t.text) && t.cx <= bw && t.cy <= bh)
        else {
            let head: String = frame.chars().take(700).collect();
            println!("== SCREEN {id} has no boolean toggle text; frame head: {head}");
            send(STEVE_UUID, &ScreenCommand::Close);
            pump(&steve, &world, &mut tick, &mut frames, 2);
            continue;
        };
        let (before_text, (ox, oy)) = (toggle.text.clone(), (toggle.ox, toggle.oy));
        println!("== SCREEN {id} toggle {before_text:?} @ ({ox:.0},{oy:.0}) centre ({:.0},{:.0})", toggle.cx, toggle.cy);
        // Dump the drawn rects and texts near the toggle so a missed click can be
        // diagnosed from the frame's own geometry (scroll poses, shifted widgets).
        if let Ok(serde_json::Value::Array(ops)) = serde_json::from_str::<serde_json::Value>(&frame) {
            let mut near: Vec<(f64, String)> = ops.iter().filter_map(|op| {
                let o = op.as_object()?;
                let num = |k: &str| o.get(k).and_then(|v| v.as_f64());
                let (Some(x0), Some(y0), Some(x1), Some(y1)) = (num("x0"), num("y0"), num("x1"), num("y1")) else { return None };
                let (ax, ay) = posed(o, x0, y0);
                let (bx, by) = posed(o, x1, y1);
                let (x0, y0, x1, y1) = (ax.min(bx), ay.min(by), ax.max(bx), ay.max(by));
                if x0 > ox + 120.0 || x1 < ox - 120.0 || y0 > oy + 30.0 || y1 < oy - 30.0 { return None }
                if (x1 - x0) < 5.0 || (y1 - y0) < 8.0 { return None }
                Some((x0, format!("{}[{:.0},{:.0},{:.0},{:.0}]", o.get("op").and_then(|v| v.as_str()).unwrap_or("?"), x0, y0, x1, y1)))
            }).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let near: Vec<String> = near.into_iter().take(24).map(|(_, s)| s).collect();
            println!("== SCREEN {id} toggle rects near ({ox:.0},{oy:.0}): {}", near.join(" "));
        }
        // Did the click flip it in the UI? (Separates a missed click from a
        // save that never landed.) The value's own glyphs move a little when
        // the text changes ("Yes" is wider than "No"), so the value is looked
        // up near where its glyphs were.
        let flipped_at = |f: &str| toggle_near(f, (ox, oy)).map(|t| t.text);
        // Try several points inside the widget: Cloth Config's boolean button
        // is drawn with a scroll pose, so its hit box can be offset from the
        // text's own origin. Stop as soon as the value flips.
        let points = [
            (toggle.cx, toggle.cy, 0u8),
            (toggle.cx, toggle.cy, 1u8),
            (ox + 2.0, oy + 4.0, 0u8),
            (ox + 2.0, oy + 4.0, 1u8),
            (toggle.cx, oy + 4.0, 1u8),
            (ox - 8.0, oy + 4.0, 1u8),
            (ox + 30.0, oy + 4.0, 1u8),
        ];
        let mut after_click = frame.clone();
        for (px, py, button) in points {
            click_button(STEVE_UUID, px, py, button);
            pump(&steve, &world, &mut tick, &mut frames, 3);
            after_click = frames.last().cloned().unwrap_or_default();
            let now = flipped_at(&after_click);
            println!("== SCREEN {id} click(b={button}) @ ({px:.0},{py:.0}) -> {now:?} (was {before_text:?})");
            if now.as_deref().is_some_and(|v| v != before_text) {
                break;
            }
        }
        dump(&format!("{id} frame after toggle"), &after_click);
        let (bw2, bh2) = frame_bounds(&after_click);
        // The save button: Cloth Config's is "Save & Quit", and it is only
        // enabled once an entry was edited, so it is clicked after the toggle.
        let save = texts(&after_click)
            .into_iter()
            .find(|t| is_save_button(&t.text) && t.cx <= bw2 && t.cy <= bh2)
            .or_else(|| {
                texts(&frame)
                    .into_iter()
                    .find(|t| is_save_button(&t.text) && t.cx <= bw && t.cy <= bh)
            });
        match save {
            Some(save) => {
                println!("== SCREEN {id} save button {:?} @ ({:.0},{:.0}); clicking it", save.text, save.cx, save.cy);
                click(STEVE_UUID, save.ox + 2.0, save.oy + 4.0);
            }
            None => {
                // No save button: leaving the screen is how these save
                // (cloth-config writes its entries when the screen closes).
                println!("== SCREEN {id} has no save button; closing it to save");
                send(STEVE_UUID, &ScreenCommand::Close);
            }
        }
        pump(&steve, &world, &mut tick, &mut frames, 4);
        // The save button returns to the Mods page (the settings screens'
        // parent), whose buttons are the listed mods' names.
        if let Some(back) = frames.last() {
            let names: Vec<&String> = listed.iter().map(|(_, n)| n).collect();
            let on_page = texts(back).iter().any(|t| names.contains(&&t.text));
            println!("== SCREEN {id} after the save button is back on the Mods page: {on_page}");
        }

        let after = snapshot_config(&dir);
        let mut changed: Vec<PathBuf> = Vec::new();
        for (path, bytes) in &after {
            if before.get(path) != Some(bytes) {
                changed.push(path.clone());
            }
        }
        for path in before.keys() {
            if !after.contains_key(path) {
                changed.push(path.clone());
            }
        }
        println!("== SCREEN config files changed by the save button: {changed:?}");
        if changed.is_empty() {
            failures.push(format!("{id}: the save button wrote no config change for the toggle"));
        }
        // Reopen: the toggle must still show the flipped value.
        frames.clear();
        send(STEVE_UUID, &ScreenCommand::ModConfig { mod_id: id });
        pump(&steve, &world, &mut tick, &mut frames, 3);
        let reopened = frames.last().cloned().unwrap_or_default();
        dump(&format!("{id} frame on reopen"), &reopened);
        let flipped = toggle_near(&reopened, (ox, oy));
        match flipped {
            Some(t) if t.text != before_text => {
                println!(
                    "== SCREEN {id} persisted: toggle {before_text:?} -> {:?} after reopen",
                    t.text
                );
                proved = true;
            }
            other => {
                failures.push(format!(
                    "{id}: reopened toggle is {:?}, expected flipped from {before_text:?}",
                    other.map(|t| t.text)
                ));
            }
        }
        send(STEVE_UUID, &ScreenCommand::Close);
        pump(&steve, &world, &mut tick, &mut frames, 2);
    }
    if !proved {
        failures.push("no listed mod completed open -> toggle -> Done -> reopen".into());
    }
    // The other listed mods: opening their screens at all is the evidence.
    for (id, _name) in &listed {
        if tried.contains(id) {
            continue;
        }
        frames.clear();
        send(STEVE_UUID, &ScreenCommand::ModConfig { mod_id: id.as_str() });
        pump(&steve, &world, &mut tick, &mut frames, 3);
        match frames.last() {
            Some(frame) => println!(
                "== SCREEN {id} screen opens ({} chars, {} text ops)",
                frame.len(),
                texts(frame).len()
            ),
            None => failures.push(format!("{id}: settings screen drew no frame")),
        }
        send(STEVE_UUID, &ScreenCommand::Close);
        pump(&steve, &world, &mut tick, &mut frames, 2);
    }

    println!("== mods still loaded: {:?}", bridge.mods());
    if failures.is_empty() {
        println!("== SCREEN EVIDENCE PASS");
        std::fs::remove_dir_all(&dir).ok();
    } else {
        panic!("== SCREEN EVIDENCE FAILED: {}", failures.join("; "));
    }
}
