package dev.sona.minecraft.gui;

import java.util.function.IntConsumer;
import java.util.function.IntFunction;
import net.minecraft.client.gui.components.AbstractSliderButton;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;

/** Chooses a whole number and reports it only when it changes, since every change is saved to disk. */
final class StepSlider extends AbstractSliderButton {
	private final Component label;
	private final int least;
	private final int steps;
	private final int step;
	private final IntFunction<Component> format;
	private final IntConsumer onChange;
	private int number;

	StepSlider(int width, String label, int number, int least, int most, int step, IntFunction<Component> format, IntConsumer onChange) {
		super(0, 0, width, DEFAULT_HEIGHT, CommonComponents.EMPTY, (number - least) / (double) (most - least));
		this.label = Component.translatable(label);
		this.least = least;
		this.steps = (most - least) / step;
		this.step = step;
		this.format = format;
		this.onChange = onChange;
		this.number = number;
		this.updateMessage();
	}

	@Override
	protected void updateMessage() {
		this.setMessage(CommonComponents.optionNameValue(this.label, this.format.apply(this.number)));
	}

	@Override
	protected void applyValue() {
		int stop = (int) Math.round(this.value * this.steps);
		this.value = stop / (double) this.steps;
		int number = this.least + stop * this.step;
		if (number != this.number) {
			this.number = number;
			this.onChange.accept(number);
		}
	}
}
