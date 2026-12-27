package dev.sona.minecraft.gui;

import dev.sona.minecraft.Sona;
import dev.sona.minecraft.State.Animations;
import dev.sona.minecraft.State.Corner;
import dev.sona.minecraft.State.FirstPerson;
import dev.sona.minecraft.State.Options;
import net.minecraft.client.gui.components.CycleButton;
import net.minecraft.client.gui.components.Tooltip;
import net.minecraft.client.gui.components.tabs.GridLayoutTab;
import net.minecraft.client.gui.layouts.GridLayout;
import net.minecraft.network.chat.Component;

/** What the avatar looks like in the game: in first person, with what Minecraft puts on it, and as the paper doll on the HUD. */
final class ViewTab extends GridLayoutTab {
	private static final int COLUMN = 150;
	private static final int BOTH = 308;

	ViewTab() {
		Options options = Sona.state().options();
		GridLayout.RowHelper rows = this.layout.rowSpacing(8).columnSpacing(8).createRowHelper(2);
		rows.addChild(CycleButton.<FirstPerson>builder(view -> Component.translatable("sona.first_person." + view.key), options.firstPerson())
				.withValues(FirstPerson.values())
				.withTooltip(view -> Tooltip.create(Component.translatable("sona.first_person." + view.key + ".tooltip")))
				.create(0, 0, COLUMN, 20, Component.translatable("sona.first_person"), (button, view) -> set(view.key, "firstPerson")));
		rows.addChild(CycleButton.<Animations>builder(source -> Component.translatable("sona.animations." + source.key), options.animations())
				.withValues(Animations.values())
				.withTooltip(source -> Tooltip.create(Component.translatable("sona.animations." + source.key + ".tooltip")))
				.create(0, 0, COLUMN, 20, Component.translatable("sona.animations"), (button, source) -> set(source.key, "animations")));
		rows.addChild(CycleButton.onOffBuilder(options.armour())
				.create(0, 0, BOTH, 20, Component.translatable("sona.armour"), (button, on) -> set(on, "armour")), 2);
		rows.addChild(CycleButton.onOffBuilder(options.headItems())
				.withTooltip(on -> Tooltip.create(Component.translatable("sona.head_items.tooltip")))
				.create(0, 0, BOTH, 20, Component.translatable("sona.head_items"), (button, on) -> set(on, "headItems")), 2);
		rows.addChild(CycleButton.onOffBuilder(options.doll())
				.create(0, 0, BOTH, 20, Component.translatable("sona.doll"), (button, on) -> set(on, "doll")), 2);
		rows.addChild(CycleButton.<Corner>builder(corner -> Component.translatable("sona.doll.corner." + corner.key), options.dollCorner())
				.withValues(Corner.values())
				.create(0, 0, COLUMN, 20, Component.translatable("sona.doll.corner"), (button, corner) -> set(corner.key, "dollCorner")));
		rows.addChild(new StepSlider(COLUMN, "sona.doll.size", options.dollSize(), Options.SMALLEST, Options.LARGEST, 5,
				size -> Component.translatable("sona.percent", size), size -> set(size, "dollSize")));
	}

	private static void set(Object value, String option) {
		Sona.set(value, "games", "minecraft", option);
	}
}
