package dev.horizonlab.bridge.fabric;

import java.util.Set;

/**
 * Which vanilla methods Horizon answers, and where they run.
 *
 * <p>This is the map the platform mod's mixin table uses ("where does this method run:
 * Horizon's Rust, the bridge's Java, or the game's own code"). It lives here, in the bridge
 * jar, so the bridge can answer it without the platform mod: the facade's stub counter
 * (horizon-jvm's {@code facade.rs}) runs against a game whose bodies are all stubs, and
 * the report that says which of those calls Horizon really answers (and which are still a
 * default) must work in that mode too, where the platform mod is off.
 *
 * <p>The sides:
 * <ul>
 *   <li>{@code rust}: Horizon's Rust answers it (the mirror's own data, or an action it
 *       owns): a mod's injection there runs against Horizon's world;</li>
 *   <li>{@code routed}: an action Horizon routes to the mirror (breaking a block, using an
 *       item, picking one up, experience orbs);</li>
 *   <li>{@code fired}: Horizon fires the event there (a tick, a join, a death): the mod's
 *       injection runs;</li>
 *   <li>{@code java}: the bridge's Java answers it (the headless client, its screens and
 *       HUD, data, registries, codecs, worldgen).</li>
 * </ul>
 *
 * <p>The rules live here once: the platform mod's {@code HorizonMixinTable.where} asks this
 * table, so the report and the mixin table cannot drift apart.
 */
public final class HorizonMethodTable {
    private HorizonMethodTable() {}

    /** Where a vanilla method runs: its side and what runs there. */
    public record Where(String side, String what) {}

    /** The actions Horizon routes to the mirror: their vanilla methods, any class of the chain. */
    public static final Set<String> BREAK = Set.of("destroyBlock", "playerWillDestroy", "playerDestroy",
            "destroy", "dropResources", "getDrops", "spawnAfterBreak", "popExperience", "mineBlock",
            "canDestroyBlock", "onDestroyedByPlayer", "removeBlock");
    public static final Set<String> RANDOM_TICK = Set.of("randomTick", "growCrops", "getGrowthSpeed",
            "advanceTree", "isRandomlyTicking", "canGrow", "grow");
    public static final Set<String> USE_ON = Set.of("useItemOn", "useWithoutItem", "useOn", "place",
            "placeBlock", "updatePlacementContext", "getPlacementState", "growCrop", "performBonemeal",
            "isValidBonemealTarget", "isBonemealSuccess", "useOnRelease");
    public static final Set<String> PICKUP = Set.of("playerTouch", "take", "add");
    public static final Set<String> XP = Set.of("playerTouch", "repairPlayerItems", "giveExperiencePoints",
            "giveExperienceLevels", "award", "tryMergeToExisting", "canMerge", "merge", "getValue");

    private static final String GAME_MODE = "net/minecraft/server/level/ServerPlayerGameMode";
    private static final String ITEM_ENTITY = "net/minecraft/world/entity/item/ItemEntity";
    private static final String ORB = "net/minecraft/world/entity/ExperienceOrb";

    /** The points Horizon fires event-like injections at (the bridge's hook calls). */
    public static final Set<String> FIRED = Set.of(
            "net/minecraft/server/MinecraftServer.loadLevel", "net/minecraft/server/MinecraftServer.tickServer",
            "net/minecraft/server/MinecraftServer.<init>",
            "net/minecraft/server/level/ServerLevel.tick", "net/minecraft/server/level/ServerLevel.<init>",
            "net/minecraft/world/level/Level.<init>",
            "net/minecraft/server/level/ServerPlayer.tick", "net/minecraft/world/entity/player/Player.tick",
            "net/minecraft/server/level/ServerPlayer.die", "net/minecraft/world/entity/LivingEntity.die",
            "net/minecraft/world/entity/LivingEntity.dropAllDeathLoot",
            "net/minecraft/server/level/ServerPlayer.restoreFrom",
            "net/minecraft/server/players/PlayerList.placeNewPlayer", "net/minecraft/server/players/PlayerList.remove",
            "net/minecraft/server/level/ServerPlayer.hurtServer", "net/minecraft/world/entity/player/Player.hurtServer",
            "net/minecraft/world/entity/LivingEntity.hurtServer",
            "net/minecraft/client/Minecraft.runTick", "net/minecraft/client/Minecraft.tick",
            GAME_MODE + ".useItem", GAME_MODE + ".destroyBlock",
            // A player's hit on and use of Horizon's entities (HorizonVanillaActions.entity).
            "net/minecraft/world/entity/player/Player.attack", "net/minecraft/world/entity/player/Player.interactOn",
            "net/minecraft/world/item/ItemStack.use",
            // A player picking a hotbar slot, getting onto a vehicle (HorizonVanillaActions).
            "net/minecraft/world/entity/player/Inventory.setSelectedSlot", "net/minecraft/world/entity/Entity.startRiding",
            // Getting off, a player's new effect (HorizonVanillaActions).
            "net/minecraft/world/entity/Entity.stopRiding", "net/minecraft/world/entity/LivingEntity.stopRiding",
            "net/minecraft/world/entity/Entity.removeVehicle", "net/minecraft/world/entity/player/Player.removeVehicle",
            "net/minecraft/world/entity/LivingEntity.addEffect",
            // A player's jump (HorizonVanillaActions.jumpStart, jumpEnd).
            "net/minecraft/world/entity/LivingEntity.jumpFromGround", "net/minecraft/world/entity/player/Player.jumpFromGround",
            // A player's teleport, in its level or to another (HorizonVanillaActions.teleportStart, teleportEnd).
            "net/minecraft/server/level/ServerPlayer.teleport");

    /**
     * Where a vanilla method runs in Horizon.
     *
     * @param owner the class that owns it, with slashes ("net/minecraft/world/entity/Entity")
     * @param method its name
     */
    public static Where where(String owner, String method) {
        String key = owner + "." + method;
        if (!owner.startsWith("net/minecraft/") && !owner.startsWith("com/mojang/")) return new Where("java", "a mod's or library's class");
        if (owner.startsWith("net/minecraft/client/") || owner.startsWith("com/mojang/blaze3d/")) {
            if (FIRED.contains(key)) return new Where("fired", "the headless client's tick");
            return new Where("java", "the headless client (screens, HUD, client ticks; not Horizon's rendering)");
        }
        // The actions Horizon routes.
        if (owner.equals(GAME_MODE) && method.equals("useItemOn")) return new Where("routed", "using a block");
        if (owner.equals(GAME_MODE) && method.equals("destroyBlock")) return new Where("routed", "breaking a block");
        if (owner.equals(ITEM_ENTITY) && PICKUP.contains(method)) return new Where("routed", "item pickup");
        if (owner.equals(ORB) && XP.contains(method)) return new Where("routed", "experience orbs");
        // A player's attack on Horizon's mobs: Player.attack runs on copies when mods patch it
        // (HorizonCombat); precipitation asks the biomes on the mirror (HorizonVanillaActions).
        if (key.equals("net/minecraft/server/PlayerAdvancements.award")) return new Where("routed", "a player's advancements (vanilla's award on the mirror)");
        if (key.equals("net/minecraft/world/entity/player/Player.attack")) return new Where("routed", "a player's attack (on copies of Horizon's mobs)");
        if (owner.equals("net/minecraft/world/level/biome/Biome") && (method.equals("shouldSnow") || method.equals("shouldFreeze")
                || method.equals("getPrecipitationAt") || method.equals("warmEnoughToRain") || method.equals("coldEnoughToSnow"))
                || key.equals("net/minecraft/server/level/ServerLevel.tickPrecipitation")) {
            return new Where("routed", "precipitation (ice, snow, cauldrons)");
        }
        if ((method.equals("causeFallDamage") || method.equals("calculateFallDamage")) && (owner.equals("net/minecraft/world/entity/LivingEntity")
                || owner.equals("net/minecraft/world/entity/player/Player") || owner.equals("net/minecraft/server/level/ServerPlayer"))) {
            return new Where("routed", "a player's fall damage");
        }
        if (FIRED.contains(key)) return new Where("fired", "Horizon fires it");
        if (owner.equals("net/minecraft/world/inventory/ResultSlot")) {
            return new Where("java", "crafting results (vanilla's onTake on copies of the grid and result)");
        }
        // The game's own data, seen from the mods' demand (the 0b report's most-called
        // stubs): the version's constants, the registry bootstrap and the creative tabs.
        // These run in the bridge's Java when the mirror loads them; Horizon has its own
        // copy of the world, but the game's own constants are the game's own.
        if (owner.equals("net/minecraft/SharedConstants")) {
            return new Where("java", "the game's own constants (version, world seed) (read in the mirror)");
        }
        if (owner.equals("net/minecraft/server/Bootstrap")) {
            return new Where("java", "the registry bootstrap (run in the mirror; Horizon has its own registries)");
        }
        if (owner.equals("net/minecraft/world/item/CreativeModeTabs")) {
            return new Where("java", "the creative tabs (the game's own data; Horizon's inventory is its own)");
        }
        if (owner.startsWith("net/minecraft/world/item/") && (method.equals("use") || method.equals("releaseUsing")
                || method.equals("finishUsingItem"))) {
            return method.equals("use") ? new Where("routed", "using an item in the air") : new Where("rust", "items in use (Horizon's)");
        }
        boolean block = owner.startsWith("net/minecraft/world/level/block/") && !owner.contains("/entity/");
        boolean item = owner.startsWith("net/minecraft/world/item/");
        if (block && RANDOM_TICK.contains(method)) return new Where("routed", "random ticks");
        if (block && BREAK.contains(method)) return new Where("routed", "breaking a block");
        if ((block || item) && USE_ON.contains(method)) return new Where("routed", "using an item on a block");
        if (item && method.equals("mineBlock")) return new Where("routed", "breaking a block");
        if (owner.equals("net/minecraft/world/entity/player/Inventory") || owner.equals("net/minecraft/world/entity/player/Player")) {
            if (method.equals("add") || method.equals("take")) return new Where("routed", "item pickup");
            if (method.startsWith("giveExperience")) return new Where("routed", "experience orbs");
        }
        // Parts the mirror runs.
        if (owner.startsWith("net/minecraft/world/level/levelgen/") || owner.startsWith("net/minecraft/world/level/chunk/")
                || owner.startsWith("net/minecraft/world/level/biome/") && !method.contains("Temperature")
                        && !method.contains("Snow") && !method.contains("Freeze") && !method.contains("Precipitation")) {
            return new Where("java", "worldgen (Java when mods change a dimension's generation)");
        }
        if (owner.startsWith("net/minecraft/world/inventory/")) return new Where("java", "menus (mods' menus; vanilla's are Horizon's)");
        if (owner.startsWith("net/minecraft/world/item/crafting/") || owner.startsWith("net/minecraft/server/packs/")
                || owner.startsWith("net/minecraft/resources/") || owner.startsWith("net/minecraft/core/")
                || owner.startsWith("net/minecraft/tags/") || owner.startsWith("net/minecraft/util/")
                || owner.startsWith("net/minecraft/nbt/") || owner.startsWith("net/minecraft/network/")
                || owner.startsWith("net/minecraft/commands/") || owner.startsWith("net/minecraft/data/")
                || owner.startsWith("net/minecraft/world/level/storage/loot/") || owner.startsWith("com/mojang/")
                || owner.equals("net/minecraft/server/ReloadableServerResources")
                || owner.startsWith("net/minecraft/server/commands/")) {
            return new Where("java", "data, registries, codecs (loaded in the mirror; Horizon has its own copy)");
        }
        if (owner.startsWith("net/minecraft/world/level/block/entity/")) {
            return new Where("java", "block entities (mods' own; vanilla's are Horizon's)");
        }
        if (owner.equals("net/minecraft/world/entity/player/Inventory")) {
            return new Where("rust", "the player's inventory (Horizon's; mirrored into Java for mods)");
        }
        if (owner.startsWith("net/minecraft/world/entity/")) {
            return new Where("rust", "entities (Horizon's; in Java for mods' own entities only)");
        }
        if (owner.startsWith("net/minecraft/world/level/block/")) return new Where("rust", "block behaviour (Horizon's; in Java for mods' blocks)");
        if (owner.startsWith("net/minecraft/world/item/")) return new Where("rust", "items (Horizon's; in Java for mods' items)");
        if (owner.startsWith("net/minecraft/server/level/ServerLevel") || owner.startsWith("net/minecraft/world/level/Level")) {
            return new Where("rust", "the level's tick (Horizon's; block reads and writes reach Horizon's world)");
        }
        if (owner.startsWith("net/minecraft/server/")) return new Where("rust", "the server (Horizon's)");
        return new Where("rust", "Horizon's");
    }

    /** The stub id's owner and method: "net/minecraft/world/entity/Entity.getX()D". */
    static String[] split(String id) {
        // The owner may be written with slashes (the class file's own name, the way the
        // facade's counter writes it) or with dots (Class.getName()). The method name
        // is what follows the last dot before the descriptor's parenthesis.
        int paren = id.indexOf('(');
        int limit = paren >= 0 ? paren : id.length();
        int dot = id.lastIndexOf('.', limit - 1);
        if (dot <= 0) return new String[] {id, ""};
        String owner = id.substring(0, dot);
        String method = paren > dot ? id.substring(dot + 1, paren) : id.substring(dot + 1);
        return new String[] {owner, method};
    }

    /** The owner in the slash form the rules are written in. */
    static String slashed(String owner) {
        return owner.indexOf('/') >= 0 ? owner : owner.replace('.', '/');
    }

    /**
     * Classifies the facade's stub calls: one "id&lt;TAB&gt;side&lt;TAB&gt;what" line per id,
     * in the order given. The ids are the counter's "class.method(desc)".
     */
    public static String[] classify(String[] ids) {
        if (ids == null) return new String[0];
        String[] out = new String[ids.length];
        for (int i = 0; i < ids.length; i++) {
            String id = ids[i] == null ? "" : ids[i];
            String[] parts = split(id);
            Where w = where(slashed(parts[0]), parts[1]);
            out[i] = id + "\t" + w.side() + "\t" + w.what();
        }
        return out;
    }
}
