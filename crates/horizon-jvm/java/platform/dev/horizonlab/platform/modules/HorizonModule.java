package dev.horizonlab.platform.modules;

import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * One module of Horizon Modules, the Java-bridge module framework. The name is
 * deliberately distinct from Meteor Client: no Meteor source or asset is copied
 * here (Meteor is GPL-3.0; this framework is written from scratch for Horizon).
 *
 * <p>A module has an id, a category, an enabled flag and typed settings. Settings
 * are plain Java values (Boolean, Double, String) so they can be shown by
 * {@link HorizonModuleGui} and persisted by {@link HorizonModuleStore}. Cheat-style
 * effects are gated by {@link HorizonModules#allowed()}: they only run in a
 * singleplayer world or the player's own server, never on a public server.
 */
public abstract class HorizonModule {
    public enum Category {
        MOVEMENT("Movement"), PLAYER("Player"), WORLD("World"),
        CHAT("Chat"), AUTOMATION("Automation"), RENDER("Render"), HUD("Hud");

        public final String title;
        Category(String title) { this.title = title; }
    }

    public final String id;
    public final String label;
    public final Category category;
    private final Map<String, Object> settings = new LinkedHashMap<>();
    private boolean enabled;

    protected HorizonModule(String id, String label, Category category) {
        this.id = id;
        this.label = label;
        this.category = category;
    }

    /** Declares a setting with its default value; called by each module's constructor. */
    protected final void setting(String key, Object defaultValue) {
        settings.put(key, defaultValue);
    }

    public final Map<String, Object> settings() {
        return Collections.unmodifiableMap(settings);
    }

    /** Sets a setting to a value of the same type as its default, or clears it with null. */
    public final boolean set(String key, Object value) {
        Object def = settings.get(key);
        if (def == null) return false;
        if (value == null) { settings.remove(key); return true; }
        if (def instanceof Boolean) {
            if (!(value instanceof Boolean)) return false;
        } else if (def instanceof Number) {
            if (!(value instanceof Number)) return false;
            value = ((Number) value).doubleValue();
        } else if (def instanceof String) {
            if (!(value instanceof String)) return false;
        }
        settings.put(key, value);
        return true;
    }

    public final boolean enabled() { return enabled; }

    public final void enabled(boolean value) {
        if (enabled == value) return;
        enabled = value;
        if (value) onEnable(); else onDisable();
    }

    protected void onEnable() {}
    protected void onDisable() {}

    /** Called on the client tick when the module is enabled and the world is local. */
    public void onTick(net.minecraft.server.level.ServerPlayer player) {}

    /** Called for a chat message when the module is enabled and the world is local. */
    public void onChat(String message) {}
}
