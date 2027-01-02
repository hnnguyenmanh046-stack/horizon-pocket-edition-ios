package dev.horizonlab.platform.modules;

import dev.horizonlab.bridge.Natives;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;

/**
 * Event bus for Horizon Modules. Listeners are registered once by
 * {@link HorizonModules}; every dispatch first checks {@link HorizonModules#allowed()}
 * so no module effect fires on a public server, then isolates each listener so one
 * failing module cannot stop the others.
 */
public final class HorizonModuleBus {
    public interface TickListener { void tick(net.minecraft.server.level.ServerPlayer player); }
    public interface ChatListener { void chat(String message); }

    private static final List<TickListener> TICKS = new CopyOnWriteArrayList<>();
    private static final List<ChatListener> CHATS = new CopyOnWriteArrayList<>();
    private static volatile int blocked;

    private HorizonModuleBus() {}

    /** Dispatches refused by the singleplayer/own-server guard, for diagnostics. */
    public static int blocked() { return blocked; }

    public static void onTick(TickListener listener) { TICKS.add(listener); }
    public static void onChat(ChatListener listener) { CHATS.add(listener); }

    public static void fireTick(net.minecraft.server.level.ServerPlayer player) {
        if (!HorizonModules.allowed()) { blocked++; return; }
        for (TickListener listener : TICKS) {
            try { listener.tick(player); }
            catch (Throwable t) { failed("tick", t); }
        }
    }

    public static void fireChat(String message) {
        if (!HorizonModules.allowed() || message == null) { if (message != null) blocked++; return; }
        for (ChatListener listener : CHATS) {
            try { listener.chat(message); }
            catch (Throwable t) { failed("chat", t); }
        }
    }

    private static void failed(String event, Throwable t) {
        Natives.log("Horizon Modules: a " + event + " listener failed: " + t);
    }
}
