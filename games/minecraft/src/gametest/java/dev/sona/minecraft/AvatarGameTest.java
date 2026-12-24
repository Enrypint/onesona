package dev.sona.minecraft;

import com.mojang.blaze3d.platform.InputConstants;
import dev.sona.minecraft.gui.SonaScreen;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.FileSystem;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.stream.IntStream;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestServerContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.client.gametest.v1.screenshot.TestScreenshotOptions;
import net.minecraft.client.CameraType;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.player.RemotePlayer;
import net.minecraft.core.UUIDUtil;
import net.minecraft.world.entity.Entity;

/** Wears the first avatar of the avatars folder and takes a picture of everything that shows it. */
public final class AvatarGameTest implements FabricClientGameTest {
	private static final int PATIENCE = 1200;

	private ClientGameTestContext context;
	private TestServerContext server;
	private String name;

	@Override
	public void runTest(ClientGameTestContext context) {
		this.context = context;
		context.waitFor(minecraft -> !usable().isEmpty(), PATIENCE);
		State.Avatar avatar = context.computeOnClient(minecraft -> usable().getFirst());
		this.name = avatar.name();
		try (TestSingleplayerContext world = context.worldBuilder().create()) {
			this.server = world.getServer();
			this.server.runCommand("execute as @a at @s align xz positioned ~0.5 ~ ~0.5 run function sona-test:camp");
			context.runOnClient(minecraft -> Sona.set(avatar.id(), "avatar"));
			context.waitFor(minecraft -> Sona.state().wearing() != null && Sona.state().wearing().status().equals("ready"), PATIENCE);
			world.getConnection().waitForChunksRender();
			this.menus();
			this.hud(false);
			this.player();
			this.postcards();
			this.mobs();
			this.crowd();
			this.prop();
		}
	}

	private void player() {
		this.run("attribute @p minecraft:camera_distance base set 3");
		this.run("item replace entity @p weapon.mainhand with minecraft:diamond_sword");
		this.run("item replace entity @p weapon.offhand with minecraft:shield");
		this.stand(0, 5, 180, 10);
		this.view(CameraType.THIRD_PERSON_FRONT, "front");
		this.run("clear @p", "item replace entity @p armor.chest with minecraft:elytra");
		this.stand(0, 0, 0, 10);
		this.view(CameraType.THIRD_PERSON_BACK, "back-with-elytra");
		this.run("clear @p");

		this.stand(0, 8, 180, 10);
		this.context.getInput().holdKey(options -> options.keyUp);
		this.view(CameraType.THIRD_PERSON_FRONT, "walking");
		this.context.getInput().releaseKey(options -> options.keyUp);
		this.stand(23, 7, 180, 0);
		this.context.getInput().holdKey(options -> options.keySprint);
		this.context.getInput().holdKey(options -> options.keyUp);
		this.view(CameraType.THIRD_PERSON_FRONT, "swimming");
		this.context.getInput().releaseKey(options -> options.keySprint);
		this.context.getInput().releaseKey(options -> options.keyUp);

		this.stand(0, 5, 180, 10);
		this.run("summon minecraft:minecart ~ ~ ~5 {Tags:[\"seat\"]}", "ride @p mount @e[tag=seat,limit=1]");
		this.view(CameraType.THIRD_PERSON_FRONT, "riding");
		this.run("ride @p dismount", "kill @e[tag=seat]");

	}

	private void menus() {
		this.stand(0, 0, 0, 50);
		this.run("item replace entity @p weapon.mainhand with minecraft:filled_map[minecraft:map_id=0]");
		this.view(CameraType.FIRST_PERSON, "first-person-map");
		this.run("clear @p");
		this.stand(0, 0, 0, 0);
		this.view(CameraType.FIRST_PERSON, "first-person");
		List<State.Toggle> before = this.context.computeOnClient(minecraft -> Sona.state().toggles());
		this.context.getInput().resizeWindow(1600, 900);
		this.context.getInput().holdKey(InputConstants.KEY_B);
		this.context.waitTicks(2);
		this.context.getInput().setCursorPos(940, 340);
		this.context.waitTicks(10);
		this.shoot("wheel");
		this.context.getInput().releaseKey(InputConstants.KEY_B);
		this.context.waitTicks(2);
		List<State.Toggle> changed = this.context.computeOnClient(minecraft -> Sona.state().toggles());
		changed = changed.stream().filter(toggle -> !before.contains(toggle)).toList();
		if (changed.size() != 1) {
			throw new AssertionError("The wheel should switch one toggle, not " + changed);
		}
		State.Toggle switched = changed.getFirst();
		this.context.runOnClient(minecraft -> Sona.toggle(switched));
		this.context.getInput().resizeWindow(854, 480);

		this.context.runOnClient(minecraft -> {
			Sona.set(true, "games", "minecraft", "doll");
			Sona.set("bottomRight", "games", "minecraft", "dollCorner");
		});
		this.view(CameraType.FIRST_PERSON, "doll");
		this.context.setScreen(() -> new SonaScreen(null));
		this.context.waitTicks(20);
		this.shoot("screen-avatar");
		for (int tab = 1; tab <= 2; tab++) {
			this.context.getInput().setCursorPos(180 + tab * 248, 28);
			this.context.getInput().pressMouse(InputConstants.MOUSE_BUTTON_LEFT);
			this.context.waitTicks(2);
			this.shoot("screen-tab-" + (tab + 1));
		}
		this.context.setScreen(() -> null);
		this.context.runOnClient(minecraft -> Sona.set(false, "games", "minecraft", "doll"));
	}

	private void mobs() {
		this.stand(0, 0, 0, 10);
		this.run("summon minecraft:husk ~-1 ~ ~3 {%s,Rotation:[180f,0f],equipment:{mainhand:{id:\"minecraft:iron_axe\",count:1}}}",
				"summon minecraft:husk ~1 ~ ~3 {%s,Rotation:[90f,0f],equipment:{mainhand:{id:\"minecraft:iron_sword\",count:1},"
						+ "offhand:{id:\"minecraft:shield\",count:1}}}",
				"summon minecraft:husk ~-3 ~ ~3 {NoAI:1b,PersistenceRequired:1b,Rotation:[180f,0f]}");
		this.view(CameraType.FIRST_PERSON, "named-mobs");
		this.run("effect give @e[type=minecraft:husk] minecraft:glowing 60");
		this.view(CameraType.FIRST_PERSON, "named-mobs-glowing");
		this.run("kill @e[type=minecraft:husk]");
		this.context.waitTicks(8);
		this.shoot("named-mobs-dying");
		this.context.waitTicks(80);
		this.run("kill @e[type=minecraft:item]");
		String[] poses = {"crouching", "swimming", "fall_flying", "sleeping"};
		for (int i = 0; i < poses.length; i++) {
			this.run("summon minecraft:mannequin ~" + (3 - 2 * i) + " ~ ~4 {%s,Rotation:[120f,0f],pose:\"" + poses[i] + "\"}");
		}
		this.view(CameraType.FIRST_PERSON, "mannequins");
	}

	/** Wide pictures without the HUD, taken by a small player, for the README. */
	private void postcards() {
		this.run("attribute @p minecraft:scale base set 0.6",
				"summon minecraft:mannequin ~-0.2 ~ ~2.6 {%s,Rotation:[155f,0f]}",
				"summon minecraft:mannequin ~2.4 ~ ~6.4 {Rotation:[170f,0f]}");
		this.context.runOnClient(minecraft -> minecraft.options.setCameraType(CameraType.FIRST_PERSON));
		this.stand(0, -1, -4, 4);
		this.context.runOnClient(minecraft -> minecraft.options.fov().set(50));
		this.run("time set 10500");
		this.context.waitTicks(40);
		this.context.takeScreenshot(TestScreenshotOptions.of("postcard-day").withSize(1600, 900));
		this.run("time set 14500");
		this.context.waitTicks(40);
		this.context.takeScreenshot(TestScreenshotOptions.of("postcard-night").withSize(1600, 900));
		this.run("attribute @p minecraft:scale base reset", "kill @e[type=minecraft:mannequin]", "time set 1000");
		this.context.runOnClient(minecraft -> minecraft.options.fov().set(70));
		this.context.waitTicks(80);
	}

	/** Players behind the camera are named too, and of a crowd the nearest. */
	private void crowd() {
		this.stand(0, 0, 0, 10);
		List<RemotePlayer> crowd = this.context.computeOnClient(minecraft -> IntStream.range(0, Avatars.CROWD + 4).mapToObj(i -> {
			RemotePlayer other = new RemotePlayer(minecraft.level, UUIDUtil.createOfflineProfile("Other" + i));
			other.setId(1_000_000 + i);
			other.setPos(minecraft.player.position().add(0, 0, -1 - i / 10.0));
			return other;
		}).toList());
		this.context.runOnClient(minecraft -> minecraft.level.addEntity(crowd.getFirst()));
		this.expectNamed(crowd, 0, 1);
		this.context.runOnClient(minecraft -> crowd.stream().skip(1).forEach(minecraft.level::addEntity));
		this.expectNamed(crowd, 0, Avatars.CROWD);
		this.leave(crowd.subList(0, 10));
		this.expectNamed(crowd, 10, crowd.size());
		this.leave(crowd);
		this.expectNamed(crowd, 0, 0);
	}

	private void leave(List<RemotePlayer> players) {
		this.context.runOnClient(minecraft ->
				players.forEach(player -> minecraft.level.removeEntity(player.getId(), Entity.RemovalReason.DISCARDED)));
	}

	/** Fails unless the engine knows exactly the players from `first` up to `end`. */
	private void expectNamed(List<RemotePlayer> players, int first, int end) {
		this.context.waitTicks(21);
		List<Integer> named = this.context.computeOnClient(minecraft -> IntStream.range(0, players.size())
				.filter(i -> Avatars.of(players.get(i)) instanceof Character character && character.id() != 0).boxed().toList());
		if (!named.equals(IntStream.range(first, end).boxed().toList())) {
			throw new AssertionError("Players %d to %d should be named, not %s".formatted(first, end - 1, named));
		}
	}

	/** An avatar without a skeleton, such as a single prop, must not break the game. */
	private void prop() {
		Path avatars = this.context.computeOnClient(minecraft -> Path.of(Sona.state().folder()));
		try (FileSystem pip = FileSystems.newFileSystem(avatars.resolve("pip.sona"))) {
			Path prop = Files.createDirectories(avatars.resolve("prop"));
			Files.copy(pip.getPath("lantern.glb"), prop.resolve("lantern.glb"));
			Files.writeString(prop.resolve("sona.json"), "{\"id\": \"test.prop\", \"name\": \"Prop\", \"model\": \"lantern.glb\"}");
		} catch (IOException error) {
			throw new UncheckedIOException(error);
		}
		this.context.waitFor(minecraft -> usable().size() == 3, PATIENCE);
		this.context.runOnClient(minecraft -> Sona.set("test.prop", "avatar"));
		this.context.waitFor(minecraft -> Sona.state().wearing().status().equals("ready"), PATIENCE);
		this.run("item replace entity @p weapon.mainhand with minecraft:diamond_sword", "item replace entity @p armor.chest with minecraft:elytra");
		this.view(CameraType.THIRD_PERSON_FRONT, "prop");
		this.run("clear @p");
		this.hud(true);
		this.view(CameraType.FIRST_PERSON, "prop-first-person");
	}

	private static List<State.Avatar> usable() {
		return Sona.running() ? Sona.state().avatars().stream().filter(avatar -> avatar.error() == null).toList() : List.of();
	}

	/** Runs commands from the middle of the camp. `%s` becomes the data of a mob that wears the avatar and stands still. */
	private void run(String... commands) {
		for (String command : commands) {
			String data = "CustomName:\"" + this.name + "\",NoAI:1b,PersistenceRequired:1b";
			this.server.runCommand("execute at @e[tag=camp,limit=1] run " + command.replace("%s", data));
		}
	}

	/** Puts the player somewhere in the camp, with the body turned a little away from where they look. */
	private void stand(double x, double z, float yaw, float pitch) {
		this.run("tp @p ~%s ~ ~%s %s %s".formatted(x, z, yaw, pitch));
		this.context.waitTicks(5);
		this.context.runOnClient(minecraft -> {
			LocalPlayer player = minecraft.player;
			player.yBodyRot = player.yBodyRotO = yaw + 35;
		});
	}

	private void hud(boolean visible) {
		if (this.context.computeOnClient(minecraft -> minecraft.gui.hud.isHidden()) == visible) {
			this.context.getInput().pressKey(options -> options.keyToggleGui);
		}
	}

	private void view(CameraType camera, String name) {
		this.context.runOnClient(minecraft -> minecraft.options.setCameraType(camera));
		this.context.waitTicks(20);
		this.shoot(name);
	}

	private void shoot(String name) {
		this.context.runOnClient(minecraft -> minecraft.gui.toastManager().clear());
		this.context.takeScreenshot(name);
	}
}
