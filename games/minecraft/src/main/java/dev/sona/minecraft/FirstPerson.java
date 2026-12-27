package dev.sona.minecraft;

import com.mojang.blaze3d.vertex.PoseStack;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.entity.state.HumanoidRenderState;
import net.minecraft.client.renderer.entity.state.LivingEntityRenderState;
import net.minecraft.core.component.DataComponents;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.item.ItemStack;
import org.joml.Matrix4f;
import org.joml.Vector3f;

/**
 * The player's own body as they see it: all of the avatar but the head.
 *
 * <p>Looking ahead, held items stay where Minecraft shows them, because nobody sees their own hands there. Looking down, the
 * avatar's hands hold them.
 */
public final class FirstPerson {
	/** The neck and the eyes of Minecraft's player above the soles, in the space of a model. */
	private static final float NECK = 1.501F;
	private static final float EYES = 1.728F;
	/** How far the body stands behind the camera, so that the chest and not the open neck is in view. */
	private static final float BACK = 0.17F;
	/** Degrees that the body may be turned away from the view. Minecraft lets it lag much farther behind. */
	private static final float TURN = 20;
	/** Degrees below the horizon that the lower edge of the view reaches when the hands come into it, and when they leave it again. */
	private static final float DOWN = 75;
	private static final float UP = 67;
	/** Seconds that an item takes from one place to the other. */
	private static final float MOVE = 0.15F;

	/** 0 while items are where Minecraft shows them, and 1 while the avatar's hands hold them. */
	private static float lowered;
	private static long updated;

	private FirstPerson() {
	}

	/** Whether the player sees the body of `entity`, through whose eyes the camera looks. */
	public static boolean showsBody(Entity entity) {
		return entity == Minecraft.getInstance().player && !entity.isSpectator() && isOn();
	}

	private static boolean isOn() {
		if (!Sona.running() || Sona.state().options().firstPerson() != State.FirstPerson.BODY) {
			return false;
		}
		State.Wearing wearing = Sona.state().wearing();
		return wearing != null && wearing.status().equals("ready");
	}

	/** Prepares the state of the player's body for a frame that the camera sees from inside. */
	public static void enter(LivingEntityRenderState state) {
		Avatars.Worn worn = Avatars.worn(state);
		if (worn == null) {
			return;
		}
		state.nameTag = null;
		state.outlineColor = 0;
		state.displayFireAnimation = false;

		LocalPlayer player = Minecraft.getInstance().player;
		if (!player.isPassenger()) {
			float turn = Math.clamp(state.yRot, -TURN, TURN);
			state.bodyRot += state.yRot - turn;
			state.yRot = turn;
		}
		worn.enter(state.bodyRot);
		boolean inView = player.isUsingItem() || isMap(player.getMainHandItem()) || isMap(player.getOffhandItem());
		float edge = state.xRot + Minecraft.getInstance().options.fov().get() / 2F;
		boolean down = !inView && !lies(state) && edge > (lowered > 0 ? UP : DOWN);
		long now = System.nanoTime();
		float step = Math.min((now - updated) / 1e9F, 0.1F) / MOVE;
		updated = now;
		lowered = Math.clamp(lowered + (down ? step : -step), 0, 1);
	}

	/**
	 * Puts the eyes of an avatar to the camera and its soles on the ground.
	 *
	 * @param place  from rig space to the space of the model
	 * @param height of the avatar's neck, compared to the model's
	 * @param eyes   how far they are above the neck
	 */
	static void align(Matrix4f place, float height, Vector3f neckInRig, float eyes, PoseStack poses) {
		float above = eyes / height * place.getScale(new Vector3f()).y;
		float size = EYES / (NECK + above);
		place.scale(size / height);
		Matrix4f toCamera = poses.last().pose();
		Vector3f target = toCamera.invert(new Matrix4f()).transformPosition(new Vector3f());
		// Whoever lies does not stand behind the camera.
		float upright = Math.max(0, toCamera.transformDirection(new Vector3f(0, -1, 0)).normalize().y);
		target.add(0, above * size, BACK * upright);
		place.translateLocal(target.sub(place.transformPosition(neckInRig, new Vector3f())));
	}

	/** Who swims or glides has nothing below the camera but the ground, and no hands there either. */
	private static boolean lies(LivingEntityRenderState state) {
		return state.isAutoSpinAttack || state instanceof HumanoidRenderState human && (human.isFallFlying || human.swimAmount > 0);
	}

	/** Whether the avatar's own hands hold the items at the moment. They grow there while Minecraft lowers its own. */
	static boolean handsHoldItems() {
		return isOn() && lowered > 0;
	}

	/** Whether Minecraft should leave out a hand with this item, because the body has its own. */
	public static boolean hidesHand(ItemStack item) {
		return isOn() && Avatars.me().bone(Pose.HEAD) != null && (item.isEmpty() || lowered == 1);
	}

	/** How far down Minecraft holds an item, from 0 to 1. */
	public static float lowered() {
		return isOn() ? lowered : 0;
	}

	/** Maps are read where Minecraft shows them. */
	private static boolean isMap(ItemStack item) {
		return item.has(DataComponents.MAP_ID);
	}
}
