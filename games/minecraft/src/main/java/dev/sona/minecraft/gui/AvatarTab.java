package dev.sona.minecraft.gui;

import dev.sona.minecraft.Sona;
import dev.sona.minecraft.State;
import java.util.List;
import java.util.Locale;
import java.util.function.Consumer;
import java.util.stream.Collectors;
import net.minecraft.ChatFormatting;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Checkbox;
import net.minecraft.client.gui.components.ComponentRenderUtils;
import net.minecraft.client.gui.components.ContainerObjectSelectionList;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.components.MultiLineTextWidget;
import net.minecraft.client.gui.components.ObjectSelectionList;
import net.minecraft.client.gui.components.events.GuiEventListener;
import net.minecraft.client.gui.components.tabs.Tab;
import net.minecraft.client.gui.layouts.GridLayout;
import net.minecraft.client.gui.layouts.Layout;
import net.minecraft.client.gui.narration.NarratableEntry;
import net.minecraft.client.gui.navigation.ScreenRectangle;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import net.minecraft.util.CommonColors;
import net.minecraft.util.FormattedCharSequence;
import org.jspecify.annotations.Nullable;

/** The avatars on the left, the worn one in the middle, who sees it below, and its toggles on the right. */
final class AvatarTab implements Tab {
	private static final int GAP = 8;

	private final Minecraft minecraft;
	private final EditBox search;
	private final AvatarList list;
	private final ToggleList toggles;
	private final Preview preview = new Preview();
	private final Checkbox shared;
	private final MultiLineTextWidget audience;
	private State state = Sona.state();

	AvatarTab(Minecraft minecraft) {
		this.minecraft = minecraft;
		Component hint = Component.translatable("sona.search");
		this.search = new EditBox(minecraft.font, 100, 20, hint);
		this.search.setHint(hint.copy().setStyle(EditBox.SEARCH_HINT_STYLE));
		this.search.setResponder(text -> this.list().show(this.state));
		this.list = new AvatarList();
		this.toggles = new ToggleList();
		this.shared = Checkbox.builder(Component.translatable("sona.online"), minecraft.font).selected(this.state.settings().online())
				.onValueChange((checkbox, on) -> Sona.set(on, "online")).build();
		this.audience = new MultiLineTextWidget(CommonComponents.EMPTY, minecraft.font).setCentered(true).setMaxRows(2);
		this.refresh(this.state);
	}

	private AvatarList list() {
		return this.list;
	}

	void refresh(State state) {
		this.state = state;
		this.list.show(state);
		this.toggles.show(state);
		this.preview.show(state);
		if (this.shared.selected() != state.settings().online()) {
			// Another program changed the setting.
			this.shared.onPress(null);
		}
		this.audience.setMessage(this.audience(state));
		this.placeAudience();
	}

	/** Who sees the avatar, or nothing where nobody else is. */
	private Component audience(State state) {
		boolean needsServer = state.audience() == State.Audience.EVERYBODY || state.audience() == State.Audience.FRIENDS;
		String key = needsServer && !state.network().equals("online") ? state.network() : state.audience().name().toLowerCase(Locale.ROOT);
		return needsServer && this.minecraft.level == null ? CommonComponents.EMPTY
				: Component.translatable("sona.audience." + key).withStyle(ChatFormatting.GRAY);
	}

	void close() {
		this.preview.close();
	}

	@Override
	public void visitChildren(Consumer<AbstractWidget> action) {
		List.of(this.search, this.list, this.preview, this.shared, this.audience, this.toggles).forEach(action);
	}

	@Override
	public void doLayout(ScreenRectangle area) {
		int listWidth = Math.clamp(area.width() / 3, 120, 220);
		int toggleWidth = Math.clamp(area.width() / 4, 80, 150);
		int top = area.top() + GAP;
		int bottom = area.bottom() - 2;
		this.search.setRectangle(listWidth - GAP, 20, area.left() + GAP, top);
		this.list.updateSizeAndPosition(listWidth, bottom - top - 20 - GAP, area.left(), top + 20 + GAP);
		this.toggles.updateSizeAndPosition(toggleWidth, bottom - top, area.right() - toggleWidth, top);
		int width = area.width() - listWidth - toggleWidth;
		if (this.shared.adjustWidth(width - 2 * GAP, this.minecraft.font) == width - 2 * GAP) {
			// Breaks the line. The width of a checkbox does not count its box then.
			this.shared.adjustWidth(width - 2 * GAP - Checkbox.getBoxSize(this.minecraft.font), this.minecraft.font);
		}
		this.audience.setMaxWidth(width - 2 * GAP);
		int text = bottom - 2 * this.minecraft.font.lineHeight;
		int middle = area.left() + listWidth + width / 2;
		this.shared.setPosition(middle - this.shared.getWidth() / 2, text - this.shared.getHeight() - GAP / 2);
		this.preview.setRectangle(width, this.shared.getY() - GAP / 2 - top, area.left() + listWidth, top);
		this.audience.setY(text);
		this.placeAudience();
	}

	/** The text is as wide as its words, and stays in the middle. */
	private void placeAudience() {
		this.audience.setX(this.preview.getX() + (this.preview.getWidth() - this.audience.getWidth()) / 2);
	}

	@Override
	public Layout getLayout() {
		return new GridLayout();
	}

	private final class AvatarList extends ObjectSelectionList<AvatarList.Entry> {
		private AvatarList() {
			super(AvatarTab.this.minecraft, 0, 0, 0, 26);
		}

		private void show(State state) {
			String wanted = AvatarTab.this.search.getValue().toLowerCase();
			List<Entry> entries = state.avatars().stream()
					.filter(avatar -> (avatar.name() + " " + String.join(" ", avatar.authors())).toLowerCase().contains(wanted))
					.map(Entry::new).collect(Collectors.toList());
			if (wanted.isEmpty()) {
				entries.addFirst(new Entry(null));
			}
			double scroll = this.scrollAmount();
			boolean focused = this.getFocused() != null;
			this.replaceEntries(entries);
			this.setScrollAmount(scroll);
			entries.stream().filter(entry -> entry.id().equals(state.settings().avatar())).findFirst().ifPresent(entry -> {
				super.setSelected(entry);
				if (focused) {
					this.setFocused(entry);
				}
			});
		}

		@Override
		public void setSelected(@Nullable Entry entry) {
			super.setSelected(entry);
			if (entry != null && (entry.avatar == null || entry.avatar.error() == null)
					&& !entry.id().equals(AvatarTab.this.state.settings().avatar())) {
				Sona.set(entry.id(), "avatar");
			}
		}

		@Override
		public int getRowWidth() {
			return this.width - 2 * GAP;
		}

		@Override
		protected int scrollBarX() {
			return this.getRight() - 6;
		}

		private final class Entry extends ObjectSelectionList.Entry<Entry> {
			/** Null stands for the player's own Minecraft skin. */
			private final State.@Nullable Avatar avatar;
			private final Component name;
			private final Component detail;

			private Entry(State.@Nullable Avatar avatar) {
				this.avatar = avatar;
				if (avatar == null) {
					this.name = Component.translatable("sona.no_avatar");
					this.detail = Component.translatable("sona.no_avatar.detail");
				} else {
					this.name = Component.literal(avatar.name());
					this.detail = Component.literal(avatar.error() == null ? String.join(", ", avatar.authors()) : avatar.error());
				}
			}

			private String id() {
				return this.avatar == null ? "" : this.avatar.id();
			}

			@Override
			public void extractContent(GuiGraphicsExtractor graphics, boolean hovered) {
				boolean broken = this.avatar != null && this.avatar.error() != null;
				var font = AvatarList.this.minecraft.font;
				int width = this.getContentWidth() - 4;
				int x = this.getContentX() + 2;
				graphics.text(font, clip(this.name, width),
						x, this.getContentY() + 2, broken ? CommonColors.GRAY : CommonColors.WHITE);
				graphics.text(font, clip(this.detail, width),
						x, this.getContentY() + 12, broken ? CommonColors.SOFT_RED : CommonColors.LIGHT_GRAY);
				if (hovered && broken) {
					graphics.setTooltipForNextFrame(font.split(this.detail, 200), graphics.mouseX(), graphics.mouseY());
				}
			}

			private FormattedCharSequence clip(Component text, int width) {
				var font = AvatarList.this.minecraft.font;
				return font.width(text) <= width ? text.getVisualOrderText() : ComponentRenderUtils.clipText(text, font, width);
			}

			@Override
			public Component getNarration() {
				return Component.translatable("narrator.select", CommonComponents.joinForNarration(this.name, this.detail));
			}
		}
	}

	private final class ToggleList extends ContainerObjectSelectionList<ToggleList.Entry> {
		private List<State.Toggle> shown = List.of();

		private ToggleList() {
			super(AvatarTab.this.minecraft, 0, 0, 0, 22);
		}

		private void show(State state) {
			if (!this.shown.equals(state.toggles())) {
				this.shown = state.toggles();
				// A click changes the state too. Replacing the entries then would take the focus from the checkbox.
				if (!this.shown.equals(this.children().stream().map(Entry::toggle).toList())) {
					this.replaceEntries(this.shown.stream().map(Entry::new).toList());
				}
			}
		}

		@Override
		public int getRowWidth() {
			return this.width - 2 * GAP;
		}

		@Override
		protected int scrollBarX() {
			return this.getRight() - 6;
		}

		/** Without the usual frame, the checkboxes belong to the preview. */
		@Override
		protected void extractListBackground(GuiGraphicsExtractor graphics) {
		}

		@Override
		protected void extractListSeparators(GuiGraphicsExtractor graphics) {
		}

		private final class Entry extends ContainerObjectSelectionList.Entry<Entry> {
			private final String name;
			private final Checkbox checkbox;

			private Entry(State.Toggle toggle) {
				this.name = toggle.name();
				this.checkbox = Checkbox.builder(Component.literal(toggle.name()), AvatarTab.this.minecraft.font)
						.selected(toggle.on())
						.onValueChange((checkbox, on) -> Sona.toggle(new State.Toggle(this.name, !on)))
						.build();
			}

			private State.Toggle toggle() {
				return new State.Toggle(this.name, this.checkbox.selected());
			}

			@Override
			public void extractContent(GuiGraphicsExtractor graphics, boolean hovered) {
				this.checkbox.adjustWidth(this.getContentWidth(), AvatarTab.this.minecraft.font);
				this.checkbox.setPosition(this.getContentX(), this.getContentY());
				this.checkbox.extractRenderState(graphics);
			}

			@Override
			public List<? extends GuiEventListener> children() {
				return List.of(this.checkbox);
			}

			@Override
			public List<? extends NarratableEntry> narratables() {
				return List.of(this.checkbox);
			}
		}
	}
}
