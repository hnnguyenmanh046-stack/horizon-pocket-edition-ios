package dev.horizonlab.platform;

import dev.horizonlab.bridge.Natives;
import java.util.List;

/**
 * The Java side of Horizon's mesh contract: a mod's own geometry, handed to Horizon to draw.
 *
 * <p>This class only builds the payload and checks it against the same limits the Rust transport
 * applies ({@code horizon-jvm/src/mesh_input.rs}). It deliberately depends on nothing from
 * Minecraft: a {@code Part} is the numbers a mod already has after its model was baked, so the
 * seam works whether the caller is a {@code @Mixin} into an entity renderer, a model loader, or a
 * mod that hands over a debug box. Nothing here hooks a renderer by itself -- something has to
 * build the parts and call {@link #emit}, and this build wires no such hook, so a mesh appears
 * only for a mod that opts in.
 *
 * <p>Coordinate space: the vertices are in the mod's model space and {@code matrix} is that
 * part's pose. Horizon applies the pose and offsets the result from the local player's feet, then
 * subtracts the camera. The numbers are used exactly as sent -- no axis is flipped and no 1/16
 * scale is implied -- because a bridge that guesses at a mod's convention is the quickest way to
 * an upside-down or 16-times mesh. A producer written against Java's model space, where the y axis
 * points down, has to negate it itself.
 *
 * <p>Every limit is a refusal, not a clamp: {@link #emit} returns false and sends nothing, so a
 * mod either sees its mesh or sees the reason. A clamped matrix would silently park geometry in
 * the sky.
 */
public final class HorizonMesh {
    /** Floats per vertex: px, py, pz, u, v, r, g, b, a, nx, ny, nz. */
    public static final int FLOATS_PER_VERTEX = 12;
    public static final int MAX_PARTS = 8;
    public static final int MAX_PART_VERTICES = 2048;
    public static final int MAX_PART_INDICES = 6144;
    public static final int MAX_NAME_BYTES = 64;
    public static final int MAX_TEXTURE_BYTES = 192;
    public static final float MAX_COORD = 1024.0f;
    public static final float MAX_MATRIX = 100000.0f;
    public static final int MAX_LIGHT = 0x00FFFFFF;

    private HorizonMesh() {}

    /** One drawable piece of a mod's model: a cube's faces, a limb, a cape. */
    public static final class Part {
        public String name = "part";
        /** A resource location with its namespace, e.g. {@code punchy:textures/entity/arm.png}. */
        public String texture = "";
        public boolean translucent;
        /** Draw back faces too: GeckoLib boxes are single-sided and seen from inside. */
        public boolean twoSided;
        /** Packed light, block in the high half and sky in the low, as Java's client holds it. */
        public int light;
        /** The part's pose, column-major, 16 floats. */
        public float[] matrix = identity();
        public float[] vertices = new float[0];
        /** Triangle corners into {@link #vertices}; always a whole number of triangles. */
        public int[] indices = new int[0];
    }

    public static float[] identity() {
        return new float[] {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1};
    }

    /**
     * Hand a frame to Horizon for the given player. False, with the reason in Horizon's log, when
     * the payload is outside the contract; true once it has been sent, which means Horizon
     * accepted the numbers, not that anything reached the screen.
     */
    public static boolean emit(String uuid, List<Part> parts) {
        String reason = refusal(uuid, parts);
        if (reason != null) {
            Natives.log("Java mesh refused: " + reason);
            return false;
        }
        Natives.meshFrame(uuid, json(uuid, parts));
        return true;
    }

    /** The first thing wrong with this frame, or null when the contract is satisfied. */
    public static String refusal(String uuid, List<Part> parts) {
        if (uuid == null || uuid.isEmpty()) return "no player id";
        if (parts == null || parts.isEmpty()) return "no parts";
        if (parts.size() > MAX_PARTS) return "more than " + MAX_PARTS + " parts";
        for (Part p : parts) {
            if (p == null) return "a null part";
            if (!printable(p.name, MAX_NAME_BYTES)) return "part name is not printable ASCII";
            if (!printable(p.texture, MAX_TEXTURE_BYTES)) return "texture is not printable ASCII";
            if (p.texture.indexOf(':') < 0) return "texture " + p.texture + " has no namespace";
            if (p.light < 0 || p.light > MAX_LIGHT) return "packed light is out of range";
            if (p.matrix == null || p.matrix.length != 16) return "a part pose is not 16 floats";
            if (!sane(p.matrix, MAX_MATRIX)) return "a pose element is unrepresentable";
            if (p.vertices == null || p.vertices.length == 0) return "a part has no vertices";
            if (p.vertices.length % FLOATS_PER_VERTEX != 0) return "a part's floats are not whole vertices";
            if (p.vertices.length / FLOATS_PER_VERTEX > MAX_PART_VERTICES) return "a part has too many vertices";
            if (!sane(p.vertices, MAX_COORD)) return "a vertex coordinate is out of range";
            for (int i = 0; i + 11 < p.vertices.length; i += FLOATS_PER_VERTEX) {
                // Color is 0..=1 and a normal stays near unit length; the transport checks the
                // same ranges, and a producer that sends otherwise would only lose a frame.
                for (int c = 5; c <= 8; c++) if (!(p.vertices[i + c] >= 0.0f && p.vertices[i + c] <= 1.0f))
                    return "a colour component is outside 0..=1";
                for (int n = 9; n <= 11; n++) if (!(p.vertices[i + n] >= -1.5f && p.vertices[i + n] <= 1.5f))
                    return "a normal component is beyond 1.5";
            }
            int count = p.vertices.length / FLOATS_PER_VERTEX;
            if (p.indices == null || p.indices.length == 0) return "a part has no triangles";
            if (p.indices.length % 3 != 0) return "a part's indices are not whole triangles";
            if (p.indices.length > MAX_PART_INDICES) return "a part has too many indices";
            for (int index : p.indices) if (index < 0 || index >= count) return "an index is past the vertex list";
        }
        return null;
    }

    private static boolean printable(String text, int max) {
        if (text == null || text.isEmpty() || text.length() > max) return false;
        for (int i = 0; i < text.length(); i++) if (text.charAt(i) < 0x21 || text.charAt(i) > 0x7E) return false;
        return true;
    }

    private static boolean sane(float[] values, float bound) {
        for (float v : values) if (!Float.isFinite(v) || Math.abs(v) > bound) return false;
        return true;
    }

    /** The frame as the transport parses it. Numbers are printed exactly, not rounded. */
    static String json(String uuid, List<Part> parts) {
        StringBuilder out = new StringBuilder(1024);
        out.append("{\"uuid\":\"").append(quote(uuid)).append("\",\"parts\":[");
        for (int i = 0; i < parts.size(); i++) {
            Part p = parts.get(i);
            if (i > 0) out.append(',');
            out.append("{\"name\":\"").append(quote(p.name))
               .append("\",\"texture\":\"").append(quote(p.texture))
               .append("\",\"translucent\":").append(p.translucent)
               .append(",\"twoSided\":").append(p.twoSided)
               .append(",\"light\":").append(p.light)
               .append(",\"matrix\":").append(numbers(p.matrix))
               .append(",\"vertices\":").append(numbers(p.vertices))
               .append(",\"indices\":").append(numbers(p.indices))
               .append('}');
        }
        return out.append("]}").toString();
    }

    private static String numbers(float[] values) {
        StringBuilder out = new StringBuilder(values.length * 8);
        out.append('[');
        for (int i = 0; i < values.length; i++) {
            if (i > 0) out.append(',');
            out.append(Float.toString(values[i]));
        }
        return out.append(']').toString();
    }

    private static String numbers(int[] values) {
        StringBuilder out = new StringBuilder(values.length * 4);
        out.append('[');
        for (int i = 0; i < values.length; i++) {
            if (i > 0) out.append(',');
            out.append(values[i]);
        }
        return out.append(']').toString();
    }

    private static String quote(String text) {
        StringBuilder out = new StringBuilder(text.length() + 8);
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            if (c == '"' || c == '\\') out.append('\\').append(c);
            else if (c < 0x20 || c > 0x7E) out.append(String.format("\\u%04x", (int) c));
            else out.append(c);
        }
        return out.toString();
    }
}
