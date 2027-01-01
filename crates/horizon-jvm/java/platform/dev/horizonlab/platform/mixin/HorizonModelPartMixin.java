package dev.horizonlab.platform.mixin;

import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.blaze3d.vertex.VertexConsumer;
import dev.horizonlab.platform.HorizonMeshCapture;
import dev.horizonlab.platform.HorizonRecordingConsumer;
import net.minecraft.client.model.geom.ModelPart;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyVariable;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Records the vertices of one model part as Minecraft draws it.
 *
 * <p>{@code ModelPart.render} is the lowest seam every entity model in the game passes through --
 * vanilla models, mod models built on {@code ModelPart}, and GeckoLib boxes all end up here, so
 * nothing has to opt in. The consumer handed to the part is replaced with
 * {@link HorizonRecordingConsumer}, which forwards every call unchanged, so the game draws exactly
 * what it would have drawn and Horizon gets a copy of the geometry. When the part returns, that
 * copy becomes one mesh part.
 *
 * <p>The recorder sits <em>inside</em> {@code UvMapping.wrap}, which the feature renderer applies
 * first, so the u and v values recorded here are already the ones the game samples with.
 */
@Mixin(ModelPart.class)
public class HorizonModelPartMixin {

    @ModifyVariable(method = "render(Lcom/mojang/blaze3d/vertex/PoseStack;Lcom/mojang/blaze3d/vertex/VertexConsumer;III)V",
            at = @At("HEAD"), argsOnly = true, ordinal = 0)
    private VertexConsumer horizon$record(VertexConsumer buffer) {
        if (!HorizonMeshCapture.active()) {
            return buffer;                 // outside a capture window: not one object allocated
        }
        HorizonMeshCapture.startPart();
        return new HorizonRecordingConsumer(buffer);
    }

    @Inject(method = "render(Lcom/mojang/blaze3d/vertex/PoseStack;Lcom/mojang/blaze3d/vertex/VertexConsumer;III)V",
            at = @At("RETURN"))
    private void horizon$finishPart(CallbackInfo info) {
        HorizonMeshCapture.endPart();
    }
}
