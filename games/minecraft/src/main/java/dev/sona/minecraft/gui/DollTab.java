package dev.sona.minecraft.gui;

import dev.sona.minecraft.Sona;
import dev.sona.minecraft.State.Corner;
import dev.sona.minecraft.State.Options;
import net.minecraft.client.gui.components.CycleButton;
import net.minecraft.client.gui.components.tabs.GridLayoutTab;
import net.minecraft.client.gui.layouts.GridLayout;
import net.minecraft.network.chat.Component;

/** The paper doll on the HUD. */
final class DollTab extends GridLayoutTab {
	DollTab() {
		Options options = Sona.state().options();
		GridLayout.RowHelper rows = this.layout.rowSpacing(8).createRowHelper(1);
		rows.addChild(CycleButton.onOffBuilder(options.doll())
				.create(0, 0, 210, 20, Component.translatable("sona.doll"), (button, on) -> set(on, "doll")));
		rows.addChild(CycleButton.<Corner>builder(corner -> Component.translatable("sona.doll.corner." + corner.key), options.dollCorner())
				.withValues(Corner.values())
				.create(0, 0, 210, 20, Component.translatable("sona.doll.corner"), (button, corner) -> set(corner.key, "dollCorner")));
		rows.addChild(new StepSlider(210, "sona.doll.size", options.dollSize(), Options.SMALLEST, Options.LARGEST, 8,
				size -> Component.translatable("sona.pixels", size), size -> set(size, "dollSize")));
	}

	private static void set(Object value, String option) {
		Sona.set(value, "games", "minecraft", option);
	}
}
