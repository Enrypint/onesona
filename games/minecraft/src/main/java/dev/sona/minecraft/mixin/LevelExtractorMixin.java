package dev.sona.minecraft.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.llamalad7.mixinextras.sugar.Local;
import dev.sona.minecraft.FirstPerson;
import net.minecraft.client.Camera;
import net.minecraft.client.renderer.entity.state.EntityRenderState;
import net.minecraft.client.renderer.entity.state.LivingEntityRenderState;
import net.minecraft.client.renderer.extract.LevelExtractor;
import net.minecraft.world.entity.Entity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/** Minecraft leaves out the body that the camera is in. With an avatar it stays. */
@Mixin(LevelExtractor.class)
abstract class LevelExtractorMixin {
	@WrapOperation(method = "extractVisibleEntities", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/Camera;isDetached()Z"))
	private boolean sona$showBody(Camera camera, Operation<Boolean> original) {
		return original.call(camera) || FirstPerson.showsBody(camera.entity());
	}

	@WrapOperation(method = "extractVisibleEntities", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/renderer/extract/"
			+ "LevelExtractor;extractEntity(Lnet/minecraft/world/entity/Entity;F)Lnet/minecraft/client/renderer/entity/state/EntityRenderState;"))
	private EntityRenderState sona$enterBody(
			LevelExtractor extractor, Entity entity, float partialTicks, Operation<EntityRenderState> original, @Local(argsOnly = true) Camera camera
	) {
		EntityRenderState state = original.call(extractor, entity, partialTicks);
		if (entity == camera.entity() && !camera.isDetached() && FirstPerson.showsBody(entity)) {
			FirstPerson.enter((LivingEntityRenderState) state);
		}
		return state;
	}
}
