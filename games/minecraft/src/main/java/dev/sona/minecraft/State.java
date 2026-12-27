package dev.sona.minecraft;

import com.google.gson.Gson;
import com.google.gson.annotations.SerializedName;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** What the engine reports about avatars, settings and the network. */
public record State(
	String folder, List<Avatar> avatars, @Nullable Wearing wearing, Body body, Settings settings, String network, Audience audience,
	boolean deaf
) {
	private static final Gson GSON = new Gson();

	/** `error` tells why the avatar cannot be used. */
	public record Avatar(String id, String name, List<String> authors, @Nullable String error) {
	}

	/** `reason` is only there when `status` is "failed". `toggles` and `wheel` only when it is "ready". */
	public record Wearing(String status, @Nullable String reason, @Nullable List<Toggle> toggles, @Nullable List<Entry> wheel) {
		public boolean isReady() {
			return this.status.equals("ready");
		}
	}

	public record Toggle(String name, boolean on) {
	}

	/** Something that the wheel offers. Groups have `entries`, and not every kind has a `name`. */
	public record Entry(String kind, @Nullable String name, boolean on, @Nullable List<Entry> entries) {
	}

	/** Who sees the player's avatar. */
	public enum Audience {
		@SerializedName("everybody") EVERYBODY,
		@SerializedName("friends") FRIENDS,
		@SerializedName("nobody") NOBODY,
		@SerializedName("private") PRIVATE
	}

	/** What the player changed about the worn avatar. 1 is as the author made it. */
	public record Body(float size, float head, float swing) {
	}

	public record Settings(
		String avatar, String height, float volume, int maxTexture, boolean showOthers, boolean online, boolean microphone, Games games
	) {
	}

	public record Games(@Nullable Options minecraft) {
		public Games {
			minecraft = minecraft == null ? new Options(false, null, 0, null, null, false, null) : minecraft;
		}
	}

	/** The options that only Minecraft has. The size of the doll is in percent of the screen's height. */
	public record Options(
		boolean doll, @Nullable Corner dollCorner, int dollSize, @Nullable FirstPerson firstPerson,
		@Nullable Animations animations, boolean armour, @Nullable Boolean headItems
	) {
		public static final int SMALLEST = 15;
		public static final int LARGEST = 80;

		public Options {
			dollCorner = dollCorner == null ? Corner.TOP_LEFT : dollCorner;
			dollSize = dollSize == 0 ? 35 : Math.clamp(dollSize, SMALLEST, LARGEST);
			firstPerson = firstPerson == null ? FirstPerson.BODY : firstPerson;
			animations = animations == null ? Animations.GAME : animations;
			headItems = headItems == null || headItems;
		}
	}

	public enum Corner {
		@SerializedName("topLeft") TOP_LEFT("topLeft"),
		@SerializedName("topRight") TOP_RIGHT("topRight"),
		@SerializedName("bottomLeft") BOTTOM_LEFT("bottomLeft"),
		@SerializedName("bottomRight") BOTTOM_RIGHT("bottomRight");

		public final String key;

		Corner(String key) {
			this.key = key;
		}
	}

	/** What the player sees of their own avatar in first person. */
	public enum FirstPerson {
		@SerializedName("body") BODY("body"),
		@SerializedName("arms") ARMS("arms");

		public final String key;

		FirstPerson(String key) {
			this.key = key;
		}
	}

	/** What moves an avatar while nothing special happens. */
	public enum Animations {
		@SerializedName("game") GAME("game"),
		@SerializedName("own") OWN("own");

		public final String key;

		Animations(String key) {
			this.key = key;
		}
	}

	static State parse(String json) {
		return GSON.fromJson(json, State.class);
	}

	public Options options() {
		return this.settings.games.minecraft;
	}

	public List<Toggle> toggles() {
		return this.wearing == null || this.wearing.toggles == null ? List.of() : this.wearing.toggles;
	}
}
