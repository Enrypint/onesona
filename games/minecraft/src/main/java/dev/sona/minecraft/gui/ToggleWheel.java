package dev.sona.minecraft.gui;

import com.mojang.blaze3d.platform.Window;
import dev.sona.minecraft.Character;
import dev.sona.minecraft.Painter;
import dev.sona.minecraft.Sona;
import dev.sona.minecraft.State;
import java.util.List;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.GuiPipeline;
import net.minecraft.client.gui.narration.NarratedElementType;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import net.minecraft.util.CommonColors;

/** The toggles of the worn avatar in a ring, open for as long as its key is held. Letting go switches the chosen one. */
public final class ToggleWheel extends Screen {
	private static final int SLOTS = 10;
	/** 45 percent black. */
	private static final int DIM = 0x73000000;
	/** Where names stand, in halves of the ring's picture. */
	private static final float NAMES = 0.8F;
	private static final float CHOSEN_SCALE = 1.25F;

	/** What the ring looks like. Drawing it again is only worth it when this changes. */
	private record Ring(int size, int count, int chosen, long on) {
	}

	private final KeyMapping key;
	private final Painter.Picture picture = new Painter.Picture("wheel");
	private final Character mirror = Character.wearing(Sona.state().settings().avatar());
	private Ring drawn = new Ring(0, 0, -1, 0);
	private int page;
	private int chosen = -1;

	public ToggleWheel(KeyMapping key) {
		super(Component.translatable("key.sona.wheel"));
		this.key = key;
	}

	private List<State.Toggle> slots() {
		return Sona.state().toggles().stream().skip((long) this.page * SLOTS).limit(SLOTS).toList();
	}

	private int pages() {
		return Math.max(1, Math.ceilDiv(Sona.state().toggles().size(), SLOTS));
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor graphics) {
		List<State.Toggle> slots = this.slots();
		Window window = this.minecraft.getWindow();
		int pixels = window.getHeight() * 2 / 3;
		float half = pixels / 2F / window.getGuiScale();
		int centerX = this.width / 2;
		int centerY = this.height / 2;
		this.choose(slots.isEmpty() ? -1
				: Sona.engine().wheelAt(slots.size(), (graphics.mouseX() - centerX) / half, (graphics.mouseY() - centerY) / half));

		Ring ring = new Ring(pixels, slots.size(), this.chosen, bits(slots));
		if (!ring.equals(this.drawn)) {
			this.drawn = ring;
			this.picture.show(Sona.engine().wheel(ring.size, ring.count, ring.chosen, ring.on));
		}
		graphics.pose().pushMatrix();
		graphics.pose().translate(centerX, centerY).scale(1F / window.getGuiScale());
		graphics.blit(GuiPipeline.TEXTURED, this.picture.id, -pixels / 2, -pixels / 2, 0, 0, pixels, pixels, pixels, pixels);
		graphics.pose().popMatrix();

		int room = Math.round(half);
		this.mirror.tryOn(bits(Sona.state().toggles()) ^ (this.chosen < 0 ? 0 : 1L << this.page * SLOTS + this.chosen));
		Preview.extract(graphics, this.mirror, 20, -5, centerX - room / 2, centerY - room / 2, centerX + room / 2, centerY + room / 2);

		for (int i = 0; i < slots.size(); i++) {
			this.extractName(graphics, slots.get(i), i == this.chosen, 2 * Math.PI * i / slots.size(), centerX, centerY, half * NAMES);
		}
		int line = centerY + Math.round(half * NAMES) + 12;
		if (this.chosen >= 0) {
			String hint = slots.get(this.chosen).on() ? "sona.wheel.turn_off" : "sona.wheel.turn_on";
			graphics.centeredText(this.font, Component.translatable(hint), centerX, line, CommonColors.LIGHT_GRAY);
		} else if (this.pages() > 1) {
			graphics.centeredText(this.font, Component.translatable("sona.wheel.page", this.page + 1, this.pages()), centerX, line, CommonColors.LIGHT_GRAY);
		}
	}

	/** Names grow away from the ring: to the right of it on the right, to the left on the left, centered above and below. */
	private void extractName(
			GuiGraphicsExtractor graphics, State.Toggle toggle, boolean chosen, double angle, int centerX, int centerY, float distance
	) {
		float side = (float) Math.sin(angle);
		float width = this.font.width(toggle.name());
		graphics.pose().pushMatrix();
		graphics.pose().translate(centerX + side * distance, centerY - (float) Math.cos(angle) * distance);
		if (chosen) {
			graphics.pose().scale(CHOSEN_SCALE);
		}
		graphics.pose().translate(Math.abs(side) < 0.1F ? -width / 2 : side > 0 ? 0 : -width, -this.font.lineHeight / 2F);
		graphics.text(this.font, toggle.name(), 0, 0, chosen || toggle.on() ? CommonColors.WHITE : CommonColors.LIGHT_GRAY);
		graphics.pose().popMatrix();
	}

	private static long bits(List<State.Toggle> toggles) {
		long bits = 0;
		for (int i = 0; i < toggles.size(); i++) {
			bits |= toggles.get(i).on() ? 1L << i : 0;
		}
		return bits;
	}

	private void choose(int slot) {
		if (this.chosen != slot) {
			this.chosen = slot;
			this.triggerImmediateNarration(true);
		}
	}

	@Override
	public boolean mouseScrolled(double x, double y, double scrollX, double scrollY) {
		this.page = Math.floorMod(this.page - (int) Math.signum(scrollY), this.pages());
		return true;
	}

	@Override
	public boolean keyReleased(KeyEvent event) {
		return this.key.matches(event) && this.finish();
	}

	@Override
	public boolean mouseReleased(MouseButtonEvent event) {
		return this.key.matchesMouse(event) && this.finish();
	}

	private boolean finish() {
		if (this.chosen >= 0) {
			Sona.toggle(this.slots().get(this.chosen));
		}
		this.onClose();
		return true;
	}

	@Override
	public void removed() {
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
		if (this.chosen >= 0) {
			State.Toggle toggle = this.slots().get(this.chosen);
			output.add(NarratedElementType.POSITION, CommonComponents.optionStatus(Component.literal(toggle.name()), toggle.on()));
		}
	}

	@Override
	public boolean isPauseScreen() {
		return false;
	}
}
