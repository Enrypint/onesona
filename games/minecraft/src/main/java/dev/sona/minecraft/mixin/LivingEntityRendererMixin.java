package dev.sona.minecraft.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.mojang.blaze3d.vertex.PoseStack;
import dev.sona.minecraft.Armour;
import dev.sona.minecraft.Avatars;
import dev.sona.minecraft.Painter;
import dev.sona.minecraft.Sona;
import net.minecraft.client.model.EntityModel;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.model.Model;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.entity.LivingEntityRenderer;
import net.minecraft.client.renderer.entity.layers.CustomHeadLayer;
import net.minecraft.client.renderer.entity.layers.HumanoidArmorLayer;
import net.minecraft.client.renderer.entity.layers.ItemInHandLayer;
import net.minecraft.client.renderer.entity.layers.RenderLayer;
import net.minecraft.client.renderer.entity.layers.SpinAttackEffectLayer;
import net.minecraft.client.renderer.entity.layers.WingsLayer;
import net.minecraft.client.renderer.entity.state.EntityRenderState;
import net.minecraft.client.renderer.entity.state.LivingEntityRenderState;
import net.minecraft.client.renderer.rendertype.RenderType;
import net.minecraft.client.renderer.texture.UvMapping;
import net.minecraft.world.entity.LivingEntity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Swaps the body of players and mobs for an avatar. Name tag, shadow and fire are drawn elsewhere and stay. */
@Mixin(LivingEntityRenderer.class)
abstract class LivingEntityRendererMixin<T extends LivingEntity, S extends LivingEntityRenderState, M extends EntityModel<? super S>> {
	private static final String SUBMIT = "submit(Lnet/minecraft/client/renderer/entity/state/LivingEntityRenderState;"
			+ "Lcom/mojang/blaze3d/vertex/PoseStack;Lnet/minecraft/client/renderer/SubmitNodeCollector;"
			+ "Lnet/minecraft/client/renderer/state/level/CameraRenderState;)V";

	@Shadow
	protected M model;

	@Shadow
	protected abstract void setupRotations(S state, PoseStack poses, float bodyRot, float scale);

	@Shadow
	protected abstract void scale(S state, PoseStack poses);

	@Inject(
			method = "extractRenderState(Lnet/minecraft/world/entity/LivingEntity;"
					+ "Lnet/minecraft/client/renderer/entity/state/LivingEntityRenderState;F)V",
			at = @At("TAIL"))
	private void sona$dress(T entity, S state, float partialTicks, CallbackInfo ci) {
		Avatars.dress(entity, state, this.model);
	}

	@WrapOperation(method = SUBMIT, at = @At(value = "INVOKE", target = "Lnet/minecraft/client/renderer/SubmitNodeCollector;"
			+ "submitModel(Lnet/minecraft/client/model/Model;Ljava/lang/Object;Lcom/mojang/blaze3d/vertex/PoseStack;"
			+ "Lnet/minecraft/client/renderer/rendertype/RenderType;IIILnet/minecraft/client/renderer/texture/UvMapping;I)V"))
	private void sona$drawBody(
			SubmitNodeCollector out, Model<?> model, Object object, PoseStack poses, RenderType type, int light, int overlay, int tint,
			UvMapping uv, int outline, Operation<Void> original
	) {
		@SuppressWarnings("unchecked")
		S state = (S) object;
		Avatars.Worn worn = Avatars.worn(state);
		if (worn != null) {
			this.model.setupAnim(state);
			PoseStack upright = new PoseStack();
			upright.scale(state.scale, state.scale, state.scale);
			this.setupRotations(state, upright, worn.bodyRot(), state.scale);
			upright.scale(-1, -1, 1);
			this.scale(state, upright);
			upright.translate(0, -1.501F, 0);
			if (Painter.drawBody(worn, state, this.model, poses, out, type, light, overlay, tint, upright.last().pose())) {
				return;
			}
		}
		original.call(out, model, object, poses, type, light, overlay, tint, uv, outline);
	}

	/** Most layers are made for the blocky body, so an avatar goes without them. {@link Armour} fits itself. */
	@WrapOperation(method = SUBMIT, at = @At(value = "INVOKE", target = "Lnet/minecraft/client/renderer/entity/layers/RenderLayer;"
			+ "submit(Lcom/mojang/blaze3d/vertex/PoseStack;Lnet/minecraft/client/renderer/SubmitNodeCollector;I"
			+ "Lnet/minecraft/client/renderer/entity/state/EntityRenderState;FF)V"))
	private void sona$drawLayer(
			RenderLayer<?, ?> layer, PoseStack poses, SubmitNodeCollector out, int light, EntityRenderState state, float yRot, float xRot,
			Operation<Void> original
	) {
		Avatars.Worn worn = Avatars.worn((LivingEntityRenderState) state);
		if (worn == null || !worn.isShown() && !worn.fromInside()) {
			original.call(layer, poses, out, light, state, yRot, xRot);
			return;
		}
		poses.pushPose();
		boolean fits = worn.isShown() && switch (layer) {
			case ItemInHandLayer<?, ?> _ -> worn.holdsItems();
			// Children have armour of another shape.
			case HumanoidArmorLayer<?, ?, ?> _ -> Sona.state().options().armour() && !((LivingEntityRenderState) state).isBaby;
			case CustomHeadLayer<?, ?> _ ->
					!worn.fromInside() && Sona.state().options().headItems() && Painter.moveToHead(worn, this.model, poses);
			case WingsLayer<?, ?> _ -> {
				Painter.moveToBack(worn, (HumanoidModel<?>) this.model, poses);
				yield !worn.fromInside();
			}
			case SpinAttackEffectLayer _ -> !worn.fromInside();
			default -> false;
		};
		if (fits) {
			original.call(layer, poses, out, light, state, yRot, xRot);
		}
		poses.popPose();
	}
}
