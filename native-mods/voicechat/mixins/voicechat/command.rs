// `/vc …`: the voice chat's own command, answered in the chat.
fn voicechat_command(game: &mut crate::game::Game<'_>, command: &str, ran: &mut bool) {
    use voicechat_engine as vc;
    if *ran || !game.native_on(vc::ID) {
        return;
    }
    {
        let game = &*game;
        vc::load(&|k| game.native_setting(vc::ID, k));
    }
    if command.trim() == "vc menu" {
        *ran = true;
        if game.shared_active() || game.voice_offered() {
            game.native_shared_voice_menu_open();
        } else {
            vc::menu_open(None);
            if !game.native_mod_screen_open(vc::ID) {
                vc::menu_sync(false);
                game.native_chat("Use /vc status, /vc talk or /vc listen");
            }
        }
        return;
    }
    if command.split_whitespace().next() == Some("vc") && (game.shared_active() || game.voice_offered()) {
        *ran = true;
        match command.trim() {
            "vc on" | "vc listen" => {
                game.voice_set_enabled(true);
                game.voice_set_mic(false);
            }
            "vc talk" | "vc unmute" => {
                game.voice_set_enabled(true);
                game.voice_set_mic(true);
            }
            "vc mute" => game.voice_set_mic(false),
            "vc off" => game.voice_set_enabled(false),
            _ => {}
        }
        let line = if !game.voice_offered() {
            "Horizon Voice: waiting for the host to offer voice chat"
        } else if !game.voice.enabled() {
            "Horizon Voice: off. /vc listen or /vc talk"
        } else if game.voice.mic_on() {
            "Horizon Voice: microphone requested. /vc mute"
        } else {
            "Horizon Voice: listening. /vc talk to speak"
        };
        game.native_chat(line);
        return;
    }
    let Some(lines) = vc::command(command) else {
        return;
    };
    *ran = true;
    for line in lines {
        game.native_chat(&line);
    }
    for (k, v) in vc::take_store() {
        game.native_set_setting(vc::ID, &k, &v);
    }
}
