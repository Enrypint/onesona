package dev.sona.minecraft.gui;

import dev.sona.minecraft.Sona;
import dev.sona.minecraft.State.Corner;
import dev.sona.minecraft.State.Options;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElement;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import org.joml.Quaternionf;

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
		state.bodyRot = 160;
		state.scale = 1;

		int height = options.dollSize();
		int width = height * 3 / 4;
		Corner corner = options.dollCorner();
		boolean right = corner == Corner.TOP_RIGHT || corner == Corner.BOTTOM_RIGHT;
		boolean bottom = corner == Corner.BOTTOM_LEFT || corner == Corner.BOTTOM_RIGHT;
		int x = right ? graphics.guiWidth() - width - MARGIN : MARGIN;
		int y = bottom ? graphics.guiHeight() - height - MARGIN : MARGIN;
		Preview.show(graphics, state, new Quaternionf().rotateZ((float) Math.PI), x, y, x + width, y + height);
	}
}
