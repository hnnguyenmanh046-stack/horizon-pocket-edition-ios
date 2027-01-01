package dev.horizonlab.bridge.fabric;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.stream.Stream;
import net.fabricmc.loader.api.ModContainer;

/**
 * Experimental read-only view of sound resources in Fabric-confirmed mod roots.
 * Roots may be virtual ZIP filesystems, including extracted nested mods; their Java paths
 * must never be handed to native code as operating-system paths. This is discovery order,
 * NOT Minecraft's resource-pack priority or its active overlay/filter selection.
 * A jar's nested resourcepacks/&lt;name&gt;/ folders are published as extra roots, because the
 * bridge does not query Fabric's runtime pack registry; native code appends every layer it
 * finds under the existing pack stack, so this table can add sounds but never override them.
 */
public final class FabricSoundResources {
    private FabricSoundResources() {}
    private static final int MAX_ROOTS = 4096;
    private static final int MAX_FILES_PER_ROOT = 32768;
    private static final int MAX_NAME = 1024;
    private static final int MAX_BYTES = 16 * 1024 * 1024;
    private static volatile List<Root> roots;

    /** False before discovery or if it failed; true also for a valid empty result. */
    public static boolean ready() { return roots != null; }

    private static List<Root> snapshot() throws IOException {
        List<Root> value = roots;
        if (value == null) throw new IOException("mod sound roots not ready");
        return value;
    }

    private static final class Root {
        final String mod;
        final Path path;
        Root(String mod, Path path) { this.mod = mod; this.path = path; }
    }

    /** Publish one complete, immutable root table for this JVM, never a partial list.
     * Native deferred readers retain numeric indexes, so replacing this table while any
     * of them exist could silently read a different mod. A reload needs a new protocol
     * with explicit generation handles; it must not reuse these indexes. */
    static synchronized void publish(Iterable<ModContainer> mods) throws IOException {
        if (roots != null) throw new IOException("mod sound roots already published");
        List<Root> next = new ArrayList<>();
        for (ModContainer mod : mods) {
            String id = mod.getMetadata().getId();
            // The game's own resources are already the native base, not a mod layer.
            if (id.equals("minecraft") || id.equals("java") || id.equals("fabricloader")) continue;
            for (Path root : mod.getRootPaths()) {
                if (next.size() >= MAX_ROOTS) throw new IOException("too many mod resource roots");
                next.add(new Root(id, root));
                publishNested(next, id, root);
            }
        }
        roots = Collections.unmodifiableList(next);
    }

    /**
     * A jar may ship whole resource packs under resourcepacks/&lt;name&gt;/ (Punchy's sounds do).
     * Fabric mounts those through its resource-pack registry, which this bridge never queries,
     * so each subfolder holding its own assets tree becomes an extra root here. Folders sort by
     * name for a deterministic snapshot; a symlink, an over-long name or a failed listing aborts
     * the whole publication instead of leaving a partial table. One level only: a pack inside a
     * nested pack is not a Fabric convention.
     */
    private static void publishNested(List<Root> next, String id, Path root) throws IOException {
        Path packs = root.resolve("resourcepacks");
        if (!Files.isDirectory(packs, LinkOption.NOFOLLOW_LINKS)) return;
        List<Path> children = new ArrayList<>();
        try (Stream<Path> entries = Files.list(packs)) {
            List<Path> listed = entries.collect(java.util.stream.Collectors.toList());
            for (Path entry : listed) {
                if (Files.isSymbolicLink(entry)) throw new IOException("linked resource pack root");
                if (Files.isDirectory(entry, LinkOption.NOFOLLOW_LINKS)) children.add(entry);
            }
        } catch (java.io.UncheckedIOException e) {
            throw e.getCause();
        }
        children.sort(java.util.Comparator.comparing(path -> path.getFileName().toString()));
        for (Path child : children) {
            String name = child.getFileName().toString();
            if (name.length() > MAX_NAME) throw new IOException("nested resource pack folder too long");
            if (!Files.isDirectory(child.resolve("assets"), LinkOption.NOFOLLOW_LINKS)) continue;
            if (next.size() >= MAX_ROOTS) throw new IOException("too many mod resource roots");
            next.add(new Root(id + " (resourcepacks/" + name + ")", child));
        }
    }

    /** Root ids in Fabric discovery order; duplicate mod IDs represent distinct roots. */
    public static String[] rootIds() throws IOException {
        List<Root> snapshot = snapshot();
        String[] out = new String[snapshot.size()];
        for (int i = 0; i < out.length; i++) out[i] = snapshot.get(i).mod;
        return out;
    }

    private static boolean resourceName(String name) {
        if (name == null || name.length() > MAX_NAME || !name.startsWith("assets/") || name.indexOf('\\') >= 0) return false;
        String[] parts = name.split("/", -1);
        if (parts.length < 3 || !parts[1].matches("[a-z0-9_.-]+")) return false;
        for (String part : parts) {
            if (part.isEmpty() || part.equals(".") || part.equals("..")) return false;
        }
        return (parts.length == 3 && parts[2].equals("sounds.json"))
                || (parts.length >= 4 && parts[2].equals("sounds") && name.endsWith(".ogg"));
    }

    /** Sorted sound names in one root. Errors and limits are reported, not silently truncated. */
    public static String[] names(int index) throws IOException {
        List<Root> snapshot = snapshot();
        if (index < 0 || index >= snapshot.size()) throw new IOException("invalid mod resource root");
        Path root = snapshot.get(index).path;
        Path assets = root.resolve("assets");
        if (!Files.isDirectory(assets, LinkOption.NOFOLLOW_LINKS)) return new String[0];
        List<String> found = new ArrayList<>();
        try (Stream<Path> paths = Files.walk(assets, 64)) {
            java.util.Iterator<Path> it = paths.iterator();
            int visited = 0;
            while (it.hasNext()) {
                if (++visited > 262144) throw new IOException("too many mod asset entries");
                Path path = it.next();
                if (assets.relativize(path).getNameCount() >= 64 && Files.isDirectory(path, LinkOption.NOFOLLOW_LINKS))
                    throw new IOException("mod asset tree too deep");
                if (!Files.isRegularFile(path, LinkOption.NOFOLLOW_LINKS)) continue;
                String name = root.relativize(path).toString().replace(path.getFileSystem().getSeparator(), "/");
                if (!resourceName(name)) continue;
                if (found.size() >= MAX_FILES_PER_ROOT) throw new IOException("too many mod sound resources");
                found.add(name);
            }
        } catch (java.io.UncheckedIOException e) {
            throw e.getCause();
        }
        Collections.sort(found);
        return found.toArray(new String[0]);
    }

    /** Read one valid resource with a hard cap on bytes actually inflated. */
    public static byte[] read(int index, String name) throws IOException {
        return readImpl(index, name, MAX_BYTES, true);
    }

    /** Read a prefix without inflating or copying the rest of the resource. */
    public static byte[] readHead(int index, String name, int limit) throws IOException {
        if (limit < 0 || limit > MAX_BYTES) throw new IOException("invalid sound resource prefix limit");
        return readImpl(index, name, limit, false);
    }

    private static byte[] readImpl(int index, String name, int limit, boolean complete) throws IOException {
        List<Root> snapshot = snapshot();
        if (index < 0 || index >= snapshot.size() || !resourceName(name)) throw new IOException("invalid mod sound resource");
        Path path = snapshot.get(index).path;
        // Reject links in intermediate components as well as the final file. The installed
        // mod folder must not be modified concurrently while the VM is using it.
        for (String part : name.split("/")) {
            path = path.resolve(part);
            if (Files.isSymbolicLink(path)) throw new IOException("linked sound resource");
        }
        if (!Files.isRegularFile(path, LinkOption.NOFOLLOW_LINKS)) throw new IOException("resource not found");
        InputStream opened;
        try {
            opened = Files.newInputStream(path, LinkOption.NOFOLLOW_LINKS);
        } catch (UnsupportedOperationException e) {
            // JDK ZipFS rejects NOFOLLOW_LINKS; it does not expose archive entries as links.
            // Do not silently weaken checks for unknown filesystem providers.
            if (!path.getFileSystem().provider().getScheme().equalsIgnoreCase("jar")) throw e;
            opened = Files.newInputStream(path);
        }
        try (InputStream in = opened;
             ByteArrayOutputStream out = new ByteArrayOutputStream()) {
            byte[] buffer = new byte[8192];
            int total = 0;
            while (total < limit) {
                int count = in.read(buffer, 0, Math.min(buffer.length, limit - total));
                if (count == -1) return out.toByteArray();
                if (count == 0) continue;
                out.write(buffer, 0, count);
                total += count;
            }
            if (complete && in.read() != -1) throw new IOException("mod sound resource too large");
            return out.toByteArray();
        }
    }
}
