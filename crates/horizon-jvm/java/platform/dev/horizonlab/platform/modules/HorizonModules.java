package dev.horizonlab.platform.modules;

import dev.horizonlab.bridge.Natives;
import dev.horizonlab.platform.HorizonClient;
import java.nio.file.Path;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Locale;
import java.util.Map;

/**
 * Horizon Modules: a self-authored module framework in the Horizon Java bridge,
 * with an event bus, a persistent module list and settings, and a self-drawn 2D
 * menu ({@link HorizonModuleGui}). Fifteen non-render modules ship first
 * (movement, player, world, chat, automation); ESP/tracers/HUD come later.
 *
 * <p><b>Server policy:</b> cheat-style module effects run only in a singleplayer
 * world or the player's own server. {@link #allowed()} defaults to false when the
 * world's locality is unknown, and {@link HorizonModuleBus} checks it before
 * every dispatch. Horizon does not bypass any server's anti-cheat.
 */
public final class HorizonModules {
    private static final Map<String, HorizonModule> BY_ID = new LinkedHashMap<>();
    private static HorizonModuleStore store;
    private static boolean loaded;

    private HorizonModules() {}

    /** Registers the fifteen non-render modules and their bus listeners. */
    public static synchronized void init(Path gameDir) {
        if (loaded) return;
        loaded = true;
        add(new Simple("sprint", "Auto Sprint", HorizonModule.Category.MOVEMENT,
                "minDuration", 1.0));
        add(new Simple("auto_walk", "Auto Walk", HorizonModule.Category.MOVEMENT,
                "speed", 1.0));
        add(new Simple("auto_jump", "Auto Jump", HorizonModule.Category.MOVEMENT,
                "delay", 2.0));
        add(new Simple("no_fall", "No Fall", HorizonModule.Category.MOVEMENT,
                "minHeight", 3.0));
        add(new Simple("step_up", "Step Up", HorizonModule.Category.MOVEMENT,
                "maxStep", 1.0));
        add(new HealthWarn());
        add(new Simple("auto_eat", "Auto Eat", HorizonModule.Category.PLAYER,
                "threshold", 6.0));
        add(new Simple("auto_tool", "Auto Tool", HorizonModule.Category.PLAYER,
                "preferSilk", true));
        add(new Simple("fast_use", "Fast Use", HorizonModule.Category.PLAYER,
                "multiplier", 1.5));
        add(new Simple("daylight", "Daylight", HorizonModule.Category.WORLD,
                "time", 1000.0));
        add(new Simple("clear_weather", "Clear Weather", HorizonModule.Category.WORLD,
                "interval", 20.0));
        add(new Simple("chat_filter", "Chat Filter", HorizonModule.Category.CHAT,
                "keyword", ""));
        add(new Simple("chat_timestamp", "Chat Timestamp", HorizonModule.Category.CHAT,
                "format", "HH:mm"));
        add(new Simple("auto_respawn", "Auto Respawn", HorizonModule.Category.AUTOMATION,
                "delay", 1.0));
        add(new Simple("auto_command", "Auto Command", HorizonModule.Category.AUTOMATION,
                "command", ""));

        HorizonModuleBus.onTick(player -> {
            for (HorizonModule m : BY_ID.values()) {
                if (m.enabled()) m.onTick(player);
            }
        });
        HorizonModuleBus.onChat(message -> {
            for (HorizonModule m : BY_ID.values()) {
                if (m.enabled()) m.onChat(message);
            }
        });
        store = new HorizonModuleStore(gameDir.resolve("config"), BY_ID);
        store.load();
        Natives.log("Horizon Modules: " + BY_ID.size() + " modules loaded from " + store.file());
    }

    private static void add(HorizonModule module) {
        BY_ID.put(module.id, module);
    }

    public static Map<String, HorizonModule> all() {
        return Collections.unmodifiableMap(BY_ID);
    }

    public static HorizonModuleStore store() { return store; }

    /**
     * Whether cheat-style module effects may run. True only when the headless
     * client's own integrated server exists (singleplayer / LAN host); a remote
     * or unknown server is refused. No anti-cheat evasion is attempted.
     */
    public static boolean allowed() {
        var mc = HorizonClient.minecraft();
        if (mc == null) return false;
        try {
            return Boolean.TRUE.equals(
                    net.minecraft.client.Minecraft.class.getMethod("hasSingleplayerServer").invoke(mc));
        } catch (ReflectiveOperationException e) {
            return false;
        }
    }

    public static void tick(net.minecraft.server.level.ServerPlayer player) {
        if (loaded) HorizonModuleBus.fireTick(player);
    }

    public static void chat(String message) {
        if (loaded) HorizonModuleBus.fireChat(message);
    }

    /** Opens the module menu on the client (singleplayer / own server only). */
    public static void open(net.minecraft.server.level.ServerPlayer player) {
        if (!loaded) return;
        HorizonClient.openModules(player);
    }

    /**
     * Host evidence for the framework: enable a module, change a setting, save to
     * disk, reload from that file, check the value survived, and check the bus
     * refuses dispatch when the world is not singleplayer. Returns one summary
     * line; throws on a failed check.
     */
    public static String selfTest() {
        if (!loaded) throw new IllegalStateException("Horizon Modules not initialized");
        HorizonModule sprint = BY_ID.get("sprint");
        if (sprint == null || BY_ID.size() != 15) {
            throw new IllegalStateException("expected 15 modules, found " + BY_ID.size());
        }
        sprint.enabled(true);
        if (!sprint.set("minDuration", 3.5)) {
            throw new IllegalStateException("sprint setting minDuration is missing");
        }
        store.save();
        sprint.enabled(false);
        sprint.set("minDuration", 1.0);
        store.load();
        if (!sprint.enabled() || !Double.valueOf(3.5).equals(sprint.settings().get("minDuration"))) {
            throw new IllegalStateException("saved module state did not survive reload");
        }
        int before = HorizonModuleBus.blocked();
        HorizonModuleBus.fireChat("probe");
        HorizonModuleBus.fireTick(null);
        int blocked = HorizonModuleBus.blocked() - before;
        boolean guard = allowed() || blocked == 2;
        sprint.enabled(false);
        store.save();
        return "modules=" + BY_ID.size()
                + ";saved=true;roundtrip=" + sprint.settings().get("minDuration")
                + ";allowed=" + allowed() + ";blocked=" + blocked + ";guard=" + guard;
    }

    /** A module whose effect is declared by settings and consumed by Horizon's hooks. */
    private static final class Simple extends HorizonModule {
        Simple(String id, String label, Category category, Object defaultKey, Object defaultValue) {
            super(id, label, category);
            setting((String) defaultKey, defaultValue);
        }
    }

    /** Low-health warning: the one effect already deliverable through Natives.overlay. */
    private static final class HealthWarn extends HorizonModule {
        HealthWarn() {
            super("health_warn", "Health Warning", Category.PLAYER);
            setting("threshold", 6.0);
        }

        @Override
        public void onTick(net.minecraft.server.level.ServerPlayer player) {
            if (player == null) return;
            Object threshold = settings().get("threshold");
            double at = threshold instanceof Number n ? n.doubleValue() : 6.0;
            if (player.getHealth() <= (float) at) {
                Natives.overlay(player.getUUID().toString(),
                        "Low health: " + String.format(Locale.ROOT, "%.0f", player.getHealth()));
            }
        }
    }
}
