// Each client tick on a server: where the player and the other players are,
// then the payloads the voice chat has for the server, its settings and its
// chat lines.
fn voicechat_tick(game: &mut crate::game::Game<'_>) {
    use voicechat_engine as vc;
    let Some(r) = game.remote.as_ref() else {
        return;
    };
    if !game.native_on(vc::ID) || !r.joined || r.reconfiguring.is_some() {
        vc::tick(None, &|_| None);
        return;
    }
    // iOS: the launchers (Amethyst's family) configure the microphone's
    // audio session from their own layer; this app has none, so the session
    // is set here — once, on this main thread, at the first tick on a
    // server, before any voice capture opens. The switch in Options > Mods
    // > Voice Chat turns it off for a device that chokes on it.
    #[cfg(target_os = "ios")]
    {
        // The sound card (capture and playback streams) follows the same
        // switch: with the session off, AudioIo::start must not open any
        // stream at all, or a device without a recording-capable session
        // aborts at join. Turning the switch on lets both run again.
        let session_on = game
            .native_setting(vc::ID, "ios_session")
            .map_or(false, |v| v.trim() == "on");
        vc::use_sound_card(session_on);
        if session_on {
            vc::audio::ensure_session_on_main();
        }
    }
    let address = r.session.address.clone();
    let players: Vec<(u128, [f64; 3])> = r
        .level_players
        .iter()
        .filter_map(|(&id, &uuid)| {
            let entity = game.entity(u32::try_from(id).ok()?)?;
            let [x, y, z] = game.entity_position(entity)?;
            Some((uuid, [x, y + vc::EYE_HEIGHT, z]))
        })
        .collect();
    let listener = game.native_player().map(|p| vc::mix::Listener {
        eye: [p.x, p.y + vc::EYE_HEIGHT, p.z],
        yaw: p.yaw,
    });
    let world = vc::World {
        address: &address,
        listener,
        players,
        redirect: horizon_protocol::server_redirect,
    };
    let done = {
        let game = &*game;
        vc::tick(Some(world), &|key| game.native_setting(vc::ID, key))
    };
    for (channel, data) in done.payloads {
        game.send(horizon_protocol::packets::play::Serverbound::CustomPayload(
            horizon_protocol::packets::configuration::CustomPayload { channel, data },
        ));
    }
    for (key, value) in done.store {
        game.native_set_setting(vc::ID, &key, &value);
    }
    for line in done.chat {
        game.native_chat(&line);
    }
}
