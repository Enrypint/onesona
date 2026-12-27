package dev.sona.minecraft.gui;

import com.google.gson.Gson;
import com.mojang.blaze3d.platform.Window;
import dev.sona.minecraft.Character;
import dev.sona.minecraft.Painter;
import dev.sona.minecraft.Sona;
import dev.sona.minecraft.State;
import java.util.List;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.GuiPipeline;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.narration.NarratedElementType;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import net.minecraft.util.CommonColors;
import org.jspecify.annotations.Nullable;

/** Everything that the worn avatar can switch and play, in a ring. The engine knows what is where and what a click does. */
public final class ToggleWheel extends Screen {
	/** 45 percent black. */
	private static final int DIM = 0x73000000;
	/** Where names stand, in halves of the ring's picture. */
	private static final float NAMES = 0.8F;
	private static final float CHOSEN_SCALE = 1.25F;

	/** `chosen` is a position in `places`, or -1. While `held` and not `acted`, letting go does the same as a click. */
	private record View(
		State.@Nullable Entry title, int page, int pages, List<State.Entry> places, int chosen, String effect, boolean held, boolean acted
	) {
	}

	private final KeyMapping key;
	private final Painter.Picture picture = new Painter.Picture("wheel");
	private final Character mirror = Character.wearing(Sona.state().settings().avatar());
	/** Null once the avatar is gone. */
	private @Nullable View view;
	private int revision = -1;
	private int drawnSize;
	/** The key is down again, and the wheel closes with it. */
	private boolean leaving;

	/** The engine's wheel has to be open. */
	public ToggleWheel(KeyMapping key) {
		super(Component.translatable("key.sona.wheel"));
		this.key = key;
	}

	private float half() {
		return this.minecraft.getWindow().getHeight() / 3F / this.minecraft.getWindow().getGuiScale();
	}

	private void point(double x, double y) {
		int revision = Sona.engine().pointAtWheel((float) (x - this.width / 2) / this.half(), (float) (y - this.height / 2) / this.half());
		if (this.revision != revision) {
			this.revision = revision;
			this.drawnSize = 0;
			this.view = new Gson().fromJson(Sona.engine().wheelView(), View.class);
			this.triggerImmediateNarration(true);
		}
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor graphics) {
		this.point(graphics.mouseX(), graphics.mouseY());
		if (this.view == null) {
			return;
		}
		Window window = this.minecraft.getWindow();
		int pixels = window.getHeight() * 2 / 3;
		if (this.drawnSize != pixels) {
			this.drawnSize = pixels;
			this.picture.show(Sona.engine().wheelPicture(pixels));
		}
		int centerX = this.width / 2;
		int centerY = this.height / 2;
		graphics.pose().pushMatrix();
		graphics.pose().translate(centerX, centerY).scale(1F / window.getGuiScale());
		graphics.blit(GuiPipeline.TEXTURED, this.picture.id, -pixels / 2, -pixels / 2, 0, 0, pixels, pixels, pixels, pixels);
		graphics.pose().popMatrix();

		int room = Math.round(this.half() / 2);
		this.mirror.tryOnFromWheel();
		Preview.extract(graphics, this.mirror, new Preview.Look(20, -5), centerX - room, centerY - room, centerX + room, centerY + room);

		List<State.Entry> places = this.view.places;
		for (int i = 0; i < places.size(); i++) {
			this.extractName(graphics, places.get(i), i == this.view.chosen, 2 * Math.PI * i / places.size(), centerX, centerY, this.half() * NAMES);
		}
		int edge = Math.round(this.half() * NAMES) + 12;
		int line = this.font.lineHeight + 3;
		if (this.view.title != null) {
			graphics.centeredText(this.font, name(this.view.title), centerX, centerY - edge - 2 * line, CommonColors.WHITE);
		}
		graphics.centeredText(this.font, this.hint(), centerX, centerY - edge - line, CommonColors.LIGHT_GRAY);
		graphics.centeredText(this.font, this.effect(), centerX, centerY + edge, CommonColors.WHITE);
	}

	/** What a click does now, or which page this is. */
	private Component effect() {
		if (!this.view.effect.equals("none")) {
			return Component.translatable("sona.wheel.effect." + this.view.effect);
		}
		return this.view.pages > 1 ? Component.translatable("sona.wheel.page", this.view.page, this.view.pages) : CommonComponents.EMPTY;
	}

	private Component hint() {
		return this.view.title != null ? Component.translatable("sona.wheel.hint.back")
				: this.view.held && !this.view.acted ? Component.translatable("sona.wheel.hint.stay") : CommonComponents.EMPTY;
	}

	private static Component name(State.Entry entry) {
		return switch (entry.kind()) {
			case "back", "more", "reactions" -> Component.translatable("sona.wheel." + entry.kind());
			default -> Component.literal(entry.name());
		};
	}

	/** Names grow away from the ring: to the right of it on the right, to the left on the left, centered above and below. */
	private void extractName(
			GuiGraphicsExtractor graphics, State.Entry place, boolean chosen, double angle, int centerX, int centerY, float distance
	) {
		boolean leadsOn = place.kind().equals("group") || place.kind().equals("reactions");
		Component name = leadsOn ? name(place).copy().append(" >") : name(place);
		float side = (float) Math.sin(angle);
		float width = this.font.width(name);
		graphics.pose().pushMatrix();
		graphics.pose().translate(centerX + side * distance, centerY - (float) Math.cos(angle) * distance);
		if (chosen) {
			graphics.pose().scale(CHOSEN_SCALE);
		}
		graphics.pose().translate(Math.abs(side) < 0.1F ? -width / 2 : side > 0 ? 0 : -width, -this.font.lineHeight / 2F);
		graphics.text(this.font, name, 0, 0, chosen || place.on() ? CommonColors.WHITE : CommonColors.LIGHT_GRAY);
		graphics.pose().popMatrix();
	}

	@Override
	public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
		if (this.key.matchesMouse(event)) {
			this.leaving = true;
		} else if (event.isRightMouse()) {
			if (!Sona.engine().backOnWheel()) {
				this.onClose();
			}
		} else if (event.isLeftMouse()) {
			this.point(event.x(), event.y());
			if (this.view != null && this.view.chosen >= 0) {
				AbstractWidget.playButtonClickSound(this.minecraft.getSoundManager());
			}
			Sona.engine().pressWheel();
		}
		return true;
	}

	@Override
	public boolean mouseScrolled(double x, double y, double scrollX, double scrollY) {
		Sona.engine().turnWheel(-(int) Math.signum(scrollY));
		return true;
	}

	@Override
	public boolean keyPressed(KeyEvent event) {
		if (this.key.matches(event)) {
			this.leaving |= !event.repeat();
			return true;
		}
		return super.keyPressed(event);
	}

	@Override
	public boolean keyReleased(KeyEvent event) {
		return this.key.matches(event) && this.release();
	}

	@Override
	public boolean mouseReleased(MouseButtonEvent event) {
		return this.key.matchesMouse(event) && this.release();
	}

	private boolean release() {
		if (!Sona.engine().releaseWheel() || this.leaving) {
			this.onClose();
		}
		return true;
	}

	@Override
	public void tick() {
		if (this.revision >= 0 && this.view == null) {
			this.onClose();
		}
	}

	@Override
	public void removed() {
		Sona.engine().closeWheel();
		this.picture.close();
		this.mirror.close();
	}

	/** The game stays sharp behind the ring, only darker. */
	@Override
	public void extractBackground(GuiGraphicsExtractor graphics) {
		graphics.fill(0, 0, this.width, this.height, DIM);
	}

	@Override
	protected void updateNarrationState(NarrationElementOutput output) {
		output.add(NarratedElementType.TITLE, this.title);
		if (this.view != null && this.view.chosen >= 0) {
			output.add(NarratedElementType.POSITION, name(this.view.places.get(this.view.chosen)));
			output.add(NarratedElementType.USAGE, this.effect());
		}
	}

	@Override
	public boolean isPauseScreen() {
		return false;
	}
}
