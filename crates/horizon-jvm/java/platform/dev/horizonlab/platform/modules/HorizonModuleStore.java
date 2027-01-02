package dev.horizonlab.platform.modules;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import dev.horizonlab.bridge.Natives;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.Map;

/**
 * Persists the enabled flags and settings of every Horizon module to
 * {@code <gameDir>/config/horizon-modules.json}. Written atomically on every
 * change from the module GUI, so reopening the GUI or restarting shows the saved
 * values. A missing or damaged file falls back to the modules' defaults.
 */
public final class HorizonModuleStore {
    private final Path file;
    private final Map<String, HorizonModule> modules;

    public HorizonModuleStore(Path configDir, Map<String, HorizonModule> modules) {
        this.file = configDir.resolve("horizon-modules.json");
        this.modules = modules;
    }

    public Path file() { return file; }

    public void load() {
        if (!Files.isRegularFile(file)) return;
        try {
            String text = Files.readString(file, StandardCharsets.UTF_8);
            JsonObject root = JsonParser.parseString(text).getAsJsonObject();
            JsonObject all = root.getAsJsonObject("modules");
            if (all == null) return;
            for (Map.Entry<String, JsonElement> e : all.entrySet()) {
                HorizonModule module = modules.get(e.getKey());
                if (module == null || !e.getValue().isJsonObject()) continue;
                JsonObject data = e.getValue().getAsJsonObject();
                if (data.has("enabled")) module.enabled(data.get("enabled").getAsBoolean());
                JsonObject settings = data.getAsJsonObject("settings");
                if (settings != null) {
                    for (Map.Entry<String, JsonElement> s : settings.entrySet()) {
                        JsonElement v = s.getValue();
                        Object value = v.isJsonPrimitive()
                                ? (v.getAsJsonPrimitive().isBoolean() ? v.getAsBoolean()
                                : v.getAsJsonPrimitive().isNumber() ? v.getAsDouble()
                                : v.getAsString()) : null;
                        module.set(s.getKey(), value);
                    }
                }
            }
        } catch (Exception e) {
            Natives.log("Horizon Modules: could not read " + file + ": " + e);
        }
    }

    public void save() {
        JsonObject root = new JsonObject();
        root.addProperty("version", 1);
        JsonObject all = new JsonObject();
        for (HorizonModule module : modules.values()) {
            JsonObject data = new JsonObject();
            data.addProperty("enabled", module.enabled());
            JsonObject settings = new JsonObject();
            for (Map.Entry<String, Object> s : module.settings().entrySet()) {
                Object v = s.getValue();
                if (v instanceof Boolean b) settings.addProperty(s.getKey(), b);
                else if (v instanceof Number n) settings.addProperty(s.getKey(), n.doubleValue());
                else if (v instanceof String str) settings.addProperty(s.getKey(), str);
            }
            data.add("settings", settings);
            all.add(module.id, data);
        }
        root.add("modules", all);
        try {
            Files.createDirectories(file.getParent());
            Path tmp = file.resolveSibling(file.getFileName() + ".tmp");
            Files.writeString(tmp, root.toString(), StandardCharsets.UTF_8);
            Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING);
        } catch (IOException e) {
            Natives.log("Horizon Modules: could not save " + file + ": " + e);
        }
    }
}
