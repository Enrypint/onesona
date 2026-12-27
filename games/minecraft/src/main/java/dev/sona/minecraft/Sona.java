package dev.sona.minecraft;

import com.google.gson.Gson;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.mojang.blaze3d.platform.InputConstants;
import dev.sona.Library;
import dev.sona.minecraft.gui.Doll;
import dev.sona.minecraft.gui.SonaScreen;
import dev.sona.minecraft.gui.ToggleWheel;
import java.util.function.Supplier;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.fabricmc.fabric.api.client.rendering.v1.hud.VanillaHudElements;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Camera;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.world.phys.Vec3;
import org.joml.Matrix4f;
import org.joml.Vector3fc;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/** Starts the mod, keeps the engine in step with the game and passes on the player's choices. */
public final class Sona implements ClientModInitializer {
	static final Logger LOG = LoggerFactory.getLogger("Sona");
	/** Farther out, the engine's 32-bit positions become too coarse for swinging hair. */
	private static final double REACH = 4096;

	/** Null when Sona cannot run here. */
	private static @Nullable Library engine;
	private static int revision;
	private static State state;
	private static int frame;
	/** Seconds that the frames took so far, by the clock that moves everybody in the world. */
	private static double clock;
	private static Vec3 origin = Vec3.ZERO;
	private static Matrix4f camera = new Matrix4f();

	@Override
	public void onInitializeClient() {
		try {
			engine = Library.start("minecraft", FabricLoader.getInstance().getGameDir().resolve(".cache/sona"));
		} catch (IllegalStateException error) {
			LOG.warn("Everybody keeps their Minecraft skin, because Sona cannot run: {}", error.getMessage());
			return;
		}
		beginFrame(Vec3.ZERO, new Matrix4f());
		Painter.register();

		KeyMapping.Category category = KeyMapping.Category.register(id("sona"));
		KeyMapping screen = KeyMappingHelper.registerKeyMapping(new KeyMapping("key.sona.screen", InputConstants.KEY_K, category));
		KeyMapping wheel = KeyMappingHelper.registerKeyMapping(new KeyMapping("key.sona.wheel", InputConstants.KEY_B, category));
		ClientTickEvents.END_CLIENT_TICK.register(minecraft -> {
			Avatars.tick(minecraft);
			while (screen.consumeClick()) {
				minecraft.gui.setScreen(new SonaScreen(null));
			}
			while (wheel.consumeClick()) {
				if (engine.openWheel()) {
					if (!wheel.isDown()) {
						// The player let go before the wheel could notice.
						engine.releaseWheel();
					}
					minecraft.gui.setScreen(new ToggleWheel(wheel));
				} else {
					String reason = state.wearing() == null ? "sona.no_avatar" : "sona.wheel.empty";
					minecraft.gui.hud.setOverlayMessage(Component.translatable(reason), false);
				}
			}
		});

		HudElementRegistry.attachElementBefore(VanillaHudElements.CHAT, id("doll"), new Doll());
		ClientPlayConnectionEvents.JOIN.register(
				(listener, sender, minecraft) -> engine.join(listener.getLocalGameProfile().id().toString()));
		ClientPlayConnectionEvents.DISCONNECT.register((listener, minecraft) -> {
			Voice.forgetOthers();
			if (engine != null) {
				engine.leave();
			}
		});
		ClientLifecycleEvents.CLIENT_STOPPING.register(minecraft -> {
			engine.stop();
			// The game may still disconnect and draw a frame after this.
			engine = null;
		});
	}

	/** Runs before anything of a new frame is prepared. */
	public static void beginFrame(Camera camera, float seconds) {
		if (engine != null) {
			clock += seconds;
			Vector3fc left = camera.leftVector();
			Vector3fc up = camera.upVector();
			Vector3fc forward = camera.forwardVector();
			beginFrame(camera.position(), new Matrix4f(
					left.x(), left.y(), left.z(), 0, up.x(), up.y(), up.z(), 0, forward.x(), forward.y(), forward.z(), 0, 0, 0, 0, 1));
		}
	}

	private static void beginFrame(Vec3 position, Matrix4f turn) {
		frame++;
		if (position.distanceToSqr(origin) > REACH * REACH) {
			origin = position;
		}
		camera = world(position, turn).mul(Pose.AXES);
		engine.listen(camera);
		int news = engine.tick();
		if (news != revision) {
			revision = news;
			state = State.parse(engine.state());
			Avatars.learnNames(state.avatars());
		}
	}

	/** Poses somebody in a menu. Metal looks different from everywhere, and here somebody looks at it from the front. */
	static <T> T inMenu(Supplier<T> pose) {
		engine.listen(world(new Vec3(0, 1, -4), new Matrix4f()).mul(Pose.AXES));
		T result = pose.get();
		engine.listen(camera);
		return result;
	}

	/** Places something at `position` in the world the engine sees. */
	static Matrix4f world(Vec3 position, Matrix4f turn) {
		Vec3 near = position.subtract(origin);
		return new Matrix4f(Pose.AXES).translate((float) near.x, (float) near.y, (float) near.z).mul(turn);
	}

	public static boolean running() {
		return engine != null;
	}

	public static Library engine() {
		return engine;
	}

	/** Counts the frames of the game. */
	static int frame() {
		return frame;
	}

	static double clock() {
		return clock;
	}

	/** A new object whenever something changed. */
	public static State state() {
		return state;
	}

	/** Changes one of the engine's settings, for example `set(0.5, "volume")`. */
	public static void set(Object value, String... path) {
		JsonElement patch = new Gson().toJsonTree(value);
		for (int i = path.length - 1; i >= 0; i--) {
			JsonObject parent = new JsonObject();
			parent.add(path[i], patch);
			patch = parent;
		}
		if (!engine.set(patch.toString())) {
			LOG.warn("Could not save {}", patch);
		}
	}

	public static void toggle(State.Toggle toggle) {
		engine.toggle(toggle.name(), !toggle.on());
	}

	public static Identifier id(String path) {
		return Identifier.fromNamespaceAndPath("sona", path);
	}
}
