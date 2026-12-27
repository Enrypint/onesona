package dev.sona.minecraft.mixin;

import dev.sona.minecraft.Sona;
import net.minecraft.SharedConstants;
import net.minecraft.client.Camera;
import net.minecraft.client.DeltaTracker;
import net.minecraft.client.renderer.GameRenderer;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Fabric has no event for the start of a frame that also runs in menus. */
@Mixin(GameRenderer.class)
abstract class GameRendererMixin {
	@Shadow
	@Final
	private Camera mainCamera;

	@Inject(method = "extract", at = @At("HEAD"))
	private void sona$beginFrame(DeltaTracker deltaTracker, boolean advanceGameTime, CallbackInfo ci) {
		Sona.beginFrame(this.mainCamera, deltaTracker.getGameTimeDeltaTicks() / SharedConstants.TICKS_PER_SECOND);
	}
}
