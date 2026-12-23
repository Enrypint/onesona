package dev.sona.minecraft.gui;

import com.terraformersmc.modmenu.api.ConfigScreenFactory;
import com.terraformersmc.modmenu.api.ModMenuApi;
import dev.sona.minecraft.Sona;

/** Opens the settings from the list of mods, if Mod Menu is installed. */
public final class ModMenu implements ModMenuApi {
	@Override
	public ConfigScreenFactory<?> getModConfigScreenFactory() {
		return parent -> Sona.running() ? new SonaScreen(parent) : null;
	}
}
