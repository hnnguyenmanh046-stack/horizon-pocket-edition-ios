// e4mc Lite's own side: the share session, the settings and the tick that
// follows the world's LAN port. The QUIClime work lives in the e4mc-client
// crate (third_party/e4mc-client); this side only decides when a session
// runs and shows what it reports in the chat.
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

pub const ID: &str = "e4mc_lite";
pub const NAME: &str = "e4mc Lite";
pub const VERSION: &str = "1.0.0";
pub const DESCRIPTION: &str =
    "Shares the LAN world over the internet through the e4mc.link relays: friends join \
     <domain>:25565 from anywhere, no shared network needed (port of e4mc)";

pub const HELP: &[&str] = &[
    "e4mc Lite 1.0.0:",
    "/e4mc — the domain friends join at, and the session's state",
    "/e4mc stop — stop sharing (the LAN world stays open)",
    "/e4mc on|off — share automatically whenever the world opens to LAN",
    "/e4mc status — the settings' state",
];

static AUTO_SHARE: AtomicBool = AtomicBool::new(true);
static USE_BROKER: AtomicBool = AtomicBool::new(true);

/// A running relay session, pinned to the LAN port it pours guests into.
struct Session {
    share: e4mc_client::Share,
    port: u16,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
/// Lines the chat shows on the game thread's next tick.
static INBOX: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// The domain of the live (or last) session, for /e4mc.
static DOMAIN: Mutex<Option<String>> = Mutex::new(None);

fn say(line: String) {
    INBOX.lock().unwrap().push(line);
}

/// Start a relay session for the LAN port. No-op while one is already running.
fn start(port: u16) {
    let mut session = SESSION.lock().unwrap();
    if session.is_some() {
        return;
    }
    say("[e4mc] Connecting to the e4mc relay...".into());
    let config = e4mc_client::Config::new(port, USE_BROKER.load(Ordering::Relaxed));
    let on_event = std::sync::Arc::new(move |event: e4mc_client::Event| match event {
        e4mc_client::Event::Shared { domain } => {
            *DOMAIN.lock().unwrap() = Some(domain.clone());
            say(format!(
                "[e4mc] The world is now reachable from the internet! Friends join \
                 '{domain}:25565' (Multiplayer > Direct Connection)"
            ));
        }
        e4mc_client::Event::Notice { message } => say(format!("[e4mc] {message}")),
        e4mc_client::Event::Closed { reason } => {
            say(format!("[e4mc] Sharing stopped ({reason})."));
        }
        e4mc_client::Event::Failed { message } => {
            say(format!("[e4mc] Could not share the world: {message}"));
        }
    });
    *session = Some(Session {
        share: e4mc_client::Share::start(config, on_event),
        port,
    });
}

/// Ask the running session (if any) to end.
fn stop_session() {
    if let Some(session) = SESSION.lock().unwrap().take() {
        session.share.stop();
        *DOMAIN.lock().unwrap() = None;
    }
}

/// The status lines /e4mc shows.
pub fn status() -> Vec<String> {
    let session = SESSION.lock().unwrap();
    let domain = DOMAIN.lock().unwrap().clone();
    let mut lines = vec![format!(
        "[e4mc] auto-share: {}, broker: {}",
        on_off(AUTO_SHARE.load(Ordering::Relaxed)),
        on_off(USE_BROKER.load(Ordering::Relaxed)),
    )];
    match (&*session, domain) {
        (Some(s), Some(domain)) => {
            lines.push(format!(
                "[e4mc] sharing LAN port {} — friends join '{domain}:25565'",
                s.port
            ));
        }
        (Some(s), None) => {
            lines.push(format!("[e4mc] session starting for LAN port {}...", s.port));
        }
        (None, Some(domain)) => {
            lines.push(format!(
                "[e4mc] the last domain was '{domain}:25565' (the session has ended)"
            ));
        }
        (None, None) => {
            lines.push("[e4mc] not sharing: open the world to LAN and the domain appears \
                        in the chat"
                .into());
        }
    }
    lines
}

fn on_off(on: bool) -> &'static str {
    if on { "ON" } else { "OFF" }
}

/// The command's own words (`words` is empty for `/e4mc`).
pub fn command(words: &[&str]) -> Vec<String> {
    match words {
        [] | ["status"] => status(),
        ["stop"] => {
            stop_session();
            vec!["[e4mc] Stopping the share (the LAN world stays open).".into()]
        }
        ["on"] => {
            AUTO_SHARE.store(true, Ordering::Relaxed);
            vec!["[e4mc] Auto-share when the world opens to LAN: ON.".into()]
        }
        ["off"] => {
            AUTO_SHARE.store(false, Ordering::Relaxed);
            vec!["[e4mc] Auto-share when the world opens to LAN: OFF (share ends \
                  with /e4mc stop)."
                .into()]
        }
        ["broker"] => {
            let now = !USE_BROKER.load(Ordering::Relaxed);
            USE_BROKER.store(now, Ordering::Relaxed);
            vec![format!(
                "[e4mc] Relay choice: {}.",
                if now {
                    "the broker picks the closest relay"
                } else {
                    "the fixed relay (HORIZON_E4MC_RELAY or test.e4mc.link)"
                }
            )]
        }
        _ => HELP.iter().map(|line| line.to_string()).collect(),
    }
}

/// The settings page's labels (Options > Mods > e4mc Lite).
pub fn labels() -> Vec<String> {
    vec![
        format!(
            "e4mc: Auto-share on Open to LAN: {}",
            on_off(AUTO_SHARE.load(Ordering::Relaxed))
        ),
        format!(
            "e4mc: Pick relay with the broker: {}",
            on_off(USE_BROKER.load(Ordering::Relaxed))
        ),
    ]
}

/// A tap on the settings page.
pub fn click(button: usize) {
    match button {
        0 => {
            let now = !AUTO_SHARE.load(Ordering::Relaxed);
            AUTO_SHARE.store(now, Ordering::Relaxed);
        }
        1 => {
            let now = !USE_BROKER.load(Ordering::Relaxed);
            USE_BROKER.store(now, Ordering::Relaxed);
        }
        _ => {}
    }
}

/// Once a tick: follow the world's published port, then show what the session said.
pub fn tick(game: &mut crate::game::Game<'_>) {
    let on = game.native_on(ID);
    // The port the world is published on, from this game's own view. The hub's
    // listener lives on the integrated server's game (a separate thread), so
    // `lan` stays empty here while hosting singleplayer: the server handle
    // answers with the published port instead. An in-process serving game
    // keeps its port in `lan`.
    let port = if let Some(server) = &game.integrated {
        server.published().unwrap_or(0)
    } else {
        game.lan.as_ref().map(|host| host.settings.port).unwrap_or(0)
    };
    let mut start_port = None;
    {
        let mut session = SESSION.lock().unwrap();
        if AUTO_SHARE.load(Ordering::Relaxed) && on && port != 0 {
            let stale = session
                .as_ref()
                .is_none_or(|s| s.port != port || !s.share.running());
            if stale {
                *session = None;
                start_port = Some(port);
            }
        } else if session.is_some() {
            // The world closed (or the mod went off): end the share.
            if let Some(s) = session.take() {
                s.share.stop();
                *DOMAIN.lock().unwrap() = None;
                say("[e4mc] The LAN world closed; sharing stopped.".into());
            }
        }
    }
    if let Some(port) = start_port {
        start(port);
    }
    let lines: Vec<String> = std::mem::take(&mut *INBOX.lock().unwrap());
    for line in lines {
        game.native_chat(&line);
    }
}
