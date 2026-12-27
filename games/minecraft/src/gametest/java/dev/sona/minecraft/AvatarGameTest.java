package dev.sona.minecraft;

import com.mojang.blaze3d.platform.InputConstants;
import dev.sona.Library;
import dev.sona.minecraft.gui.SonaScreen;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.ByteBuffer;
import java.nio.file.FileSystem;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.EnumSet;
import java.util.List;
import java.util.Set;
import java.util.stream.Collectors;
import java.util.stream.IntStream;
import java.util.stream.Stream;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestServerContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.client.gametest.v1.screenshot.TestScreenshotOptions;
import net.minecraft.client.CameraType;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.player.RemotePlayer;
import net.minecraft.core.UUIDUtil;
import net.minecraft.world.entity.Entity;
import org.joml.Matrix4f;
import org.joml.Vector3f;

/** Wears the first avatar of the avatars folder and takes a picture of everything that shows it. */
public final class AvatarGameTest implements FabricClientGameTest {
	private static final int PATIENCE = 1200;

	private ClientGameTestContext context;
	private TestServerContext server;
	private String name;
	private String other;

	@Override
	public void runTest(ClientGameTestContext context) {
		this.context = context;
		context.waitFor(minecraft -> !usable().isEmpty(), PATIENCE);
		State.Avatar avatar = context.computeOnClient(minecraft -> usable().getFirst());
		this.name = avatar.name();
		this.other = context.computeOnClient(minecraft -> usable().getLast().name());
		try (TestSingleplayerContext world = context.worldBuilder().create()) {
			this.server = world.getServer();
			this.server.runCommand("execute as @a at @s align xz positioned ~0.5 ~ ~0.5 run function sona-test:camp");
			context.runOnClient(minecraft -> Sona.set(avatar.id(), "avatar"));
			context.waitFor(minecraft -> Sona.state().wearing() != null && Sona.state().wearing().isReady(), PATIENCE);
			world.getConnection().waitForChunksRender();
			this.firstPerson();
			this.gliding();
			this.views();
			this.wheel();
			this.menus();
			this.hud(false);
			this.player();
			this.animations();
			this.takeover();
			this.twice();
			this.speaking();
			this.armour();
			this.postcards();
			this.people();
			this.animals();
			this.crowd();
			this.prop();
			this.otherSpine();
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

	/** Tapping the key keeps the wheel open, so that clicks can switch several things. */
	private void wheel() {
		this.stand(0, 0, 0, 50);
		List<State.Toggle> before = this.toggles();
		this.context.getInput().resizeWindow(1600, 900);
		this.context.getInput().holdKey(InputConstants.KEY_B);
		this.pointAt(1);
		this.context.waitTicks(10);
		this.shoot("wheel");
		this.context.getInput().releaseKey(InputConstants.KEY_B);
		this.expectSwitched(before, 1);

		this.context.getInput().pressKey(InputConstants.KEY_B);
		this.click(1);
		this.click(2);
		this.click(4);
		this.expectSwitched(before, 2);
		this.shoot("wheel-kept-open");
		this.click(2);
		this.click(4);
		this.expectSwitched(before, 0);
		this.click(this.context.computeOnClient(minecraft -> Sona.state().wearing().wheel().size()) - 1);
		this.pointAt(1);
		this.context.waitTicks(10);
		this.shoot("wheel-reactions");
		this.context.getInput().pressMouse(InputConstants.MOUSE_BUTTON_RIGHT);
		this.closeWheel();

		// Whoever taps twice while pointing at something only wanted to look.
		this.context.getInput().pressKey(InputConstants.KEY_B);
		this.pointAt(1);
		this.closeWheel();
		this.expectSwitched(before, 0);
		this.context.getInput().resizeWindow(854, 480);
	}

	private void closeWheel() {
		this.context.getInput().pressKey(InputConstants.KEY_B);
		this.context.waitTicks(2);
		if (this.context.computeOnClient(minecraft -> minecraft.gui.screen()) != null) {
			throw new AssertionError("The key should close the wheel");
		}
	}

	/** Points at one of the places on the wheel, counted clockwise from the top. */
	private void pointAt(int place) {
		this.context.waitTicks(2);
		int places = this.context.computeOnClient(minecraft -> Sona.state().wearing().wheel().size());
		double angle = 2 * Math.PI * place / places;
		this.context.getInput().setCursorPos(800 + 200 * Math.sin(angle), 450 - 200 * Math.cos(angle));
		this.context.waitTicks(2);
	}

	private void click(int place) {
		this.pointAt(place);
		this.context.getInput().pressMouse(InputConstants.MOUSE_BUTTON_LEFT);
	}

	private List<State.Toggle> toggles() {
		return this.context.computeOnClient(minecraft -> Sona.state().toggles());
	}

	private void expectSwitched(List<State.Toggle> before, int count) {
		this.context.waitTicks(2);
		List<State.Toggle> changed = this.toggles().stream().filter(toggle -> !before.contains(toggle)).toList();
		if (changed.size() != count) {
			throw new AssertionError("The wheel should switch %d toggles, not %s".formatted(count, changed));
		}
	}

	private void menus() {
		this.stand(0, 0, 0, 50);
		this.context.setScreen(() -> new PauseScreen(true));
		this.context.waitTicks(5);
		this.shoot("pause-menu");
		this.option(true, "doll");
		this.option("bottomRight", "dollCorner");
		this.context.setScreen(() -> null);
		this.view(CameraType.FIRST_PERSON, "doll");
		this.context.setScreen(() -> new SonaScreen(null));
		this.context.waitTicks(20);
		this.shoot("screen-avatar");
		this.context.getInput().setCursorPos(480, 160);
		this.context.getInput().scroll(4);
		this.context.getInput().holdMouse(InputConstants.MOUSE_BUTTON_RIGHT);
		this.context.getInput().moveCursor(0, 130);
		this.context.waitTicks(2);
		this.context.getInput().releaseMouse(InputConstants.MOUSE_BUTTON_RIGHT);
		this.shoot("screen-avatar-closer");
		for (int tab = 1; tab <= 2; tab++) {
			this.context.getInput().setCursorPos(180 + tab * 248, 28);
			this.context.getInput().pressMouse(InputConstants.MOUSE_BUTTON_LEFT);
			this.context.waitTicks(2);
			this.shoot("screen-tab-" + (tab + 1));
		}
		this.context.setScreen(() -> null);
		this.option(false, "doll");
	}

	/** Looking down shows the whole body, and in its hands what the player holds. */
	private void firstPerson() {
		this.stand(0, 0, 0, 50);
		this.run("item replace entity @p weapon.mainhand with minecraft:filled_map[minecraft:map_id=0]");
		this.view(CameraType.FIRST_PERSON, "first-person-map");
		this.run("clear @p");
		this.stand(0, 0, 0, 0);
		this.view(CameraType.FIRST_PERSON, "first-person");
		this.lookDown("first-person-down");
		this.run("item replace entity @p weapon.mainhand with minecraft:diamond_sword", "item replace entity @p weapon.offhand with minecraft:shield");
		this.stand(0, 0, 0, 0);
		this.view(CameraType.FIRST_PERSON, "first-person-sword");
		this.lookDown("first-person-sword-down");
		this.context.getInput().holdKey(options -> options.keyShift);
		this.lookDown("first-person-crouching");
		this.context.getInput().releaseKey(options -> options.keyShift);
		// Who still crouches climbs out at once.
		this.context.waitTicks(10);
		this.run("clear @p", "summon minecraft:minecart ~ ~ ~5 {Tags:[\"seat\"]}", "ride @p mount @e[tag=seat,limit=1]");
		this.lookDown("first-person-riding");
		this.run("ride @p dismount", "kill @e[tag=seat]");
		this.stand(23, 7, 180, 0);
		this.context.getInput().holdKey(options -> options.keySprint);
		this.context.getInput().holdKey(options -> options.keyUp);
		this.view(CameraType.FIRST_PERSON, "first-person-swimming");
		this.context.getInput().releaseKey(options -> options.keySprint);
		this.context.getInput().releaseKey(options -> options.keyUp);

		this.stand(0, 0, 0, 0);
		this.option("arms", "firstPerson");
		this.view(CameraType.FIRST_PERSON, "first-person-arms");
		this.option("body", "firstPerson");
	}

	/** Whoever glides sees no hands of their own, so the item stays where Minecraft shows it. The doll stays in its corner. */
	private void gliding() {
		this.option(true, "doll");
		this.run("item replace entity @p armor.chest with minecraft:elytra", "item replace entity @p weapon.mainhand with minecraft:firework_rocket");
		for (int pitch : new int[]{0, 50}) {
			this.stand(0, 0, 0, pitch);
			this.run("tp @p ~ ~60 ~ 0 " + pitch);
			this.context.waitTicks(10);
			this.context.getInput().holdKeyFor(options -> options.keyJump, 2);
			this.view(CameraType.FIRST_PERSON, "gliding-" + pitch);
			this.context.runOnClient(minecraft -> {
				if (!minecraft.player.isFallFlying() || FirstPerson.lowered() > 0) {
					throw new AssertionError("Nothing holds the item");
				}
			});
		}
		this.run("clear @p");
		this.option(false, "doll");
	}

	/** The wider the view, the sooner the avatar's hands come into it. */
	private void views() {
		this.run("item replace entity @p weapon.mainhand with minecraft:diamond_pickaxe");
		int usual = this.context.computeOnClient(minecraft -> minecraft.options.fov().get());
		for (int fov : new int[]{70, 110}) {
			this.context.runOnClient(minecraft -> minecraft.options.fov().set(fov));
			for (int edge : new int[]{70, 80, 100}) {
				this.stand(0, 0, 0, edge - fov / 2);
				this.view(CameraType.FIRST_PERSON, "view-%d-%d".formatted(fov, edge));
			}
		}
		this.context.runOnClient(minecraft -> minecraft.options.fov().set(usual));
		this.run("clear @p");
	}

	private void lookDown(String name) {
		this.context.runOnClient(minecraft -> minecraft.player.setXRot(70));
		this.view(CameraType.FIRST_PERSON, name);
	}

	/** The avatar's own way to stand and walk, and what an arm does in between. */
	private void animations() {
		this.option("own", "animations");
		this.run("item replace entity @p weapon.mainhand with minecraft:diamond_sword");
		for (String avatar : new String[]{this.name, this.other}) {
			this.wear(avatar);
			this.stand(0, 5, 180, 10);
			this.view(CameraType.THIRD_PERSON_FRONT, "own-standing-" + avatar);
			// Sideways, to see the steps.
			this.stand(-6, 2, -90, 10);
			this.context.getInput().holdKey(options -> options.keySprint);
			this.context.getInput().holdKey(options -> options.keyUp);
			this.context.waitTicks(20);
			this.context.runOnClient(minecraft -> minecraft.player.setYRot(-20));
			this.context.waitTicks(2);
			this.shoot("own-running-" + avatar);
			this.context.getInput().pressKey(options -> options.keyAttack);
			this.context.waitTicks(3);
			this.shoot("own-hitting-" + avatar);
			this.context.getInput().releaseKey(options -> options.keySprint);
			this.context.getInput().releaseKey(options -> options.keyUp);
		}
		this.wear(this.name);
		this.run("clear @p", "summon minecraft:zombie ~1.5 ~ ~4 {%s,Rotation:[180f,0f]}", "summon minecraft:pillager ~-1.5 ~ ~4 {%s,Rotation:[180f,0f]}");
		this.stand(0, 0, 0, 10);
		this.view(CameraType.FIRST_PERSON, "own-mobs");
		this.clear();
		this.option("game", "animations");
	}

	/** Minecraft and the avatar take the body over from each other without a jump. */
	private void takeover() {
		String id = this.context.computeOnClient(minecraft -> Sona.state().settings().avatar());
		float step = this.context.computeOnClient(minecraft -> {
			float most = 0;
			try (Character character = Character.wearing(id)) {
				ByteBuffer last = null;
				for (int frame = 0; frame < 120; frame++) {
					Set<Pose.Part> own = frame / 30 % 2 == 0 ? Set.of() : EnumSet.allOf(Pose.Part.class);
					character.appear(Pose.StandIn.MODEL);
					character.move(new Movement(4, Library.Posture.UPRIGHT, Library.Posture.UPRIGHT, false, false, 0));
					ByteBuffer now = character.pose(Pose.StandIn.MODEL, own, new Matrix4f()).vertices();
					for (int vertex = 0; last != null && vertex < now.capacity(); vertex += 32) {
						most = Math.max(most, new Vector3f(vertex, now).distance(new Vector3f(vertex, last)));
					}
					last = ByteBuffer.allocateDirect(now.capacity()).order(now.order()).put(now).flip();
					Sona.beginFrame(minecraft.gameRenderer.mainCamera(), 1 / 60F);
				}
			}
			return most;
		});
		// Without mixing both movements it would be half a block.
		if (step > 0.3F) {
			throw new AssertionError("The avatar jumps by %.2f blocks in one frame".formatted(step));
		}
	}

	/** Somebody who is shown twice in a frame looks elsewhere the second time, and the ears do not notice. */
	private void twice() {
		String id = this.context.computeOnClient(minecraft -> Sona.state().settings().avatar());
		this.context.runOnClient(minecraft -> {
			HumanoidModel<?> model = Pose.StandIn.MODEL;
			try (Character once = Character.wearing(id); Character twice = Character.wearing(id)) {
				for (int frame = 0; frame < 120; frame++) {
					model.head.yRot = 0.8F;
					ByteBuffer expected = once.pose(model, Set.of(), new Matrix4f()).vertices();
					model.head.yRot = 0.3F;
					twice.pose(model, Set.of(), new Matrix4f());
					model.head.yRot = 0.8F;
					ByteBuffer shown = twice.pose(model, Set.of(), new Matrix4f()).vertices();
					for (int vertex = 0; frame > 60 && vertex < shown.capacity(); vertex += 32) {
						float apart = new Vector3f(vertex, shown).distance(new Vector3f(vertex, expected));
						if (apart > 0.005F) {
							throw new AssertionError("Something shakes by %.3f blocks".formatted(apart));
						}
					}
					Sona.beginFrame(minecraft.gameRenderer.mainCamera(), frame % 3 / 100F);
				}
			} finally {
				model.resetPose();
			}
		});
	}

	/** What a voice chat would report. */
	private void speaking() {
		this.stand(0, 5, 180, 0);
		this.context.runOnClient(minecraft -> minecraft.options.setCameraType(CameraType.THIRD_PERSON_FRONT));
		this.run("attribute @p minecraft:camera_distance base set 1.5");
		short[] quiet = new short[960];
		short[] loud = new short[960];
		Arrays.fill(quiet, (short) 2000);
		Arrays.fill(loud, (short) 20000);
		for (int i = 0; i < 20; i++) {
			short[] samples = i < 15 ? quiet : loud;
			this.context.runOnClient(minecraft -> Voice.MINE.hear(samples));
			this.context.waitTick();
		}
		this.shoot("speaking");
		this.run("attribute @p minecraft:camera_distance base set 3");
		this.context.runOnClient(minecraft -> minecraft.options.setCameraType(CameraType.FIRST_PERSON));
	}

	/** Armour with a trim, dyed armour and blocks for the head, on both avatars and on a player who moves. */
	private void armour() {
		this.option(true, "armour");
		String diamond = armour("diamond", "\"minecraft:trim\":{pattern:\"minecraft:silence\",material:\"minecraft:gold\"}");
		String leather = armour("leather", "\"minecraft:dyed_color\":3847130");
		String iron = armour("iron", "");
		String head = "equipment:{head:{id:\"minecraft:%s\",count:1}}";
		this.stand(0, 0, 0, 10);
		this.run(mannequin(1.4, 4, 160, this.name, diamond), mannequin(0.5, 4, 160, this.other, diamond),
				mannequin(-0.5, 4, 120, this.name, leather), mannequin(-1.6, 4, 140, this.other, leather));
		this.closeUp("armour");
		this.clear();
		this.run(mannequin(1.4, 4, 160, this.name, head.formatted("carved_pumpkin")),
				mannequin(0.5, 4, 160, this.other, head.formatted("carved_pumpkin")),
				mannequin(-0.5, 4, 200, this.name, head.formatted("skeleton_skull")),
				mannequin(-1.6, 4, 200, this.other, head.formatted("dragon_head")));
		this.closeUp("head-items");
		this.clear();
		this.run("summon minecraft:minecart ~1.5 ~ ~4 {Tags:[\"seat\"]}",
				mannequin(1.5, 4, 180, this.other, diamond + ",Tags:[\"rider\"]"), "ride @e[tag=rider,limit=1] mount @e[tag=seat,limit=1]",
				mannequin(0.3, 4, 120, this.other, iron + ",pose:\"crouching\""), mannequin(-0.7, 4, 120, this.name, iron + ",pose:\"crouching\""),
				mannequin(-1.8, 4, 90, this.other, iron + ",pose:\"swimming\""));
		this.closeUp("armour-poses");
		this.clear();

		for (String piece : new String[]{"head helmet", "chest chestplate", "legs leggings", "feet boots"}) {
			String[] words = piece.split(" ");
			this.run("item replace entity @p armor.%s with minecraft:iron_%s".formatted(words[0], words[1]));
		}
		this.context.runOnClient(minecraft -> minecraft.options.setCameraType(CameraType.FIRST_PERSON));
		this.stand(0, 0, 0, 0);
		this.lookDown("armour-first-person-down");
		for (String avatar : new String[]{this.name, this.other}) {
			this.wear(avatar);
			this.stand(0, 8, 180, 20);
			this.context.getInput().holdKey(options -> options.keyUp);
			this.view(CameraType.THIRD_PERSON_FRONT, "armour-walking-" + avatar);
			this.context.getInput().releaseKey(options -> options.keyUp);
		}
		this.wear(this.name);
		this.run("clear @p");
		this.option(false, "armour");
	}

	private void wear(String name) {
		this.context.runOnClient(minecraft -> Sona.set(
				usable().stream().filter(avatar -> avatar.name().equals(name)).findFirst().orElseThrow().id(), "avatar"));
		this.context.waitTicks(5);
		this.context.waitFor(minecraft -> Sona.state().wearing().isReady(), PATIENCE);
	}

	/** A large picture from near. */
	private void closeUp(String name) {
		this.context.runOnClient(minecraft -> {
			minecraft.gui.toastManager().clear();
			minecraft.options.fov().set(45);
		});
		this.context.waitTicks(20);
		this.context.takeScreenshot(TestScreenshotOptions.of(name).withSize(1600, 900));
		this.context.runOnClient(minecraft -> minecraft.options.fov().set(70));
	}

	private static String armour(String material, String components) {
		String[][] pieces = {{"head", "helmet"}, {"chest", "chestplate"}, {"legs", "leggings"}, {"feet", "boots"}};
		return Arrays.stream(pieces).map(piece -> "%s:{id:\"minecraft:%s_%s\",count:1,components:{%s}}".formatted(
				piece[0], material, piece[1], components)).collect(Collectors.joining(",", "equipment:{", "}"));
	}

	private static String mannequin(double x, double z, int yaw, String name, String data) {
		return "summon minecraft:mannequin ~%s ~ ~%s {CustomName:\"%s\",Rotation:[%df,0f],%s}".formatted(x, z, name, yaw, data);
	}

	/** People copy Minecraft's pose. */
	private void people() {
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
		this.clear();
		String[] poses = {"crouching", "swimming", "fall_flying", "sleeping"};
		for (int i = 0; i < poses.length; i++) {
			this.run("summon minecraft:mannequin ~" + (3 - 2 * i) + " ~ ~4 {%s,Rotation:[120f,0f],pose:\"" + poses[i] + "\"}");
		}
		this.view(CameraType.FIRST_PERSON, "mannequins");
		this.clear();
	}

	/** Mobs without a human body, each next to one that looks as ever. */
	private void animals() {
		this.compare("animals", this.name, "cow", "cat");
		this.compare("animals-tall", this.other, "cow", "wolf");
		this.compare("animals-upright", this.name, "villager", "wandering_trader");
		this.compare("animals-upright-tall", this.other, "enderman", "pillager");
		this.compare("animals-other", this.other, "bat", "chicken", "pig");
		this.compare("animals-odd", this.name, "horse", "sheep", "spider");
		this.run("summon minecraft:wolf ~2 ~ ~4 {%s,Rotation:[120f,0f],Sitting:1b}",
				"data modify entity @e[type=minecraft:wolf,limit=1] Owner set from entity @p UUID",
				"summon minecraft:cow ~0.6 ~ ~4 {%s,Rotation:[120f,0f],Age:-24000}",
				"summon minecraft:cow ~-0.8 ~ ~4 {%s,Rotation:[110f,0f],Fire:200s}",
				"summon minecraft:sheep ~-2.3 ~ ~4 {%s,Rotation:[200f,0f]}");
		this.run("effect give @e[type=minecraft:sheep] minecraft:glowing 60");
		this.closeUp("animals-states");
		this.run("kill @e[type=minecraft:cow]");
		this.context.waitTicks(8);
		this.shoot("animals-dying");
		this.clear();

		this.run("item replace entity @p weapon.mainhand with minecraft:wheat",
				"summon minecraft:cow ~-8 ~ ~3 {CustomName:\"" + this.name + "\"}", "summon minecraft:cow ~-7 ~ ~1 {CustomName:\"" + this.other + "\"}");
		this.stand(1, -1, 60, 10);
		this.closeUp("animals-walking");
		this.run("clear @p");
		this.clear();
	}

	private void compare(String shot, String avatar, String... mobs) {
		this.stand(0, 0, 0, 10);
		for (int i = 0; i < mobs.length; i++) {
			double x = (mobs.length - 1) * 1.3 - 2.6 * i;
			this.run("summon minecraft:%s ~%s ~ ~5 {NoAI:1b,PersistenceRequired:1b,Rotation:[120f,0f]}".formatted(mobs[i], x + 0.7),
					"summon minecraft:%s ~%s ~ ~5 {CustomName:\"%s\",NoAI:1b,PersistenceRequired:1b,Rotation:[120f,0f]}".formatted(
							mobs[i], x - 0.6, avatar));
		}
		this.context.runOnClient(minecraft -> minecraft.options.setCameraType(CameraType.FIRST_PERSON));
		this.closeUp(shot);
		this.clear();
	}

	/** Removes all mobs with their remains. */
	private void clear() {
		this.run("tp @e[type=!minecraft:player,type=!minecraft:marker] ~ ~-200 ~", "kill @e[type=!minecraft:player,type=!minecraft:marker]");
		this.context.waitTicks(40);
	}

	private void option(Object value, String name) {
		this.context.runOnClient(minecraft -> Sona.set(value, "games", "minecraft", name));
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
		this.context.waitFor(minecraft -> Sona.state().wearing().isReady(), PATIENCE);
		this.run("item replace entity @p weapon.mainhand with minecraft:diamond_sword", "item replace entity @p armor.chest with minecraft:elytra");
		this.run("summon minecraft:cow ~2 ~ ~4 {CustomName:\"Prop\",NoAI:1b}");
		this.view(CameraType.THIRD_PERSON_FRONT, "prop");
		this.run("clear @p");
		this.hud(true);
		this.view(CameraType.FIRST_PERSON, "prop-first-person");
	}

	/** Armour must get along with a player who puts on an avatar with more or fewer bones. */
	private void otherSpine() {
		Path avatars = this.context.computeOnClient(minecraft -> Path.of(Sona.state().folder()));
		String pip = "dev.sona.pip";
		try (FileSystem from = FileSystems.newFileSystem(avatars.resolve("pip.sona")); Stream<Path> files = Files.walk(from.getPath("/"))) {
			Path folder = avatars.resolve("short");
			for (Path file : files.filter(Files::isRegularFile).toList()) {
				Path copy = folder.resolve(file.toString().substring(1));
				Files.createDirectories(copy.getParent());
				Files.copy(file, copy);
			}
			String manifest = Files.readString(folder.resolve("sona.json"));
			Files.writeString(folder.resolve("sona.json"),
					manifest.replace("\"" + pip + "\"", "\"test.short\"").replaceFirst("\\{", "{\"bones\": {\"chest\": \"\", \"upperChest\": \"\"},"));
		} catch (IOException error) {
			throw new UncheckedIOException(error);
		}
		this.context.waitFor(minecraft -> usable().stream().anyMatch(avatar -> avatar.id().equals("test.short")), PATIENCE);
		this.option(true, "armour");
		this.run("item replace entity @p armor.chest with minecraft:iron_chestplate", "item replace entity @p armor.legs with minecraft:iron_leggings");
		this.context.runOnClient(minecraft -> minecraft.options.setCameraType(CameraType.THIRD_PERSON_FRONT));
		for (String avatar : new String[]{"test.short", pip, "test.short", pip}) {
			this.context.runOnClient(minecraft -> Sona.set(avatar, "avatar"));
			this.context.waitFor(minecraft -> Sona.state().wearing().isReady(), PATIENCE);
			this.context.waitTicks(20);
		}
		this.view(CameraType.THIRD_PERSON_FRONT, "armour-after-switching");
		this.run("clear @p");
		this.option(false, "armour");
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
