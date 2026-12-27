package dev.sona.minecraft;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.function.Function;
import java.util.stream.IntStream;
import java.util.stream.Stream;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.model.geom.ModelPart;
import org.joml.Matrix3f;
import org.joml.Matrix4f;
import org.joml.Vector3f;
import org.jspecify.annotations.Nullable;

/** A box of Minecraft's body that bends along the bones of an avatar. */
enum Limb {
	TRUNK(model -> model.body, 0, 4, 12),
	LEFT_ARM(model -> model.leftArm, 1, 2, 9, Pose.LEFT_UPPER_ARM, Pose.LEFT_UPPER_ARM + 1, Pose.LEFT_HAND),
	RIGHT_ARM(model -> model.rightArm, -1, 2, 9, Pose.RIGHT_UPPER_ARM, Pose.RIGHT_UPPER_ARM + 1, Pose.RIGHT_HAND),
	LEFT_LEG(model -> model.leftLeg, 0, 2, 12, Pose.LEFT_UPPER_LEG, Pose.LEFT_UPPER_LEG + 1, Pose.LEFT_UPPER_LEG + 2),
	RIGHT_LEG(model -> model.rightLeg, 0, 2, 12, Pose.RIGHT_UPPER_LEG, Pose.RIGHT_UPPER_LEG + 1, Pose.RIGHT_UPPER_LEG + 2);

	/** Half the depth of every box, in pixels. */
	static final float DEPTH = 2;

	final Function<HumanoidModel<?>, ModelPart> part;
	/** The middle and half the width of the box, and how far down it the last joint is, in pixels. */
	final float middle;
	final float width;
	final float length;
	private final int[] bones;

	Limb(Function<HumanoidModel<?>, ModelPart> part, float middle, float width, float length, int... bones) {
		this.part = part;
		this.middle = middle;
		this.width = width;
		this.length = length;
		this.bones = bones;
	}

	boolean isLeg() {
		return this == LEFT_LEG || this == RIGHT_LEG;
	}

	boolean isLeft() {
		return this == LEFT_ARM || this == LEFT_LEG;
	}

	/** Returns null when the avatar lacks one of the bones. */
	@Nullable Row row(Character character) {
		if (this != TRUNK) {
			List<Matrix4f> joints = IntStream.of(this.bones).mapToObj(character::bone).toList();
			return joints.contains(null) ? null : new Row(joints, joints);
		}
		List<Matrix4f> legs = Stream.of(Pose.LEFT_UPPER_LEG, Pose.RIGHT_UPPER_LEG).map(character::bone).toList();
		Matrix4f hips = character.bone(Pose.HIPS);
		if (hips == null || legs.contains(null)) {
			return null;
		}
		// From the neck down through what the avatar has of a spine to where the legs begin.
		List<Matrix4f> joints = new ArrayList<>(IntStream.iterate(Pose.NECK, bone -> bone >= Pose.HIPS, bone -> bone - 1)
				.mapToObj(character::bone).filter(Objects::nonNull).toList());
		Vector3f crotch = legs.get(0).getTranslation(new Vector3f()).add(legs.get(1).getTranslation(new Vector3f())).div(2);
		joints.add(new Matrix4f(hips).setTranslation(crotch));
		// A bone of the spine turns what is above it.
		return new Row(joints, joints.subList(1, joints.size()));
	}

	/** Joints in rig space, from the top down, with the way that every step between them faces: to the left, along and to the back. */
	static final class Row {
		final List<Vector3f> joints = new ArrayList<>();
		final List<Matrix3f> turns = new ArrayList<>();
		private final List<Matrix4f> turned;
		private float length;

		/** `turned` has a matrix for every step, which says where its front is. */
		private Row(List<Matrix4f> joints, List<Matrix4f> turned) {
			this.turned = turned;
			this.joints.add(joints.getFirst().getTranslation(new Vector3f()));
			for (int step = 0; step < joints.size() - 1; step++) {
				this.add(joints.get(step + 1).getTranslation(new Vector3f()), turned.get(step));
			}
		}

		/** Adds the way from the ankle to the sole. */
		void addFoot(float height) {
			Matrix4f ankle = this.turned.getLast();
			this.add(ankle.transformPosition(new Vector3f(0, height, 0)), ankle);
		}

		private void add(Vector3f joint, Matrix4f turned) {
			Vector3f along = joint.sub(this.joints.getLast(), new Vector3f());
			this.length += along.length();
			if (along.length() < 1e-4F) {
				turned.getColumn(1, along);
			}
			along.normalize();
			Vector3f back = turned.getColumn(2, new Vector3f());
			back.sub(along.mul(along.dot(back), new Vector3f())).normalize();
			this.turns.add(new Matrix3f(along.cross(back, new Vector3f()), along, back));
			this.joints.add(joint);
		}

		float length() {
			return this.length;
		}

		float length(int step) {
			return this.joints.get(step).distance(this.joints.get(step + 1));
		}

		int steps() {
			return this.turns.size();
		}

		/** Where a point is, seen from the beginning of a step. */
		Vector3f seen(int step, Vector3f point) {
			return this.turns.get(step).transformTranspose(point.sub(this.joints.get(step), new Vector3f()));
		}
	}
}
