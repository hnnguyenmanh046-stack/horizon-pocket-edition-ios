//! The launcher's "Java mods" screen: one row per Java mod in `mods-java/`,
//! with its state (loaded at last boot / error with reason / not confirmed),
//! a heavy mark, and a per-mod toggle (enabled `<->` `.disabled`).
//!
//! The bridge writes `logs/java-mods-status.json` under the game folder
//! (`horizon-jvm`'s `java_bridge_log` and `java_mod_manager`). This screen
//! reads that file and the folder's file names, and flips a mod's enabled
//! state by renaming the file. Changes take effect on the next game start.
//!
//! Reachable from the launcher's top bar as the "Java mods" page.

use super::*;
use crate::glass_ui::{self as ui, white};
use horizon_theme::glass::{ink, radius};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// `logs/java-mods-status.json` under the game folder.
const STATUS_FILE: &str = "logs/java-mods-status.json";

/// The game folder that holds `mods-java/` and `logs/`. Falls back through
/// a few locations so the screen works on desktop as well as iOS.
fn game_folder() -> Option<PathBuf> {
    let data = backend::data_dir();
    // The game folder beside the launcher data.
    let minecraft = data.join("minecraft");
    if minecraft.join("mods-java").exists() || minecraft.join("logs").exists() {
        return Some(minecraft);
    }
    // The launcher data dir itself (some layouts keep mods-java there).
    if data.join("mods-java").exists() || data.join("logs").exists() {
        return Some(data);
    }
    // The game's own Documents-style folder on iOS (HOME/Documents).
    if let Some(home) = dirs::home_dir() {
        let docs = home.join("Documents");
        if docs.join("mods-java").exists() || docs.join("logs").exists() {
            return Some(docs);
        }
    }
    None
}

/// The `mods-java/` folder beside the game folder.
fn mods_dir() -> Option<PathBuf> {
    game_folder().map(|g| g.join("mods-java"))
}

/// One row of the bridge's status file.
#[derive(Clone, Debug, Deserialize)]
struct StatusRow {
    file: String,
    id: String,
    name: String,
    version: String,
    state: String,
    reason: String,
    heavy: bool,
    loaded: bool,
}

/// Read the bridge's per-mod status file, if any.
fn read_status() -> Option<Vec<StatusRow>> {
    let folder = game_folder()?;
    let path = folder.join(STATUS_FILE);
    let text = fs::read_to_string(&path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let mods = value.get("mods")?.as_array()?;
    let rows: Vec<StatusRow> = mods
        .iter()
        .filter_map(|m| serde_json::from_value::<StatusRow>(m.clone()).ok())
        .collect();
    Some(rows)
}

/// Enabled state per mod id, from the `mods-java/` file names
/// (enabled = `name.jar`, disabled = `name.jar.disabled`).
fn mod_states() -> BTreeMap<String, bool> {
    let mut states = BTreeMap::new();
    if let Some(dir) = mods_dir() {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let base = name.strip_suffix(".disabled").unwrap_or(&name);
                if Path::new(base)
                    .extension()
                    .map_or(false, |ext| ext.eq_ignore_ascii_case("jar"))
                {
                    states.insert(base.to_string(), !name.ends_with(".disabled"));
                }
            }
        }
    }
    states
}

/// Flip mod `id`'s enabled state by renaming the file.
fn toggle_mod(id: &str, enable: bool) -> Result<(), String> {
    let dir = mods_dir().ok_or("mods-java folder not found")?;
    let active = dir.join(format!("{id}.jar"));
    let disabled = dir.join(format!("{id}.jar.disabled"));
    if enable {
        if !disabled.exists() {
            return Ok(()); // already enabled
        }
        std::fs::hard_link(&disabled, &active).map_err(|e| e.to_string())?;
        std::fs::remove_file(&disabled).map_err(|e| e.to_string())?;
    } else {
        if !active.exists() {
            return Ok(()); // already disabled
        }
        std::fs::hard_link(&active, &disabled).map_err(|e| e.to_string())?;
        std::fs::remove_file(&active).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Whether any enabled mod is marked heavy (>12 MiB or a known heavy id).
fn any_heavy_enabled(rows: &[StatusRow], states: &BTreeMap<String, bool>) -> bool {
    rows.iter().any(|r| {
        r.heavy && states.get(&r.id).copied().unwrap_or(!r.file.ends_with(".disabled"))
    })
}

impl Launcher {
    /// The "Java mods" page: one row per mod with state, reason, heavy mark, toggle.
    pub(super) fn java_mods_page(&mut self, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let rows = read_status().unwrap_or_default();
        let states = mod_states();
        let heavy_warn = any_heavy_enabled(&rows, &states);

        let head = div()
            .flex()
            .flex_row()
            .items_end()
            .justify_between()
            .gap(px(20.))
            .pt(px(40. - crate::glass::CONTENT_INSET))
            .mb(px(28.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(tr("Java mods").to_string())
                    .child(
                        ui::text(13., FontWeight::NORMAL, 0.55).child(
                            tr("Each mod one line: loaded at last boot, error with reason, or not confirmed. Toggle takes effect on restart.")
                                .to_string(),
                        ),
                    ),
            )
            .child(
                ui::text(13., FontWeight::MEDIUM, if heavy_warn { 1.0 } else { 0.6 })
                    .text_color(if heavy_warn { ui::warn() } else { white(ink::QUIET) })
                    .child(
                        tr("One or more enabled mods are heavy for 4 GB phones; they may be skipped at boot.")
                            .to_string(),
                    ),
            );

        let list = crate::glass::plate(radius::PANEL)
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .p(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(8.))
                    .bg(white(0.03))
                    .child(ui::text(13., FontWeight::MEDIUM, ink::FULL).child(tr("Mod")))
                    .child(
                        div()
                            .flex_1()
                            .child(ui::text(13., FontWeight::MEDIUM, ink::FULL).child(tr("State"))),
                    )
                    .child(ui::text(13., FontWeight::MEDIUM, ink::FULL).child(tr("Reason")))
                    .child(ui::text(13., FontWeight::MEDIUM, ink::FULL).child(tr("Heavy")))
                    .child(ui::text(13., FontWeight::MEDIUM, ink::FULL).child(tr("Enabled"))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(self.rows_list(cx, &rows, &states)),
            );

        let notice = if rows.is_empty() {
            ui::text(14., FontWeight::NORMAL, 0.6)
                .px(px(16.))
                .py(px(24.))
                .child(
                    if game_folder().is_none() {
                        tr("The game folder isn't found yet; start Horizon once to create it.")
                            .to_string()
                    } else {
                        tr("No Java mods found. Put Fabric mod jars in `mods-java/` beside the game folder.")
                            .to_string()
                    },
                )
        } else {
            div()
        };

        crate::glass::plate(radius::PANEL)
            .p(px(20.))
            .child(head)
            .child(list)
            .child(notice.mt(px(16.)))
    }

    /// The mod rows: one per status entry, with a toggle switch.
    fn rows_list(
        &mut self,
        cx: &mut Context<Self>,
        rows: &[StatusRow],
        states: &BTreeMap<String, bool>,
    ) -> Div {
        let t = self.theme;
        let mut rows_div = div().flex().flex_col().min_w_0();
        for row in rows {
            let enabled = states.get(&row.id).copied().unwrap_or(true);
            let loaded = row.loaded;
            let state_text = if loaded {
                tr("loaded").to_string()
            } else if !row.state.is_empty() && row.state != "ready" {
                format!("error: {}", row.reason)
            } else {
                tr("not confirmed").to_string()
            };
            let state_tone = if loaded {
                ui::live()
            } else if !row.state.is_empty() && row.state != "ready" {
                ui::danger()
            } else {
                white(ink::QUIET)
            };
            let heavy_mark = if row.heavy {
                tr("nặng").to_string()
            } else {
                String::new()
            };
            let id = row.id.clone();
            let on = enabled;
            rows_div = rows_div.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(7.))
                    .border_bottom_1()
                    .border_color(white(0.08))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                ui::text(13., FontWeight::MEDIUM, ink::FULL)
                                    .child(format!("{} {}", row.name, row.version)),
                            )
                            .child(
                                ui::text(12., FontWeight::NORMAL, 0.5)
                                    .child(row.id.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(ui::text(13., FontWeight::NORMAL, state_tone).child(state_text)),
                    )
                    .child(
                        ui::text(12., FontWeight::NORMAL, 0.5)
                            .child(heavy_mark)
                            .text_color(if row.heavy { ui::warn() } else { white(0.35) }),
                    )
                    .child(
                        switch(
                            format!("java-mods-toggle-{}", id),
                            on,
                            &t,
                        )
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                let next = !on;
                                let _ = toggle_mod(&id, next);
                                cx.notify();
                            },
                        )),
                    ),
            );
        }
        rows_div
    }
}
