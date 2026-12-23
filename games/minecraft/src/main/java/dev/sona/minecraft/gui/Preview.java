package dev.sona.minecraft.gui;

import dev.sona.minecraft.Avatars;
import dev.sona.minecraft.Character;
import dev.sona.minecraft.State;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.gui.navigation.FocusNavigationEvent;
import net.minecraft.client.gui.ComponentPath;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.client.resources.DefaultPlayerSkin;
import net.minecraft.client.sounds.SoundManager;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import net.minecraft.util.CommonColors;
import net.minecraft.world.entity.EntityTypes;
import org.joml.Quaternionf;
import org.joml.Vector3f;
import org.jspecify.annotations.Nullable;

/** The worn avatar standing idle. Dragging turns it, like the skins in Minecraft's own menus. */
final class Preview extends AbstractWidget {
	private static final float SENSITIVITY = 2.5F;
	private static final float MOST_TILT = 50;
	/** Space above and below, as a share of the height. */
	private static final float MARGIN = 0.08F;

	private String avatar = "";
	private @Nullable Character character;
	private Component message = CommonComponents.EMPTY;
	private float turn = 30;
	private float tilt = -5;

	Preview() {
		super(0, 0, 0, 0, CommonComponents.EMPTY);
	}

	void show(State state) {
		if (!this.avatar.equals(state.settings().avatar())) {
			this.close();
			this.avatar = state.settings().avatar();
			this.character = this.avatar.isEmpty() ? null : Character.wearing(this.avatar);
		}
		State.Wearing wearing = state.wearing();
		this.message = wearing == null || wearing.status().equals("ready") ? CommonComponents.EMPTY
				: wearing.status().equals("loading") ? Component.translatable("sona.loading") : Component.literal(wearing.reason());
	}

	void close() {
		if (this.character != null) {
			this.character.close();
			this.character = null;
		}
		this.avatar = "";
	}

	@Override
	protected void extractWidgetRenderState(GuiGraphicsExtractor graphics) {
		if (this.message != CommonComponents.EMPTY) {
			Minecraft minecraft = Minecraft.getInstance();
			int y = this.getY() + this.getHeight() / 2 - 9;
			for (var line : minecraft.font.split(this.message, this.getWidth() - 16)) {
				graphics.centeredText(minecraft.font, line, this.getX() + this.getWidth() / 2, y, CommonColors.LIGHT_GRAY);
				y += 9;
			}
			return;
		}
		extract(graphics, this.character, this.turn, this.tilt, this.getX(), this.getY(), this.getRight(), this.getBottom());
	}

	/** Shows `character` standing idle, or the player's own skin for null. The angles are in degrees. */
	static void extract(GuiGraphicsExtractor graphics, @Nullable Character character, float turn, float tilt, int x0, int y0, int x1, int y1) {
		Minecraft minecraft = Minecraft.getInstance();
		AvatarRenderState state = new AvatarRenderState();
		state.entityType = EntityTypes.PLAYER;
		state.skin = minecraft.player == null ? DefaultPlayerSkin.get(minecraft.getUser().getProfileId()) : minecraft.player.getSkin();
		state.bodyRot = 180 - turn;
		if (character != null) {
			Avatars.dressPreview(state, character);
		}
		Quaternionf rotation = new Quaternionf().rotateZ((float) Math.PI).rotateX((float) Math.toRadians(-tilt));
		show(graphics, state, rotation, x0, y0, x1, y1);
	}

	/** Shows somebody as large as the space allows, whatever their height. */
	static void show(GuiGraphicsExtractor graphics, AvatarRenderState state, Quaternionf rotation, int x0, int y0, int x1, int y1) {
		float height = Avatars.height(state);
		graphics.entity(state, (y1 - y0) / height * (1 - 2 * MARGIN), new Vector3f(0, height / 2, 0), rotation, null, x0, y0, x1, y1);
	}

	@Override
	protected void onDrag(MouseButtonEvent event, double dx, double dy) {
		this.turn += (float) dx * SENSITIVITY;
		this.tilt = Math.clamp(this.tilt - (float) dy * SENSITIVITY, -MOST_TILT, MOST_TILT);
	}

	@Override
	public void playDownSound(SoundManager soundManager) {
	}

	@Override
	protected void updateWidgetNarration(NarrationElementOutput output) {
	}

	@Override
	public @Nullable ComponentPath nextFocusPath(FocusNavigationEvent event) {
		return null;
	}
}
