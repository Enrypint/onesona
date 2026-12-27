package dev.sona.zomboid;

import dev.sona.Library;
import java.nio.file.Path;
import java.util.Map;
import java.util.Set;
import java.util.function.BooleanSupplier;
import org.joml.Matrix4f;
import org.json.JSONArray;
import org.json.JSONObject;
import se.krka.kahlua.integration.annotations.LuaMethod;
import se.krka.kahlua.vm.KahluaTable;
import zombie.Lua.LuaManager;
import zombie.ZomboidFileSystem;
import zombie.characters.IsoPlayer;
import zombie.core.SpriteRenderer;
import zombie.core.opengl.RenderThread;
import zombie.core.znet.SteamUser;
import zombie.core.znet.SteamUtils;
import zombie.debug.DebugLog;
import zombie.network.GameClient;
import zombie.ui.UIManager;

/**
 * Runs the engine and passes the player's choices on to it.
 *
 * The game thread asks, the render thread does: only the latter calls the library and OpenGL. The methods named `sona...`
 * are what the mod's Lua files can call.
 */
public final class Sona {
	private static final String GAME = "project-zomboid";
	/** Up and to the left of the screen lies north, and the engine hears from the middle of the picture. */
	private static final float VIEW = (float) -Math.PI / 4;

	/** Null until the engine runs, and after something went wrong. */
	private static volatile Library library;
	private static volatile boolean startWanted = true;
	private static volatile JSONObject state = new JSONObject();
	private static volatile Options options = new Options(new JSONObject());
	private static long metAt;
	private static int revision;
	private static String online;
	private static JSONObject shown;
	private static KahluaTable table;

	private Sona() {
	}

	/**
	 * Gives the functions below to Lua. ZombieBuddy does that when the game starts, but not for a mod that is turned on later.
	 */
	static void expose() {
		if (LuaManager.exposer != null && LuaManager.env != null) {
			LuaManager.exposer.exposeGlobalFunctions(new Sona());
		}
	}

	/** The options that only this game has. They live in the engine's settings under `games.project-zomboid`. */
	record Options(boolean world, boolean dolls, int worldRate, int dollRate, boolean doll, String dollCorner, int dollSize) {
		Options(JSONObject saved) {
			this(
					saved.optBoolean("world", true), saved.optBoolean("dolls", true), saved.optInt("worldRate", 60), saved.optInt("dollRate", 60),
					saved.optBoolean("doll"), saved.optString("dollCorner", "bottomLeft"), saved.optInt("dollSize", 25));
		}
	}

	static Options options() {
		return options;
	}

	static Library library() {
		return library;
	}

	/** Runs in every frame of a game, also while it is paused. */
	@LuaMethod(name = "sonaTick", global = true)
	public static void tick() {
		IsoPlayer player = IsoPlayer.players[0];
		if (player == null) {
			return;
		}
		boolean dead = player.isDead();
		Avatars.Report report = new Avatars.Report(
				player, dead ? 0 : player.getBodyDamage().getOverallBodyHealth() / 100, player.getZombieKills(),
				dead, player.isOnFire(), player.isAsleep(), player.isAttackStarted());
		Matrix4f ears = Snapshot.place(player).rotateY(VIEW);
		String id = GameClient.client && SteamUtils.isSteamModeEnabled() ? Long.toString(SteamUser.GetSteamID()) : null;
		RenderThread.queueInvokeOnRenderContext(() -> frame(report, ears, id));
		attempt(() -> {
			Corpses.repaint();
			return true;
		});
		if (System.nanoTime() - metAt > Avatars.SECOND) {
			metAt = System.nanoTime();
			Set<String> others = id == null ? Set.of() : Snapshot.others(player);
			later(() -> {
				Avatars.meet(library, others);
				return true;
			});
		}
	}

	/** Runs right before the game draws its interface, which therefore covers the doll. */
	@LuaMethod(name = "sonaDoll", global = true)
	public static void doll() {
		IsoPlayer player = IsoPlayer.players[0];
		JSONObject wearing = state.optJSONObject("wearing");
		if (options.doll && UIManager.visibleAllUi && wearing != null && wearing.getString("status").equals("ready")
				&& player != null && !player.isDead() && player.legsSprite.hasActiveModel()) {
			attempt(() -> SpriteRenderer.instance.drawGeneric(new Doll(player, options)) != null);
		}
	}

	/** Runs when the main menu opens. */
	@LuaMethod(name = "sonaLeave", global = true)
	public static void leave() {
		later(() -> {
			online = null;
			library.leave();
			Avatars.clear();
			return true;
		});
	}

	@LuaMethod(name = "sonaRestart", global = true)
	public static void restart() {
		startWanted = true;
	}

	/** Changes a setting, for example `sonaSet("games.project-zomboid.world", false)`. */
	@LuaMethod(name = "sonaSet", global = true)
	public static void set(String path, Object value) {
		Object patch = value;
		String[] keys = path.split("\\.");
		for (int i = keys.length - 1; i >= 0; i--) {
			patch = new JSONObject().put(keys[i], patch);
		}
		String text = patch.toString();
		later(() -> library.set(text));
	}

	@LuaMethod(name = "sonaToggle", global = true)
	public static void toggle(String name, boolean on) {
		later(() -> {
			library.toggle(name, on);
			return true;
		});
	}

	/** Plays a reaction of the avatar, or starts and ends it if it lasts. */
	@LuaMethod(name = "sonaPlay", global = true)
	public static void play(String name) {
		later(() -> {
			library.play(name);
			return true;
		});
	}

	/** The engine's state as a table. It is a new table whenever something changed. */
	@LuaMethod(name = "sonaState", global = true)
	public static KahluaTable state() {
		if (shown != state) {
			shown = state;
			table = (KahluaTable) toLua(shown);
		}
		return table;
	}

	/** Does something with the engine. If it goes wrong, the mod stops and everybody looks like a survivor again. */
	static boolean attempt(BooleanSupplier action) {
		try {
			return library != null && action.getAsBoolean();
		} catch (RuntimeException | LinkageError error) {
			fail(error);
			return false;
		}
	}

	private static void later(BooleanSupplier action) {
		RenderThread.queueInvokeOnRenderContext(() -> attempt(action));
	}

	private static void frame(Avatars.Report report, Matrix4f ears, String id) {
		if (startWanted) {
			startWanted = false;
			start();
		}
		attempt(() -> {
			library.listen(ears);
			if (id != null && !id.equals(online)) {
				online = id;
				library.join(id);
			}
			Avatars.report(report);
			int news = library.tick() * 2 + (Avatars.hooked ? 1 : 0);
			if (news != revision) {
				revision = news;
				learn(new JSONObject(library.state()));
			}
			return true;
		});
	}

	private static void start() {
		try {
			Avatars.clear();
			library = Library.start(GAME, Path.of(ZomboidFileSystem.instance.getCacheDir(), "Sona"));
			revision = -1;
			online = null;
		} catch (RuntimeException | LinkageError error) {
			fail(error);
		}
	}

	private static void learn(JSONObject fresh) {
		JSONObject games = fresh.getJSONObject("settings").getJSONObject("games");
		options = new Options(games.optJSONObject(GAME, new JSONObject()));
		games.put(GAME, new JSONObject(Map.of(
				"world", options.world, "dolls", options.dolls, "worldRate", options.worldRate, "dollRate", options.dollRate,
				"doll", options.doll, "dollCorner", options.dollCorner, "dollSize", options.dollSize)));
		state = fresh.put("hooked", Avatars.hooked).put("steam", SteamUtils.isSteamModeEnabled());
	}

	private static void fail(Throwable error) {
		library = null;
		DebugLog.log("Sona stopped, so everybody looks like a survivor: " + error + (error.getCause() == null ? "" : ", " + error.getCause()));
		state = new JSONObject().put("failed", String.valueOf(error.getMessage()));
	}

	private static Object toLua(Object value) {
		if (value instanceof JSONObject object) {
			KahluaTable table = LuaManager.platform.newTable();
			object.keySet().forEach(key -> table.rawset(key, toLua(object.get(key))));
			return table;
		}
		if (value instanceof JSONArray array) {
			KahluaTable table = LuaManager.platform.newTable();
			for (int i = 0; i < array.length(); i++) {
				table.rawset(i + 1, toLua(array.get(i)));
			}
			return table;
		}
		return value instanceof Number number ? (Object) number.doubleValue() : value == JSONObject.NULL ? null : value;
	}
}
