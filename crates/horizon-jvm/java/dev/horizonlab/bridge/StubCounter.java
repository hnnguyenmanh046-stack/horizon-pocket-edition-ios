package dev.horizonlab.bridge;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/**
 * Counts calls into facade stubs (Minecraft methods replaced by a default-returning body,
 * see horizon-jvm's {@code facade.rs}). The first call of each {@code class.method(desc)}
 * is logged once; {@link #report()} is the sorted most-called-first list the Rust side
 * writes to the bridge log, so the next natives to wire are picked from evidence.
 *
 * <p>Every facade stub calls {@link #hit(String)} first. The class is also copied into the
 * facade jar itself (facade.rs), so a JVM that loads facade classes without the bridge jar
 * on its class path still resolves it. Disable with {@code -Dhorizon.stubCounter=0}.
 */
public final class StubCounter {
    private StubCounter() {}

    public static volatile boolean enabled =
            !"0".equals(System.getProperty("horizon.stubCounter", "1"));

    private static final Map<String, Integer> COUNTS = new HashMap<>();

    public static void hit(String id) {
        if (!enabled) {
            return;
        }
        boolean first;
        synchronized (COUNTS) {
            Integer n = COUNTS.get(id);
            first = n == null;
            COUNTS.put(id, first ? 1 : n + 1);
        }
        if (first) {
            String line = "[facade-stub] first call: " + id;
            try {
                Natives.log(line);
            } catch (Throwable t) {
                // No bridge natives in this JVM (a facade-only test): the game log file has it.
                System.err.println(line);
            }
        }
    }

    /** One {@code count<TAB>class.method(desc)} line per stub, most called first. */
    public static String report() {
        List<Map.Entry<String, Integer>> rows;
        synchronized (COUNTS) {
            rows = new ArrayList<>(COUNTS.entrySet());
        }
        rows.sort((a, b) -> {
            int byCount = Integer.compare(b.getValue(), a.getValue());
            return byCount != 0 ? byCount : a.getKey().compareTo(b.getKey());
        });
        StringBuilder out = new StringBuilder();
        for (Map.Entry<String, Integer> row : rows) {
            out.append(row.getValue()).append('\t').append(row.getKey()).append('\n');
        }
        return out.toString();
    }

    public static void reset() {
        synchronized (COUNTS) {
            COUNTS.clear();
        }
    }
}
