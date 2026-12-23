package dev.sona.minecraft.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.mojang.blaze3d.vertex.PoseStack;
import dev.sona.minecraft.Avatars;
import dev.sona.minecraft.Painter;
import net.minecraft.client.model.ArmedModel;
import net.minecraft.client.renderer.entity.layers.ItemInHandLayer;
import net.minecraft.client.renderer.entity.state.EntityRenderState;
import net.minecraft.client.renderer.entity.state.LivingEntityRenderState;
import net.minecraft.world.entity.HumanoidArm;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/** Puts held items into the avatar's hands. */
@Mixin(ItemInHandLayer.class)
abstract class ItemInHandLayerMixin {
	@WrapOperation(method = "submitArmWithItem", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/model/ArmedModel;"
			+ "translateToHand(Lnet/minecraft/client/renderer/entity/state/EntityRenderState;Lnet/minecraft/world/entity/HumanoidArm;"
			+ "Lcom/mojang/blaze3d/vertex/PoseStack;)V"))
	private void sona$moveToHand(ArmedModel<?> model, EntityRenderState state, HumanoidArm arm, PoseStack poses, Operation<Void> original) {
		Avatars.Worn worn = state instanceof LivingEntityRenderState living ? Avatars.shown(living) : null;
		if (worn == null || !Painter.moveToHand(worn, arm == HumanoidArm.LEFT, poses)) {
			original.call(model, state, arm, poses);
		}
	}
}
