package dev.sona.minecraft.mixin;

import com.mojang.blaze3d.vertex.PoseStack;
import dev.sona.minecraft.Painter;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.model.player.PlayerModel;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.entity.LivingEntityRenderer;
import net.minecraft.client.renderer.entity.player.AvatarRenderer;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Shows the avatar's arms in first person. */
@Mixin(AvatarRenderer.class)
abstract class AvatarRendererMixin {
	@Inject(method = "submitHand", at = @At("HEAD"), cancellable = true)
	private void sona$drawArm(
			PoseStack poses, SubmitNodeCollector out, int light, Identifier skin, ModelPart arm, boolean sleeve, CallbackInfo ci
	) {
		PlayerModel model = (PlayerModel) ((LivingEntityRenderer<?, ?, ?>) (Object) this).getModel();
		if (Painter.drawArm(model, arm == model.leftArm, poses, out, light)) {
			ci.cancel();
		}
	}
}
