package dev.sona.minecraft.gui;

import com.mojang.blaze3d.vertex.PoseStack;
import dev.sona.minecraft.Avatars;
import dev.sona.minecraft.Sona;
import dev.sona.minecraft.State.Corner;
import dev.sona.minecraft.State.Options;
import dev.sona.minecraft.mixin.LivingEntityRendererAccessor;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElement;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import org.joml.Vector3f;

/** A small copy of the player in a corner of the screen that does what the player does. */
public final class Doll implements HudElement {
	private static final int MARGIN = 4;

	@Override
	public void extractRenderState(GuiGraphicsExtractor graphics) {
		Minecraft minecraft = Minecraft.getInstance();
		LocalPlayer player = minecraft.player;
		Options options = Sona.state().options();
		if (!options.doll() || player == null || player.isSpectator()) {
			return;
		}
		AvatarRenderState state = (AvatarRenderState) minecraft.getEntityRenderDispatcher().extractEntity(player, graphics.partialTicks());
		state.shadowPieces.clear();
		state.nameTag = null;
		state.outlineColor = 0;
		state.displayFireAnimation = false;
		state.scale = 1;

		int height = graphics.guiHeight() * options.dollSize() / 100;
		int width = height * 3 / 4;
		Corner corner = options.dollCorner();
		boolean right = corner == Corner.TOP_RIGHT || corner == Corner.BOTTOM_RIGHT;
		boolean bottom = corner == Corner.BOTTOM_LEFT || corner == Corner.BOTTOM_RIGHT;
		// It looks towards the middle of the screen.
		state.bodyRot = right ? 200 : 160;
		int x = right ? graphics.guiWidth() - width - MARGIN : MARGIN;
		int y = bottom ? graphics.guiHeight() - height - MARGIN : MARGIN;
		// Whoever glides or swims lies there, and the middle of the body is not above the feet.
		PoseStack poses = new PoseStack();
		var renderer = minecraft.getEntityRenderDispatcher().getRenderer(player);
		((LivingEntityRendererAccessor) renderer).sona$setupRotations(state, poses, state.bodyRot, state.scale);
		Vector3f center = poses.last().pose().transformPosition(new Vector3f(0, Avatars.height(state) / 2, 0));
		Preview.show(graphics, state, center, new Preview.Look(0, 0), x, y, x + width, y + height);
	}
}
