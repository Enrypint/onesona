package dev.sona.minecraft.gui;

import dev.sona.minecraft.Sona;
import dev.sona.minecraft.State;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.components.CycleButton;
import net.minecraft.client.gui.components.StringWidget;
import net.minecraft.client.gui.components.Tooltip;
import net.minecraft.client.gui.components.tabs.GridLayoutTab;
import net.minecraft.client.gui.layouts.GridLayout;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;

/** The settings that all games share. */
final class SettingsTab extends GridLayoutTab {
	private static final int COLUMN = 150;
	private static final int BOTH = 308;

	private final StringWidget status;

	SettingsTab(Font font) {
		State.Settings settings = Sona.state().settings();
		GridLayout.RowHelper rows = this.layout.rowSpacing(8).columnSpacing(8).createRowHelper(2);
		rows.addChild(CycleButton.<String>builder(height -> Component.translatable("sona.height." + height), settings.height())
				.withValues("own", "game")
				.withTooltip(height -> Tooltip.create(Component.translatable("sona.height." + height + ".tooltip")))
				.create(0, 0, COLUMN, 20, Component.translatable("sona.height"), (button, height) -> Sona.set(height, "height")));
		State.Body body = Sona.state().body();
		rows.addChild(percent("size", body.size(), 50, 200, "body", "size"));
		rows.addChild(percent("head", body.head(), 50, 200, "body", "head"));
		rows.addChild(percent("swing", body.swing(), 0, 100, "body", "swing"));
		rows.addChild(percent("volume", settings.volume(), 0, 100, "volume"));
		rows.addChild(CycleButton.<Integer>builder(size -> Component.translatable("sona.pixels", size), settings.maxTexture())
				.withValues(512, 1024, 2048, 4096)
				.withTooltip(size -> Tooltip.create(Component.translatable("sona.textures.tooltip")))
				.create(0, 0, COLUMN, 20, Component.translatable("sona.textures"), (button, size) -> Sona.set(size, "maxTexture")));
		rows.addChild(CycleButton.onOffBuilder(settings.showOthers())
				.create(0, 0, BOTH, 20, Component.translatable("sona.others"), (button, on) -> Sona.set(on, "showOthers")), 2);
		rows.addChild(CycleButton.onOffBuilder(settings.microphone())
				.create(0, 0, BOTH, 20, Component.translatable("sona.microphone"), (button, on) -> Sona.set(on, "microphone")), 2);
		this.status = rows.addChild(new StringWidget(BOTH, 9, CommonComponents.EMPTY, font), 2);
		this.refresh(Sona.state());
	}

	/** A slider for a number that the engine counts from 0 to 1. */
	private static StepSlider percent(String label, float value, int least, int most, String... setting) {
		return new StepSlider(COLUMN, "sona." + label, Math.clamp(Math.round(value * 100), least, most), least, most, 5,
				number -> number == 0 ? CommonComponents.OPTION_OFF : Component.translatable("sona.percent", number),
				number -> Sona.set(number / 100F, setting));
	}

	void refresh(State state) {
		this.status.setMessage(state.deaf() ? Component.translatable("sona.deaf") : CommonComponents.EMPTY);
	}
}
