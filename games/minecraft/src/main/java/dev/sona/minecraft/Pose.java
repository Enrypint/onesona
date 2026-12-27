package dev.sona.minecraft;

import dev.sona.Library;
import java.nio.ByteBuffer;
import java.util.Map;
import java.util.Set;
import java.util.WeakHashMap;
import java.util.function.Function;
import net.minecraft.client.model.EntityModel;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.model.geom.PartPose;
import net.minecraft.client.model.geom.builders.CubeDeformation;
import net.minecraft.client.model.geom.builders.LayerDefinition;
import net.minecraft.client.model.monster.enderman.EndermanModel;
import net.minecraft.client.model.player.PlayerModel;
import org.joml.Matrix3f;
import org.joml.Matrix4f;
import org.joml.Vector3f;

/**
 * Translates Minecraft's box models into the engine's bones.
 *
 * <p>Rig space is measured in blocks from the soles, with the axes of Minecraft's models: X to the character's left,
 * Y down and Z to the back.
 */
public final class Pose {
	/** Positions in the engine's list of bones. */
	static final int HIPS = 0;
	private static final int SPINE = 1;
	static final int NECK = 4;
	static final int HEAD = 5;
	static final int LEFT_UPPER_LEG = 9;
	static final int RIGHT_UPPER_LEG = 13;
	static final int LEFT_UPPER_ARM = 18;
	static final int LEFT_HAND = 20;
	static final int RIGHT_UPPER_ARM = 22;
	static final int RIGHT_HAND = 24;
	/** Everything before the fingers. */
	static final int LIMBS = 25;

	/** What Minecraft and an avatar take over from each other. */
	enum Part {
		BODY(HIPS, SPINE, LEFT_UPPER_LEG, RIGHT_UPPER_LEG),
		LEFT_ARM(LEFT_UPPER_ARM),
		RIGHT_ARM(RIGHT_UPPER_ARM);

		private final int[] bones;

		Part(int... bones) {
			this.bones = bones;
		}
	}

	/** Turns the axes of rig space into those of the world, and back. */
	static final Matrix4f AXES = new Matrix4f().scaling(1, -1, -1);
	/** Distance from the origin of a model down to its soles, as in `LivingEntityRenderer.submit`. */
	private static final float SOLES = 1.501F;

	/** Avatars are rounder than boxes, so their arms hang this much farther out. In radians. */
	private static final float SPREAD = 0.2F;

	private static final Map<HumanoidModel<?>, Integer> RIGS = new WeakHashMap<>();

	/** Lends its skeleton to those who have no human body. */
	static final class StandIn {
		static final HumanoidModel<?> MODEL =
				new HumanoidModel<>(LayerDefinition.create(HumanoidModel.createMesh(CubeDeformation.NONE, 0), 64, 64).bakeRoot());
	}

	private Pose() {
	}

	/** Whether an avatar can copy the model. The limbs of an enderman are too long for that. */
	static boolean isHuman(EntityModel<?> model) {
		return model instanceof HumanoidModel && !(model instanceof EndermanModel);
	}

	/** Adults, children and tall mobs stand differently, so every model brings its own rig. */
	static int rig(HumanoidModel<?> model) {
		return RIGS.computeIfAbsent(model, resting -> {
			Matrix4f[] rest = bones(resting, ModelPart::getInitialPose);
			rest[LEFT_UPPER_ARM].rotateZ(SPREAD);
			rest[RIGHT_UPPER_ARM].rotateZ(-SPREAD);
			return Sona.engine().rig(new Matrix3f(AXES), 1, false, rest);
		});
	}

	/** Leaves out the parts that the avatar moves by itself. */
	static Matrix4f[] of(HumanoidModel<?> model, Set<Part> own) {
		Matrix4f[] bones = bones(model, ModelPart::storePose);
		for (Part part : own) {
			for (int bone : part.bones) {
				bones[bone] = null;
			}
		}
		return bones;
	}

	/** Nothing but a head that looks this many degrees aside and down. */
	static Matrix4f[] look(float aside, float down) {
		Matrix4f[] bones = new Matrix4f[Library.BONES];
		bones[HEAD] = new Matrix4f().translation(0, -SOLES, 0).rotateY((float) Math.toRadians(aside)).rotateX((float) Math.toRadians(down));
		return bones;
	}

	/** Moves from rig space into the space of `model`. `size` scales the avatar about its soles. */
	static Matrix4f toModel(HumanoidModel<?> model, float size) {
		return new Matrix4f().translation(0, SOLES, 0).scale(size / scale(model));
	}

	/**
	 * Moves from rig space into the space of any other model. `size` is that of the avatar in the world.
	 *
	 * @param local from the space of the model to the entity's position
	 */
	static Matrix4f toModel(Matrix4f local, float size) {
		Vector3f soles = local.invert(new Matrix4f()).transformPosition(new Vector3f());
		return new Matrix4f().translation(soles).scale(size / (float) Math.cbrt(Math.abs(local.determinant3x3())));
	}

	/** Where `part` holds or carries something, in the space of the model. */
	static Matrix4f place(ModelPart part) {
		return place(part.storePose());
	}

	/** How far down the hips are, in the space of the model. */
	static float hips(HumanoidModel<?> model) {
		return (model.leftLeg.y + model.rightLeg.y) / 32;
	}

	/** From the soles to the highest vertex, and to the lowest one if something hangs below them. */
	static float height(Library.Frame frame) {
		ByteBuffer vertices = frame.vertices();
		float top = 0;
		float bottom = 0;
		for (int vertex = 0; vertex < frame.vertexCount(); vertex++) {
			float down = vertices.getFloat(vertex * 32 + 4);
			top = Math.min(top, down);
			bottom = Math.max(bottom, down);
		}
		return bottom - top;
	}

	/** Compares two heights that are measured down from the origin of a model. */
	static float heightRatio(float avatar, float model) {
		return (SOLES - avatar) / (SOLES - model);
	}

	private static Matrix4f[] bones(HumanoidModel<?> model, Function<ModelPart, PartPose> pose) {
		Matrix4f root = new Matrix4f().scaling(scale(model)).translate(0, -SOLES, 0).mul(place(pose.apply(model.root())));
		Matrix4f[] bones = new Matrix4f[Library.BONES];
		bones[SPINE] = root.mul(place(pose.apply(model.body)), new Matrix4f());
		bones[HEAD] = root.mul(place(pose.apply(model.head)), new Matrix4f());
		bones[LEFT_UPPER_ARM] = root.mul(place(pose.apply(model.leftArm)), new Matrix4f());
		bones[RIGHT_UPPER_ARM] = root.mul(place(pose.apply(model.rightArm)), new Matrix4f());
		bones[LEFT_UPPER_LEG] = root.mul(place(pose.apply(model.leftLeg)), new Matrix4f());
		bones[RIGHT_UPPER_LEG] = root.mul(place(pose.apply(model.rightLeg)), new Matrix4f());
		Vector3f left = bones[LEFT_UPPER_LEG].getTranslation(new Vector3f());
		Vector3f right = bones[RIGHT_UPPER_LEG].getTranslation(new Vector3f());
		bones[HIPS] = new Matrix4f(root).setTranslation(left.add(right).div(2));
		return bones;
	}

	private static Matrix4f place(PartPose pose) {
		return new Matrix4f()
				.translation(pose.x() / 16, pose.y() / 16, pose.z() / 16)
				.rotateZYX(pose.zRot(), pose.yRot(), pose.xRot())
				.scale(pose.xScale(), pose.yScale(), pose.zScale());
	}

	/** Players are drawn a little smaller than their model, see `AvatarRenderer.scale`. */
	private static float scale(HumanoidModel<?> model) {
		return model instanceof PlayerModel ? 0.9375F : 1;
	}
}
