package dev.horizonlab.bridge.fabric;

import java.io.BufferedWriter;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;

import dev.horizonlab.bridge.Natives;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.api.DedicatedServerModInitializer;
import net.fabricmc.api.EnvType;
import net.fabricmc.api.ModInitializer;
import net.fabricmc.loader.api.ModContainer;
import net.fabricmc.loader.impl.FabricLoaderImpl;
import net.fabricmc.loader.impl.launch.knot.Knot;

/**
 * Starts Fabric Loader inside Horizon's JVM (called from Rust, horizon-jvm): Knot with
 * {@link HorizonGameProvider}, mod discovery in mods-java/ (plus Fabric API, added by the
 * bridge), Mixin on the game's classes, the game's own bootstrap (registries, as vanilla's
 * server Main does it before Fabric's hook), then the mods' {@code main} and {@code client}
 * (or {@code server}) entrypoints.
 */
public final class FabricBoot {
    private FabricBoot() {}
    private static String[] clientSession;
    public static void setClientSession(String name, String uuid, String token, String xuid, String provider) {
        clientSession = new String[] {name, uuid, token, xuid, provider};
    }
    /** One in-process handoff; credentials are never serialized or logged. */
    public static String[] takeClientSession() {
        var session = clientSession;
        clientSession = null;
        return session;
    }

    private static ClassLoader gameLoader;
    // Status reflects only Fabric startup, not mod compatibility with the real game.
    private static volatile String startupStatus = "not_started";
    private static boolean mainEntrypointsFailed;
    private static boolean clientEntrypointsFailed;
    private static boolean clientPlatformDegraded;
    public static String startupStatus() { return startupStatus; }

    /**
     * @param side "client" or "server"
     * @param version the game version Horizon plays ("26.3")
     * @param gameJar the game jar (the player's client jar, or a facade of it)
     * @param libraries the game's libraries, on Knot's class path beside the game jar
     * @param modsDir the folder of mod jars (mods-java/)
     * @param addMods more mod jars to load (Fabric API), or none
     * @param gameDir the game folder (config/ goes there)
     * @return one line per loaded mod, "id version"
     */
    public static String[] start(String side, String version, String gameJar, String[] libraries, String modsDir, String[] addMods, String gameDir) throws ReflectiveOperationException {
        startupStatus = "starting";
        mainEntrypointsFailed = false;
        clientEntrypointsFailed = false;
        clientPlatformDegraded = false;
        try {
            String[] mods = startInternal(side, version, gameJar, libraries, modsDir, addMods, gameDir);
            startupStatus = mainEntrypointsFailed ? "main_entrypoint_errors" :
                clientEntrypointsFailed ? "client_entrypoint_errors" :
                clientPlatformDegraded ? "client_platform_degraded" : "entrypoints_completed_compatibility_unverified";
            Natives.log("Java mod startup status: " + startupStatus);
            writeStatusFile(gameDir, mods);
            return mods;
        } catch (RuntimeException | Error | ReflectiveOperationException e) {
            startupStatus = "failed";
            writeStatusFile(gameDir, new String[0]);
            throw e;
        } finally {
            // Client boot normally consumes the one-shot session. If startup failed before
            // that point, do not retain its token in a static field for the rest of the run.
            clientSession = null;
        }
    }

    private static String[] startInternal(String side, String version, String gameJar, String[] libraries, String modsDir, String[] addMods, String gameDir) throws ReflectiveOperationException {
        EnvType env = "server".equals(side) ? EnvType.SERVER : EnvType.CLIENT;
        System.setProperty("fabric.skipMcProvider", "true");
        System.setProperty("fabric.modsFolder", modsDir);
        System.setProperty("fabric.noGui", "true");
        if (addMods.length > 0) {
            System.setProperty("fabric.addMods", String.join(File.pathSeparator, addMods));
        }
        HorizonGameProvider.version = version;
        HorizonGameProvider.gameJar = Paths.get(gameJar).toAbsolutePath();
        HorizonGameProvider.gameDir = Paths.get(gameDir).toAbsolutePath();
        List<Path> libs = new ArrayList<>();
        for (String library : libraries) libs.add(Paths.get(library).toAbsolutePath());
        HorizonGameProvider.libraries = libs;
        // Knot may load from the system class path only what is there: the loader, its
        // libraries and this bridge.
        List<Path> parent = new ArrayList<>();
        for (String entry : System.getProperty("java.class.path").split(File.pathSeparator)) {
            if (!entry.isEmpty()) parent.add(Paths.get(entry).toAbsolutePath().normalize());
        }
        HorizonGameProvider.parentClassPath = parent;

        Knot knot = new Knot(env);
        gameLoader = knot.init(new String[0]);
        // Mods' log lines into Horizon's log from here on (the platform's HorizonLog).
        try {
            Class.forName("dev.horizonlab.platform.HorizonLog", true, gameLoader).getMethod("install").invoke(null);
        } catch (ClassNotFoundException e) {
            // No platform mod: the console has them.
        }
        FabricLoaderImpl loader = FabricLoaderImpl.INSTANCE;
        bootstrapGame();
        loader.prepareModInit(HorizonGameProvider.gameDir, null);
        if (env == EnvType.CLIENT) {
            // Horizon's headless client, which mods' code reaches (Minecraft.getInstance()): made
            // first, as a client's Minecraft starts Fabric's entrypoints from its constructor.
            // Then the mods' injections at that start, before the entrypoints (gameStart).
            try {
                Class<?> client = Class.forName("dev.horizonlab.platform.HorizonClient", true, gameLoader);
                client.getMethod("boot", String.class).invoke(null, gameDir);
                client.getMethod("gameStart", boolean.class).invoke(null, false);
            } catch (ClassNotFoundException e) {
                // No platform mod: no headless client.
            }
        }
        try {
            loader.invokeEntrypoints("main", ModInitializer.class, ModInitializer::onInitialize);
        } catch (RuntimeException e) {
            // Fabric stops every mod for one that fails here. Horizon keeps the others: on a
            // phone with several mods, one bad jar must not lose the rest. The failure stays
            // in the log (naming the mod) and in the startup status; the mod itself is dead.
            mainEntrypointsFailed = true;
            Throwable root = e;
            while (root.getCause() != null && root.getCause() != root) root = root.getCause();
            Natives.log("A mod's initializer failed (skipped, boot continues): " + e.getMessage() + ", caused by " + root);
            StackTraceElement[] frames = root.getStackTrace();
            for (int f = 0; f < Math.min(frames.length, 25); f++) Natives.log("    at " + frames[f]);
            for (Throwable other : e.getSuppressed()) {
                Throwable cause = other;
                while (cause.getCause() != null && cause.getCause() != cause) cause = cause.getCause();
                Natives.log("  and: " + other.getMessage() + ", caused by " + cause);
            }
        }
        if (env == EnvType.CLIENT) {
            // Every client entrypoint runs, then Fabric throws what failed: a mod whose client
            // code needs more of a client than the headless one has loses that, not the rest.
            try {
                loader.invokeEntrypoints("client", ClientModInitializer.class, ClientModInitializer::onInitializeClient);
            } catch (RuntimeException e) {
                clientEntrypointsFailed = true;
                Throwable root = e;
                while (root.getCause() != null && root.getCause() != root) root = root.getCause();
                Natives.log("Some mods' client code failed (their screens may be missing): " + e.getMessage()
                        + ", caused by " + root);
                StackTraceElement[] frames = root.getStackTrace();
                for (int f = 0; f < Math.min(frames.length, 12); f++) Natives.log("    at " + frames[f]);
                // Each other entrypoint that failed (Fabric adds them as suppressed).
                for (Throwable other : e.getSuppressed()) {
                    Throwable cause = other;
                    while (cause.getCause() != null && cause.getCause() != cause) cause = cause.getCause();
                    Natives.log("  and: " + other.getMessage() + ", caused by " + cause);
                }
            }
            try {
                Class<?> client = Class.forName("dev.horizonlab.platform.HorizonClient", true, gameLoader);
                client.getMethod("gameStart", boolean.class).invoke(null, true);
                try {
                    client.getMethod("finish").invoke(null);
                    // Older platform jars lack this signal: mark them unknown/degraded rather
                    // than claiming complete client startup. False is still not proof of gameplay.
                    try {
                        clientPlatformDegraded = Boolean.TRUE.equals(client.getMethod("startupDegraded").invoke(null));
                    } catch (NoSuchMethodException e) {
                        clientPlatformDegraded = true;
                        Natives.log("Java client: platform has no startup health signal; status unverified");
                    }
                } catch (java.lang.reflect.InvocationTargetException e) {
                    Throwable root = e;
                    while (root.getCause() != null && root.getCause() != root) root = root.getCause();
                    Natives.log("Horizon's headless client could not be set up: " + root);
                    StackTraceElement[] frames = root.getStackTrace();
                    for (int f = 0; f < Math.min(frames.length, 20); f++) Natives.log("    at " + frames[f]);
                    throw e;
                }
            } catch (ClassNotFoundException e) {
                // No platform mod.
            }
        } else {
            try {
                loader.invokeEntrypoints("server", DedicatedServerModInitializer.class, DedicatedServerModInitializer::onInitializeServer);
            } catch (RuntimeException e) {
                // As with "main" above: one mod's server entrypoint must not lose the rest.
                mainEntrypointsFailed = true;
                Throwable root = e;
                while (root.getCause() != null && root.getCause() != root) root = root.getCause();
                Natives.log("A mod's server initializer failed (skipped, boot continues): " + e.getMessage() + ", caused by " + root);
            }
        }
        freezeRegistries();
        if (env == EnvType.CLIENT) {
            // Minecraft's constructor goes on to its options: the mods' injections there.
            try {
                Class.forName("dev.horizonlab.platform.HorizonClient", true, gameLoader).getMethod("optionsStart").invoke(null);
            } catch (ClassNotFoundException e) {
                // No platform mod.
            } catch (ReflectiveOperationException e) {
                Natives.log("The client's start at its options failed: " + (e.getCause() != null ? e.getCause() : e));
            }
        }
        List<String> mods = new ArrayList<>();
        for (ModContainer mod : loader.getAllMods()) {
            mods.add(mod.getMetadata().getId() + " " + mod.getMetadata().getVersion().getFriendlyString());
        }
        try {
            FabricSoundResources.publish(loader.getAllMods());
        } catch (java.io.IOException | RuntimeException e) {
            // This optional experimental view must not turn a successful Fabric boot into a
            // failure. No partial discovery is published, and no sound support is implied.
            Natives.log("Java mod sound resource discovery failed: " + e);
        }
        Natives.log("Fabric Loader discovered " + mods.size() + " mods; in-game compatibility not verified");
        return mods.toArray(new String[0]);
    }

    /**
     * What vanilla's server Main runs before Fabric calls the entrypoints: the version, then
     * the built-in registries (blocks, items, entity types...) and their check. Pure Java data,
     * as the data generator runs it: no world, no window.
     */
    private static void bootstrapGame() throws ReflectiveOperationException {
        long started = System.nanoTime();
        Class<?> constants;
        try {
            constants = Class.forName("net.minecraft.SharedConstants", true, gameLoader);
        } catch (ClassNotFoundException e) {
            Natives.log("No Minecraft bootstrap: the game jar holds no net.minecraft.SharedConstants");
            return;
        }
        constants.getMethod("tryDetectVersion").invoke(null);
        Class<?> bootstrap = Class.forName("net.minecraft.server.Bootstrap", true, gameLoader);
        bootstrap.getMethod("bootStrap").invoke(null);
        bootstrap.getMethod("validate").invoke(null);
        Natives.log("Minecraft bootstrap done in " + (System.nanoTime() - started) / 1_000_000 + " ms");
    }

    /**
     * Freezes the built-in registries once the mods have registered their content, as Fabric
     * API's MainMixin does right after the entrypoints (Fabric API delays vanilla's freeze).
     */
    private static void freezeRegistries() {
        try {
            Class<?> registries = Class.forName("net.minecraft.core.registries.BuiltInRegistries", true, gameLoader);
            registries.getMethod("bootStrap").invoke(null);
            Class<?> tabs = Class.forName("net.minecraft.world.item.CreativeModeTabs", true, gameLoader);
            tabs.getMethod("validate").invoke(null);
        } catch (ClassNotFoundException e) {
            // Not a Minecraft game jar (the bridge's own tests).
        } catch (ReflectiveOperationException e) {
            Natives.log("Freezing the registries failed: " + (e.getCause() != null ? e.getCause() : e));
        }
    }

    /** A game or mod class, loaded and initialized by Knot, so Mixins apply to it. */
    public static Class<?> gameClass(String name) throws ClassNotFoundException {
        if (gameLoader == null) throw new IllegalStateException("Fabric Loader is not started");
        return Class.forName(name.replace('/', '.'), true, gameLoader);
    }

    /** Writes one line per loaded mod to {@code mods-java-status.txt} in the game folder so the
     * launcher's "Java mods" screen and any diagnostic reader can see what Fabric loaded and
     * what the startup status was, without parsing the log. Never fails startup: a write error
     * is logged and swallowed. */
    private static void writeStatusFile(String gameDir, String[] loaded) {
        try {
            Path status = Paths.get(gameDir).resolve("mods-java-status.txt");
            List<String> lines = new ArrayList<>();
            lines.add("status=" + startupStatus);
            for (String mod : loaded) {
                lines.add("loaded=" + mod);
            }
            try (BufferedWriter writer = Files.newBufferedWriter(status)) {
                for (String line : lines) {
                    writer.write(line);
                    writer.newLine();
                }
            }
        } catch (IOException e) {
            Natives.log("Writing mods-java-status.txt failed: " + e);
        }
    }
}
