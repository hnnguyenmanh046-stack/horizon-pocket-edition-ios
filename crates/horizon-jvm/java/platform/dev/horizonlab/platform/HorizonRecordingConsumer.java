package dev.horizonlab.platform;

import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.blaze3d.vertex.VertexConsumer;
import org.joml.Matrix4fc;
import org.joml.Vector3f;
import org.joml.Vector3fc;

/**
 * A {@link VertexConsumer} that draws into the game's real buffer <b>and</b> mirrors each vertex
 * into {@link HorizonMeshCapture}.
 *
 * <p>Every method has to forward. If one of them forgets, the entity simply stops appearing in the
 * game's own rendering, which is a worse outcome than not capturing anything at all, so the
 * forwarding is what the fixture tests first and the recording second.
 *
 * <p>The transform arithmetic is copied from {@code VertexConsumer}'s own default methods --
 * {@code addVertex(Pose,...)} goes through {@code addVertex(Matrix4fc,...)}, which calls
 * {@code Matrix4fc.transformPosition} and hands the three floats to {@code addVertex(float,float,
 * float)}. Reproducing that chain rather than calling the delegate's defaults keeps the vertex
 * transformed exactly once; a naive {@code delegate.addVertex(pose, x, y, z)} next to a local
 * transform would have applied the pose twice.
 */
public final class HorizonRecordingConsumer implements VertexConsumer {
    private final VertexConsumer delegate;
    private final Vector3f scratch = new Vector3f();

    public HorizonRecordingConsumer(VertexConsumer delegate) {
        this.delegate = delegate;
    }

    @Override
    public VertexConsumer addVertex(float x, float y, float z) {
        delegate.addVertex(x, y, z);        // the game's buffer first: a capture must never starve it
        HorizonMeshCapture.vertex(x, y, z);
        return this;
    }

    @Override
    public VertexConsumer addVertex(PoseStack.Pose pose, float x, float y, float z) {
        return addVertex(pose.pose(), x, y, z);
    }

    @Override
    public VertexConsumer addVertex(Matrix4fc matrix, float x, float y, float z) {
        matrix.transformPosition(x, y, z, scratch);
        return addVertex(scratch.x(), scratch.y(), scratch.z());
    }

    @Override
    public VertexConsumer addVertex(Vector3fc position) {
        return addVertex(position.x(), position.y(), position.z());
    }

    @Override
    public VertexConsumer addVertex(PoseStack.Pose pose, Vector3fc position) {
        return addVertex(pose, position.x(), position.y(), position.z());
    }

    @Override
    public VertexConsumer setColor(int red, int green, int blue, int alpha) {
        delegate.setColor(red, green, blue, alpha);
        HorizonMeshCapture.color(red, green, blue, alpha);
        return this;
    }

    @Override
    public VertexConsumer setColor(int packed) {
        // Unpacking here keeps a mod that calls the packed form from being recorded as black.
        return setColor(packed & 0xFF, (packed >> 8) & 0xFF, (packed >> 16) & 0xFF, (packed >> 24) & 0xFF);
    }

    @Override
    public VertexConsumer setColor(float red, float green, float blue, float alpha) {
        return setColor((int) (red * 255.0F), (int) (green * 255.0F), (int) (blue * 255.0F),
                (int) (alpha * 255.0F));
    }

    @Override
    public VertexConsumer setUv(float u, float v) {
        delegate.setUv(u, v);
        HorizonMeshCapture.uv(u, v);
        return this;
    }

    @Override
    public VertexConsumer setNormal(float x, float y, float z) {
        delegate.setNormal(x, y, z);
        HorizonMeshCapture.normal(x, y, z);
        return this;
    }

    @Override
    public VertexConsumer setNormal(PoseStack.Pose pose, float x, float y, float z) {
        pose.transformNormal(x, y, z, scratch);
        return setNormal(scratch.x(), scratch.y(), scratch.z());
    }

    @Override
    public VertexConsumer setUv1(int u, int v) {
        delegate.setUv1(u, v);
        return this;
    }

    @Override
    public VertexConsumer setUv2(int u, int v) {
        // VertexConsumer.setLight's default lands here, so the game's light still reaches its buffer.
        delegate.setUv2(u, v);
        return this;
    }

    @Override
    public VertexConsumer setUv3(float u, float v) {
        delegate.setUv3(u, v);
        return this;
    }

    @Override
    public VertexConsumer setLineWidth(float width) {
        delegate.setLineWidth(width);
        return this;
    }
}
