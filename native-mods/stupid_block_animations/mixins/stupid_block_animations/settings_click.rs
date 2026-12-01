// A settings button: the switch flips and is saved.
fn stupid_block_animations_settings_click(mod_id: &str, button: usize) {
    use crate::game::native_stupid_block_animations as m;
    if mod_id != m::ID {
        return;
    }
    m::setting_click(button);
}
