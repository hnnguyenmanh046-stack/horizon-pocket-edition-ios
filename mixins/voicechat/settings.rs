// The mod's settings page: activation, microphone, volumes and the protocol.
fn voicechat_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    use voicechat_engine as vc;
    if mod_id != vc::ID {
        return;
    }
    {
        let game = &*game;
        vc::load(&|k| game.native_setting(vc::ID, k));
    }
    buttons.extend(vc::settings_buttons());
    // The iOS microphone's audio session switch, after the engine's own
    // buttons (On by default; off leaves the mic to the call trick).
    #[cfg(target_os = "ios")]
    {
        let on = game
            .native_setting(vc::ID, "ios_session")
            .map_or(true, |v| v.trim() != "off");
        buttons.push(format!(
            "iOS mic session: {}",
            if on { "On" } else { "Off" }
        ));
    }
}
