package dev.sona.minecraft.mixin;

import com.llamalad7.mixinextras.sugar.Local;
import dev.sona.minecraft.Sona;
import dev.sona.minecraft.gui.SonaScreen;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.SpriteIconButton;
import net.minecraft.client.gui.layouts.LinearLayout;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Adds a button to the row of icons, which makes room for it as for those of other mods. */
@Mixin(PauseScreen.class)
abstract class PauseScreenMixin {
	@Inject(method = "createPauseMenu", at = @At(value = "INVOKE", ordinal = 1, target = "Lnet/minecraft/client/gui/layouts/GridLayout$RowHelper;"
			+ "addChild(Lnet/minecraft/client/gui/layouts/LayoutElement;ILnet/minecraft/client/gui/layouts/LayoutSettings;)"
			+ "Lnet/minecraft/client/gui/layouts/LayoutElement;"))
	private void sona$addButton(CallbackInfo ci, @Local(name = "iconButtonRow") LinearLayout row) {
		if (Sona.running()) {
			row.addChild(SpriteIconButton.builder(Component.translatable("sona.title"),
					button -> Minecraft.getInstance().gui.setScreen(new SonaScreen((Screen) (Object) this)), true)
					.width(20).sprite(Sona.id("pause_menu/avatars"), 16, 16).withTootip().build());
		}
	}
}
