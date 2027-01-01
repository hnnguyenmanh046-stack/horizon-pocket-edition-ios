package dev.horizonlab.platform.mixin;

import dev.horizonlab.platform.HorizonMeshCapture;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.entity.state.EntityRenderState;
import net.minecraft.client.renderer.feature.ModelFeatureRenderer;
import net.minecraft.client.renderer.feature.ModelFeatureRenderer.Submit;
import net.minecraft.world.phys.Vec3;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Opens a mesh-capture window around the one place in 26.3 that holds a model, its render type and
 * its pose at the same time.
 *
 * <p>Minecraft 26.3 no longer draws an entity inside {@code EntityRenderer.render}: the renderer
 * only files a {@code Submit} record, and the geometry is exported later, when the feature renderer
 * runs {@code prepareModel}. That later call is the right seam -- {@code Submit} is a public record
 * carrying the model, the state, the {@code RenderType} (so the texture), the pose, the light, the
 * overlay and the tint, and everything the model draws happens inside its dynamic extent. Hooking
 * here means any model a mod registers through {@code submitModel} is captured without the mod
 * opting in.
 *
 * <p>Scope, stated plainly: this v1 captures the <b>local player's own model</b>. The player
 * position is both the origin the vertices are measured against and the id the phone asks for, so
 * the anchor arithmetic is only guaranteed for that entity; another entity's mesh would land at the
 * wrong offset and is deliberately not emitted.
 */
@Mixin(ModelFeatureRenderer.class)
public class HorizonModelCaptureMixin {

    /** Offsets bigger than this cannot be the player's own model, so the frame is not ours. */
    private static final double SELF_RADIUS_SQ = 1.0;

    @Inject(method = "prepareModel(Lnet/minecraft/client/renderer/feature/ModelFeatureRenderer$Submit;)V",
            at = @At("HEAD"))
    private void horizon$openCapture(Submit<?> submit, CallbackInfo info) {
        if (!(submit.state() instanceof EntityRenderState rendered)) {
            return;
        }
        Minecraft client = Minecraft.getInstance();
        LocalPlayer player = client.player;
        if (player == null) {
            return;
        }
        Vec3 at = player.position();          // 26.3 exposes position(), not getX/getY/getZ
        double dx = rendered.x - at.x;
        double dy = rendered.y - at.y;
        double dz = rendered.z - at.z;
        if (dx * dx + dy * dy + dz * dz > SELF_RADIUS_SQ) {
            return;
        }
        HorizonMeshCapture.begin(submit.renderType(), player.getUUID().toString(),
                HorizonMeshCapture.wireLight(submit.lightCoords()),
                submit.renderType().hasBlending(),
                at.x, at.y, at.z);
    }

    @Inject(method = "prepareModel(Lnet/minecraft/client/renderer/feature/ModelFeatureRenderer$Submit;)V",
            at = @At("TAIL"))
    private void horizon$closeCapture(Submit<?> submit, CallbackInfo info) {
        HorizonMeshCapture.endFrame();
    }
}
