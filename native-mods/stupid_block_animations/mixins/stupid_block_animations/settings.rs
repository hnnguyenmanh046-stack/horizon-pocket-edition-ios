// The settings page: one button per switch, each showing its value.
fn stupid_block_animations_settings(mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::native_stupid_block_animations as m;
    if mod_id != m::ID {
        return;
    }
    buttons.extend(m::setting_labels());
}
