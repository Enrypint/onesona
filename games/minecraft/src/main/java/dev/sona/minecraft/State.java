package dev.sona.minecraft;

import com.google.gson.Gson;
import com.google.gson.JsonObject;
import com.google.gson.annotations.SerializedName;
import java.util.List;
import org.jspecify.annotations.Nullable;

/** What the engine reports about avatars, settings and the network. */
public record State(String folder, List<Avatar> avatars, @Nullable Wearing wearing, Settings settings, String network) {
	private static final Gson GSON = new Gson();

	/** `error` tells why the avatar cannot be used. */
	public record Avatar(String id, String name, List<String> authors, @Nullable String error) {
	}

	/** `reason` is only there when `status` is "failed". `toggles` only when it is "ready". */
	public record Wearing(String status, @Nullable String reason, @Nullable List<Toggle> toggles) {
	}

	public record Toggle(String name, boolean on) {
	}

	public record Settings(
		String avatar, String height, float volume, int maxTexture, boolean showOthers, String relay, JsonObject games
	) {
	}

	/** The options that only Minecraft has. They live in the engine's settings under `games.minecraft`. */
	public record Options(boolean doll, @Nullable Corner dollCorner, int dollSize) {
		public static final int SMALLEST = 40;
		public static final int LARGEST = 160;

		public Options {
			dollCorner = dollCorner == null ? Corner.TOP_LEFT : dollCorner;
			dollSize = dollSize == 0 ? 80 : Math.clamp(dollSize, SMALLEST, LARGEST);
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

	static State parse(String json) {
		return GSON.fromJson(json, State.class);
	}

	public Options options() {
		JsonObject options = this.settings.games.getAsJsonObject("minecraft");
		return options == null ? new Options(false, null, 0) : GSON.fromJson(options, Options.class);
	}

	public List<Toggle> toggles() {
		return this.wearing == null || this.wearing.toggles == null ? List.of() : this.wearing.toggles;
	}
}
