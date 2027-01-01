package dev.horizonlab.platform;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * The Java side of the mesh bridge: what a model just drew, turned into a {@link HorizonMesh}
 * frame.
 *
 * <p>This class holds the policy -- which parts exist, how quads become triangles, when a frame is
 * worth sending, and how the texture id is found. It deliberately mentions no Minecraft type, so
 * the policy can be compiled and tested against a plain JDK instead of against a 41 MB game jar.
 * The Minecraft-shaped adapter is one small mixin that forwards into the methods here.
 *
 * <p>Geometry arrives as it is drawn: {@link #vertex} takes the vertex in world space (the pose
 * matrix Minecraft is holding at that moment has already been applied) and the origin subtraction
 * turns it into "offset from the player", which is the space Horizon's draw seam expects.
 */
public final class HorizonMeshCapture {

    /** A frame at most every 125 ms: four a second is enough to follow an animation. */
    public static final long MIN_INTERVAL_NANOS = 125_000_000L;
    /** How many vertices one part holds before it is closed and a new one starts. */
    public static final int PART_VERTICES = 2044;   // four short of the contract's 2048: one quad fits
    /** Floats per vertex, matching {@link HorizonMesh#FLOATS_PER_VERTEX}. */
    public static final int STRIDE = HorizonMesh.FLOATS_PER_VERTEX;

    private HorizonMeshCapture() {}

    private static final ThreadLocal<State> LOCAL = ThreadLocal.withInitial(State::new);

    /** Everything the capture remembers about the model part being drawn right now. */
    private static final class State {
        boolean open;
        String uuid = "";
        String texture = "";
        int light;
        boolean translucent;
        double originX, originY, originZ;
        final List<HorizonMesh.Part> parts = new ArrayList<>();
        HorizonMesh.Part part;
        final float[] values = new float[PART_VERTICES * STRIDE];
        int[] indices = new int[768];
        int vertices;          // vertices committed into `values`
        int indexCount;
        int quadBase;          // first vertex of the quad being filled
        int quadSlot;          // 0..3, how many of the current quad's corners are committed
        boolean pending;       // a vertex is waiting for its attributes
        float pendingX, pendingY, pendingZ;
        float u, v;
        int r = 255, g = 255, b = 255, a = 255;
        float nx, ny, nz;
    }

    private static long lastEmit;
    private static String lastRefusal = "";
    private static List<HorizonMesh.Part> lastFrame = List.of();
    private static long frames, skipped, refused;

    /**
     * {@code LightCoordsUtil.pack} puts block light at bit 4 and sky light at bit 20; the mesh
     * contract wants block in the high byte and sky in the low one. The two layouts differ enough
     * that a wrong shift is a silently dark mesh, so the conversion lives here where it is tested.
     */
    public static int wireLight(int packedCoords) {
        return (((packedCoords >> 4) & 0xFF) << 16) | ((packedCoords >> 20) & 0xFF);
    }

    /** What the last {@link #endFrame} decided, for Horizon's log line. */
    public static String status() {
        return "frames=" + frames + " skipped=" + skipped + " refused=" + refused
                + " last=" + (lastRefusal.isEmpty() ? "sent" : lastRefusal);
    }

    /**
     * Open a capture window for one model submission.
     *
     * @param renderType the {@code RenderType} Minecraft is about to draw with, as an Object so no
     *     Minecraft type is needed here; its bound texture becomes the part's texture.
     * @param originX player position the drawn world coordinates are measured against
     * @return true when geometry drawn from now on will be collected
     */
    public static boolean begin(Object renderType, String uuid, int light, boolean translucent,
                               double originX, double originY, double originZ) {
        State s = LOCAL.get();
        if (s.open) {
            return true;                    // a nested model (a ridden horse draws a saddle): keep going
        }
        long now = System.nanoTime();
        if (uuid.isEmpty() || now - lastEmit < MIN_INTERVAL_NANOS) {
            skipped++;
            return false;
        }
        String texture = textureOf(renderType);
        if (texture == null) {
            skipped++;
            lastRefusal = "no texture in the render type";
            return false;
        }
        s.open = true;
        s.uuid = uuid;
        s.texture = texture;
        s.light = light;
        s.translucent = translucent;
        s.originX = originX;
        s.originY = originY;
        s.originZ = originZ;
        s.parts.clear();
        s.part = null;
        return true;
    }

    /** True while a capture window is open, which is what the model-part mixin asks first. */
    public static boolean active() {
        return LOCAL.get().open;
    }

    /** A model part has started: its vertices become one {@link HorizonMesh.Part}. */
    public static void startPart() {
        State s = LOCAL.get();
        if (!s.open || s.part != null) {
            return;
        }
        if (s.parts.size() >= HorizonMesh.MAX_PARTS) {
            // The contract caps parts. Send the model's geometry that already arrived instead of
            // throwing the whole frame away, which is what leaving endFrame to do it would mean.
            s.open = false;
            lastRefusal = "part cap reached";
            emitFrame(s);
            return;
        }
        HorizonMesh.Part part = new HorizonMesh.Part();
        part.name = "part-" + s.parts.size();
        part.texture = s.texture;
        part.light = s.light;
        part.translucent = s.translucent;
        // Minecraft's model stack is already folded into the vertex positions, so the part carries
        // no transform of its own; the matrix stays the identity the contract defaults to.
        part.matrix = HorizonMesh.identity();
        // A vanilla or GeckoLib box is drawn once from outside; the iOS side has no back-face
        // culling for this seam, so two-sided keeps limbs visible when the model turns around.
        part.twoSided = true;
        s.part = part;
        s.vertices = 0;
        s.indexCount = 0;
        s.quadBase = 0;
        s.quadSlot = 0;
        s.pending = false;
    }

    /** Commit the vertex waiting for its attributes. Called by the next vertex or by endPart. */
    private static void commit(State s) {
        if (!s.pending) {
            return;
        }
        s.pending = false;
        int at = s.vertices * STRIDE;
        s.values[at] = (float) (s.pendingX - s.originX);
        s.values[at + 1] = (float) (s.pendingY - s.originY);
        s.values[at + 2] = (float) (s.pendingZ - s.originZ);
        s.values[at + 3] = s.u;
        s.values[at + 4] = s.v;
        s.values[at + 5] = s.r / 255.0f;
        s.values[at + 6] = s.g / 255.0f;
        s.values[at + 7] = s.b / 255.0f;
        s.values[at + 8] = s.a / 255.0f;
        s.values[at + 9] = s.nx;
        s.values[at + 10] = s.ny;
        s.values[at + 11] = s.nz;
        s.vertices++;
        // Minecraft emits a quad as four corners; two triangles keep the same four vertices.
        s.indices = ensure(s.indices, s.indexCount + 6);
        if (s.quadSlot == 0) {
            s.quadBase = s.vertices - 1;
        }
        s.quadSlot++;
        if (s.quadSlot == 4) {
            int b = s.quadBase;
            s.indices[s.indexCount++] = b;
            s.indices[s.indexCount++] = b + 1;
            s.indices[s.indexCount++] = b + 2;
            s.indices[s.indexCount++] = b;
            s.indices[s.indexCount++] = b + 2;
            s.indices[s.indexCount++] = b + 3;
            s.quadSlot = 0;
        }
    }

    private static int[] ensure(int[] values, int needed) {
        if (needed <= values.length) {
            return values;
        }
        int[] grown = new int[Math.max(needed, values.length * 2)];
        System.arraycopy(values, 0, grown, 0, values.length);
        return grown;
    }

    /** A vertex of the part, in world space, as Minecraft's pose matrix produced it. */
    public static void vertex(float x, float y, float z) {
        State s = LOCAL.get();
        if (!s.open || s.part == null) {
            return;
        }
        commit(s);
        if (s.vertices >= PART_VERTICES) {
            finishPart(s);
            s.part = null;
            return;
        }
        s.pending = true;
        s.pendingX = x;
        s.pendingY = y;
        s.pendingZ = z;
        s.u = 0.0f;
        s.v = 0.0f;
        s.nx = 0.0f;
        s.ny = 0.0f;
        s.nz = 0.0f;
    }

    public static void uv(float u, float v) {
        State s = LOCAL.get();
        if (s.pending) {
            s.u = u;
            s.v = v;
        }
    }

    public static void color(int r, int g, int b, int a) {
        State s = LOCAL.get();
        if (s.pending) {
            s.r = r;
            s.g = g;
            s.b = b;
            s.a = a;
        }
    }

    public static void normal(float x, float y, float z) {
        State s = LOCAL.get();
        if (s.pending) {
            s.nx = x;
            s.ny = y;
            s.nz = z;
        }
    }

    /** The part Minecraft just finished drawing. */
    public static void endPart() {
        State s = LOCAL.get();
        if (s.part == null) {
            return;
        }
        finishPart(s);
        s.part = null;
    }

    private static void finishPart(State s) {
        commit(s);
        // A part may end with one or two corners of an unfinished quad. The index list only ever
        // gains a whole quad's six corners, so a dangling vertex is simply never referenced:
        // keeping the completed quads is correct, and refusing the part would drop visible geometry.
        if (s.quadSlot != 0) {
            lastRefusal = "a part ended mid-quad";
        }
        if (s.vertices > 0 && s.indexCount > 0 && s.part != null) {
            s.part.vertices = new float[s.vertices * STRIDE];
            System.arraycopy(s.values, 0, s.part.vertices, 0, s.part.vertices.length);
            s.part.indices = new int[s.indexCount];
            System.arraycopy(s.indices, 0, s.part.indices, 0, s.indexCount);
            s.parts.add(s.part);
        }
        s.vertices = 0;
        s.indexCount = 0;
        s.quadBase = 0;
        s.quadSlot = 0;
        s.pending = false;
    }

    /**
     * Close the window and hand the frame over. Called at the end of the model submission, which
     * is also where Minecraft's own vertex count for that model is known.
     */
    public static void endFrame() {
        State s = LOCAL.get();
        if (!s.open) {
            return;
        }
        endPart();
        s.open = false;
        emitFrame(s);
    }

    /**
     * Hand whatever parts have been collected to the transport. Split out of {@link #endFrame}
     * because the part cap has to send its frame from inside {@code startPart}, not wait for a
     * model that already stopped being interesting.
     */
    private static void emitFrame(State s) {
        List<HorizonMesh.Part> parts = new ArrayList<>(s.parts);
        s.parts.clear();
        lastFrame = parts;                 // what the frame held, even if the hand-off below refused it
        frames++;
        if (parts.isEmpty()) {
            skipped++;
            lastRefusal = "nothing collected";
            return;
        }
        String reason = HorizonMesh.refusal(s.uuid, parts);
        if (reason != null) {
            refused++;
            lastRefusal = reason;
            return;
        }
        lastEmit = System.nanoTime();
        refused += HorizonMesh.emit(s.uuid, parts) ? 0 : 1;
    }

    /** The parts the last {@link #endFrame} assembled: for the log line and for the fixture. */
    public static List<HorizonMesh.Part> lastFrame() {
        return lastFrame;
    }

    /** Test seam: a capture that never got a frame should not carry state into the next one. */
    public static void resetForTests() {
        State s = LOCAL.get();
        s.open = false;
        s.part = null;
        s.parts.clear();
        lastEmit = 0;
        lastFrame = List.of();
        frames = skipped = refused = 0;
        lastRefusal = "";
    }

    // ---------------------------------------------------------------------------------------------
    // Finding the texture.
    //
    // RenderType in 26.3 exposes no accessor for the texture it binds: `state` is private,
    // RenderSetup's `textures` map is package-private, and the TextureBinding record inside it is
    // package-private too. Mixin could shadow all three, but that needs a mixin per class plus an
    // interface to cross the package-private type, and `injectors.defaultRequire=1` turns any of
    // those into a load-time crash if a name moves. The chain is read reflectively instead and
    // fails into "no texture", which skips the capture rather than corrupting a frame; the fixture
    // asserts every name here against the shipped jar with javap, so a rename is a red test.
    // ---------------------------------------------------------------------------------------------

    private static Field renderTypeState;
    private static Field renderSetupTextures;
    private static Method textureBindingLocation;
    private static boolean textureChainBroken;

    /** The first bound texture that reads as a resource location, or null. */
    static String textureOf(Object renderType) {
        if (renderType == null || textureChainBroken) {
            return null;
        }
        try {
            if (renderTypeState == null) {
                renderTypeState = renderType.getClass().getDeclaredField("state");
                renderTypeState.setAccessible(true);
                Class<?> setup = renderTypeState.getType();
                renderSetupTextures = setup.getDeclaredField("textures");
                renderSetupTextures.setAccessible(true);
                @SuppressWarnings("unchecked")
                Map<String, Object> probe = (Map<String, Object>) renderSetupTextures.get(
                        renderTypeState.get(renderType));
                if (probe == null || probe.isEmpty()) {
                    return null;
                }
                textureBindingLocation = probe.values().iterator().next().getClass()
                        .getMethod("location");
                textureBindingLocation.setAccessible(true);
            }
            @SuppressWarnings("unchecked")
            Map<String, Object> textures = (Map<String, Object>) renderSetupTextures.get(
                    renderTypeState.get(renderType));
            if (textures == null) {
                return null;
            }
            String fallback = null;
            for (Map.Entry<String, Object> entry : textures.entrySet()) {
                Object location = textureBindingLocation.invoke(entry.getValue());
                if (location == null) {
                    continue;
                }
                String id = location.toString();
                if (id.indexOf(':') < 0) {
                    continue;
                }
                // The map holds the skin plus overlay, glint and creature-shot bindings. The
                // albany/diffuse binding is the one whose pixels the atlas rectangle selects.
                String key = entry.getKey().toLowerCase();
                if (key.contains("albany") || key.contains("diffuse") || key.contains("albedo")) {
                    return id;
                }
                if (fallback == null && !key.contains("glint") && !key.contains("overlay")
                        && !key.contains("shadow")) {
                    fallback = id;
                }
            }
            return fallback;
        } catch (ReflectiveOperationException | RuntimeException | StackOverflowError failure) {
            textureChainBroken = true;
            lastRefusal = "texture chain: " + failure.getClass().getSimpleName();
            return null;
        }
    }
}
