package dev.sona.minecraft.gui;

import dev.sona.minecraft.Sona;
import dev.sona.minecraft.State;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.components.CycleButton;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.components.StringWidget;
import net.minecraft.client.gui.components.Tooltip;
import net.minecraft.client.gui.components.tabs.GridLayoutTab;
import net.minecraft.client.gui.layouts.CommonLayouts;
import net.minecraft.client.gui.layouts.GridLayout;
import net.minecraft.client.gui.layouts.LinearLayout;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;

/** The settings that all games share. */
final class SettingsTab extends GridLayoutTab {
	private static final int COLUMN = 150;
	private static final int BOTH = 308;

	private final EditBox relay;
	private final StringWidget status;

	SettingsTab(Font font) {
		State.Settings settings = Sona.state().settings();
		GridLayout.RowHelper rows = this.layout.rowSpacing(8).columnSpacing(8).createRowHelper(2);
		rows.addChild(CycleButton.<String>builder(height -> Component.translatable("sona.height." + height), settings.height())
				.withValues("own", "game")
				.withTooltip(height -> Tooltip.create(Component.translatable("sona.height." + height + ".tooltip")))
				.create(0, 0, COLUMN, 20, Component.translatable("sona.height"), (button, height) -> Sona.set(height, "height")));
		rows.addChild(new StepSlider(COLUMN, "sona.volume", Math.round(settings.volume() * 100), 0, 100, 5,
				volume -> volume == 0 ? CommonComponents.OPTION_OFF : Component.translatable("sona.percent", volume),
				volume -> Sona.set(volume / 100F, "volume")));
		rows.addChild(CycleButton.<Integer>builder(size -> Component.translatable("sona.pixels", size), settings.maxTexture())
				.withValues(512, 1024, 2048, 4096)
				.withTooltip(size -> Tooltip.create(Component.translatable("sona.textures.tooltip")))
				.create(0, 0, COLUMN, 20, Component.translatable("sona.textures"), (button, size) -> Sona.set(size, "maxTexture")));
		rows.addChild(CycleButton.onOffBuilder(settings.showOthers())
				.create(0, 0, COLUMN, 20, Component.translatable("sona.others"), (button, on) -> Sona.set(on, "showOthers")));

		Component label = Component.translatable("sona.relay");
		this.relay = new EditBox(font, BOTH - 88, 20, label);
		this.relay.setMaxLength(256);
		this.relay.setValue(settings.relay());
		this.relay.setHint(Component.literal("https://").setStyle(EditBox.DEFAULT_HINT_STYLE));
		LinearLayout address = LinearLayout.horizontal().spacing(8);
		address.addChild(this.relay);
		address.addChild(Button.builder(Component.translatable("sona.relay.connect"), button -> this.saveRelay()).width(80).build());
		rows.addChild(CommonLayouts.labeledElement(font, address, label), 2);
		this.status = rows.addChild(new StringWidget(BOTH, 9, CommonComponents.EMPTY, font), 2);
		this.refresh(Sona.state());
	}

	void refresh(State state) {
		String status = state.settings().relay().isEmpty() ? "unset" : state.network();
		this.status.setMessage(Component.translatable("sona.relay." + status));
	}

	void saveRelay() {
		String address = this.relay.getValue().strip();
		if (!address.equals(Sona.state().settings().relay())) {
			Sona.set(address, "relay");
		}
	}
}
