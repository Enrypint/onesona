package dev.sona.minecraft.mixin;

import com.mojang.blaze3d.vertex.PoseStack;
import dev.sona.minecraft.FirstPerson;
import net.minecraft.client.renderer.FirstPersonHandsAndItemsRenderer;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.state.level.FirstPersonHandsAndItemsRenderState;
import net.minecraft.client.renderer.state.level.PlayerRenderState;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.item.ItemStack;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyVariable;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Hands items over to the visible body when the player looks down at it. */
@Mixin(FirstPersonHandsAndItemsRenderer.class)
abstract class FirstPersonHandsAndItemsRendererMixin {
	@Inject(method = "submitArmWithItem", at = @At("HEAD"), cancellable = true)
	private void sona$hideHand(
			PlayerRenderState player, FirstPersonHandsAndItemsRenderState state, float partialTicks, float xRot, InteractionHand hand,
			float attack, ItemStack item, float inverseArmHeight, PoseStack poses, SubmitNodeCollector out, int light, CallbackInfo ci
	) {
		if (FirstPerson.hidesHand(item)) {
			ci.cancel();
		}
	}

	/** The height is the last of four numbers. At 1 the item is below the screen, as while the player changes it. */
	@ModifyVariable(method = "submitArmWithItem", at = @At("HEAD"), argsOnly = true, ordinal = 3)
	private float sona$lowerHand(float inverseArmHeight) {
		return Math.min(1, inverseArmHeight + FirstPerson.lowered());
	}
}
