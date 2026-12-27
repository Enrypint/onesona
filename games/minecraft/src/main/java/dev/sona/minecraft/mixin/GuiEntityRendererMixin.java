package dev.sona.minecraft.mixin;

import com.llamalad7.mixinextras.injector.wrapmethod.WrapMethod;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.mojang.blaze3d.vertex.PoseStack;
import dev.sona.minecraft.Painter;
import net.minecraft.client.gui.render.pip.GuiEntityRenderer;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.state.gui.pip.GuiEntityRenderState;
import org.spongepowered.asm.mixin.Mixin;

/** Tells {@link Painter} when somebody is drawn into a menu, the inventory or the doll. */
@Mixin(GuiEntityRenderer.class)
abstract class GuiEntityRendererMixin {
	@WrapMethod(method = "renderToTexture(Lnet/minecraft/client/renderer/state/gui/pip/GuiEntityRenderState;"
			+ "Lcom/mojang/blaze3d/vertex/PoseStack;Lnet/minecraft/client/renderer/SubmitNodeCollector;)V")
	private void sona$drawPicture(GuiEntityRenderState state, PoseStack poses, SubmitNodeCollector out, Operation<Void> original) {
		Painter.drawPicture(() -> original.call(state, poses, out));
	}
}
