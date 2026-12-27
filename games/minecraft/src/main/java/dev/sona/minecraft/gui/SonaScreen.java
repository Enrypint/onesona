package dev.sona.minecraft.gui;

import com.mojang.blaze3d.Blaze3D;
import dev.sona.minecraft.Sona;
import dev.sona.minecraft.State;
import java.nio.file.Path;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.components.tabs.MenuTabBar;
import net.minecraft.client.gui.components.tabs.TabManager;
import net.minecraft.client.gui.layouts.HeaderAndFooterLayout;
import net.minecraft.client.gui.layouts.LinearLayout;
import net.minecraft.client.gui.navigation.ScreenRectangle;
import net.minecraft.client.gui.GuiPipeline;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.worldselection.CreateWorldScreen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import org.jspecify.annotations.Nullable;

/** Choosing an avatar and everything there is to set, in tabs like those for a new world. */
public final class SonaScreen extends Screen {
	private final @Nullable Screen parent;
	private final HeaderAndFooterLayout layout = new HeaderAndFooterLayout(this);
	private final TabManager tabs = new TabManager(this::addRenderableWidget, this::removeWidget);
	private @Nullable MenuTabBar bar;
	private @Nullable AvatarTab avatars;
	private @Nullable SettingsTab settings;
	private @Nullable State shown;

	public SonaScreen(@Nullable Screen parent) {
		super(Component.translatable("sona.title"));
		this.parent = parent;
	}

	@Override
	protected void init() {
		this.avatars = new AvatarTab(this.minecraft);
		this.settings = new SettingsTab(this.font);
		this.bar = this.addRenderableWidget(MenuTabBar.builder(this.tabs, this.width)
				.addTab(Component.translatable("sona.tab.avatar"), this.avatars)
				.addTab(Component.translatable("sona.tab.view"), new ViewTab())
				.addTab(Component.translatable("sona.tab.settings"), this.settings)
				.build());
		LinearLayout footer = this.layout.addToFooter(LinearLayout.horizontal().spacing(8));
		footer.addChild(Button.builder(Component.translatable("sona.open_folder"), button -> Blaze3D.openPath(Path.of(Sona.state().folder()))).build());
		footer.addChild(Button.builder(CommonComponents.GUI_DONE, button -> this.onClose()).build());
		this.layout.visitWidgets(button -> {
			button.setTabOrderGroup(1);
			this.addRenderableWidget(button);
		});
		this.bar.selectTab(0, false);
		this.repositionElements();
	}

	@Override
	public void repositionElements() {
		this.bar.arrangeElements(this.width);
		int top = this.bar.getRectangle().bottom();
		this.tabs.setTabArea(new ScreenRectangle(0, top, this.width, this.height - this.layout.getFooterHeight() - top));
		this.layout.setHeaderHeight(top);
		this.layout.arrangeElements();
	}

	@Override
	public void tick() {
		if (this.shown != Sona.state()) {
			this.shown = Sona.state();
			this.avatars.refresh(this.shown);
			this.settings.refresh(this.shown);
		}
	}

	/** Minecraft only tells widgets about dragging with the left button. */
	@Override
	public boolean mouseDragged(MouseButtonEvent event, double dx, double dy) {
		return event.isRightMouse() && this.getFocused() instanceof Preview preview ? preview.mouseDragged(event, dx, dy)
				: super.mouseDragged(event, dx, dy);
	}

	@Override
	public boolean keyPressed(KeyEvent event) {
		return this.bar.keyPressed(event) || super.keyPressed(event);
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor graphics) {
		super.extractRenderState(graphics);
		int line = this.height - this.layout.getFooterHeight() - 2;
		graphics.blit(GuiPipeline.TEXTURED, Screen.FOOTER_SEPARATOR, 0, line, 0, 0, this.width, 2, 32, 2);
	}

	@Override
	protected void extractMenuBackground(GuiGraphicsExtractor graphics) {
		int header = this.layout.getHeaderHeight();
		graphics.blit(GuiPipeline.TEXTURED, CreateWorldScreen.TAB_HEADER_BACKGROUND, 0, 0, 0, 0, this.width, header, 16, 16);
		this.extractMenuBackground(graphics, 0, header, this.width, this.height);
	}

	@Override
	public void removed() {
		this.avatars.close();
	}

	@Override
	public void onClose() {
		this.minecraft.gui.setScreen(this.parent);
	}
}
