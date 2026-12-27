package dev.sona.minecraft.gui;

import dev.sona.minecraft.Avatars;
import dev.sona.minecraft.Character;
import dev.sona.minecraft.State;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.ComponentPath;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.gui.navigation.FocusNavigationEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.input.MouseButtonInfo;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.client.resources.DefaultPlayerSkin;
import net.minecraft.client.sounds.SoundManager;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import net.minecraft.util.CommonColors;
import net.minecraft.util.Util;
import net.minecraft.world.entity.EntityTypes;
import org.joml.Quaternionf;
import org.joml.Vector3f;
import org.jspecify.annotations.Nullable;

/**
 * The worn avatar standing idle. Dragging turns it, like the skins in Minecraft's own menus, or moves it with the right button.
 * The mouse wheel brings it closer, and a double click puts it back.
 */
final class Preview extends AbstractWidget {
	private static final Look START = new Look(30, -5);
	private static final float SENSITIVITY = 2.5F;
	private static final float MOST_TILT = 50;
	private static final float ZOOM_STEP = 1.2F;
	private static final float MOST_ZOOM = 8;
	/** Space above and below, as a share of the height. */
	private static final float MARGIN = 0.08F;
	/** Milliseconds. Whatever loads faster needs no text. */
	private static final long PATIENCE = 300;

	/** The angles are in degrees. `x` and `y` are the way from the middle, in heights of the avatar. */
	record Look(float turn, float tilt, float zoom, float x, float y) {
		Look(float turn, float tilt) {
			this(turn, tilt, 1, 0, 0);
		}
	}

	private String avatar = "";
	private @Nullable Character character;
	private @Nullable Component problem;
	private long since;
	private Look look = START;

	Preview() {
		super(0, 0, 0, 0, CommonComponents.EMPTY);
	}

	void show(State state) {
		if (!this.avatar.equals(state.settings().avatar())) {
			this.close();
			this.avatar = state.settings().avatar();
			this.character = this.avatar.isEmpty() ? null : Character.wearing(this.avatar);
			this.since = Util.getMillis();
		}
		State.Wearing wearing = state.wearing();
		this.problem = wearing == null || wearing.reason() == null ? null : Component.literal(wearing.reason());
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
		if (this.problem != null) {
			this.extractText(graphics, this.problem);
		} else if (!extract(graphics, this.character, this.look, this.getX(), this.getY(), this.getRight(), this.getBottom())
				&& Util.getMillis() - this.since > PATIENCE) {
			this.extractText(graphics, Component.translatable("sona.loading"));
		}
	}

	private void extractText(GuiGraphicsExtractor graphics, Component text) {
		Minecraft minecraft = Minecraft.getInstance();
		int y = this.getY() + this.getHeight() / 2 - 9;
		for (var line : minecraft.font.split(text, this.getWidth() - 16)) {
			graphics.centeredText(minecraft.font, line, this.getX() + this.getWidth() / 2, y, CommonColors.LIGHT_GRAY);
			y += 9;
		}
	}

	/** Shows `character` standing idle, or the player's own skin for null. Returns false while the avatar loads. */
	static boolean extract(GuiGraphicsExtractor graphics, @Nullable Character character, Look look, int x0, int y0, int x1, int y1) {
		if (character != null && !character.isReady()) {
			return false;
		}
		Minecraft minecraft = Minecraft.getInstance();
		AvatarRenderState state = new AvatarRenderState();
		state.entityType = EntityTypes.PLAYER;
		state.skin = minecraft.player == null ? DefaultPlayerSkin.get(minecraft.getUser().getProfileId()) : minecraft.player.getSkin();
		state.bodyRot = 180 - look.turn;
		if (character != null) {
			Avatars.dressPreview(state, character);
		}
		show(graphics, state, new Vector3f(0, Avatars.height(state) / 2, 0), look, x0, y0, x1, y1);
		return true;
	}

	/** Shows somebody as large as the space allows, whatever their height. `center` is the middle of the body, seen from the feet. */
	static void show(
			GuiGraphicsExtractor graphics, AvatarRenderState state, Vector3f center, Look look, int x0, int y0, int x1, int y1
	) {
		float height = Avatars.height(state);
		Quaternionf rotation = new Quaternionf().rotateZ((float) Math.PI).rotateX((float) Math.toRadians(-look.tilt));
		// Turns about the middle of the avatar, wherever that was moved to.
		Vector3f middle = rotation.transform(center.negate()).add(look.x * height, look.y * height, 0);
		graphics.entity(state, (y1 - y0) / height * (1 - 2 * MARGIN) * look.zoom, middle, rotation, null, x0, y0, x1, y1);
	}

	@Override
	protected boolean isValidClickButton(MouseButtonInfo button) {
		return button.isLeftMouse() || button.isRightMouse();
	}

	@Override
	public void onClick(MouseButtonEvent event, boolean doubleClick) {
		if (doubleClick) {
			this.look = START;
		}
	}

	@Override
	protected void onDrag(MouseButtonEvent event, double dx, double dy) {
		Look now = this.look;
		if (event.isRightMouse()) {
			float scale = this.getHeight() * (1 - 2 * MARGIN) * now.zoom;
			this.look = new Look(now.turn, now.tilt, now.zoom, now.x + (float) dx / scale, now.y + (float) dy / scale);
		} else {
			float tilt = Math.clamp(now.tilt - (float) dy * SENSITIVITY, -MOST_TILT, MOST_TILT);
			this.look = new Look(now.turn + (float) dx * SENSITIVITY, tilt, now.zoom, now.x, now.y);
		}
	}

	@Override
	public boolean mouseScrolled(double x, double y, double scrollX, double scrollY) {
		Look now = this.look;
		float zoom = Math.clamp(now.zoom * (float) Math.pow(ZOOM_STEP, scrollY), 1, MOST_ZOOM);
		this.look = new Look(now.turn, now.tilt, zoom, now.x, now.y);
		return true;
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
