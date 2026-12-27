package dev.sona.minecraft;

import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.blaze3d.vertex.VertexConsumer;
import dev.sona.minecraft.Limb.Row;
import dev.sona.minecraft.Shape.Girth;
import dev.sona.minecraft.Shape.Skull;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.WeakHashMap;
import net.fabricmc.fabric.api.client.rendering.v1.SubmitRenderPhases;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.model.Model;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.model.geom.PartPose;
import net.minecraft.client.renderer.OrderedSubmitNodeCollector;
import net.minecraft.client.renderer.feature.CustomFeatureRenderer;
import net.minecraft.client.renderer.rendertype.RenderType;
import net.minecraft.client.renderer.rendertype.RenderTypes;
import net.minecraft.client.renderer.texture.OverlayTexture;
import net.minecraft.client.renderer.texture.UvMapping;
import net.minecraft.util.LightCoordsUtil;
import org.joml.Matrix3f;
import org.joml.Matrix4f;
import org.joml.Vector3f;
import org.joml.Vector3fc;
import org.jspecify.annotations.Nullable;

/**
 * A piece of armour on an avatar. Its boxes keep their textures, but they bend along the arms, the legs and the trunk and become as
 * wide as these are. For Minecraft it is a model like any other, so dyes, trims and enchantments work.
 */
public final class Armour extends Model<Object> {
	/** The boxes of Minecraft's armour, by their part. */
	private static final Map<ModelPart, List<Face>> FACES = new WeakHashMap<>();

	/** Positions are in pixels from the joint of the part, or in the space of the model once they are on the avatar. */
	private record Corner(Vector3f place, float u, float v) {
		private Corner lerp(Corner other, float share) {
			return new Corner(this.place.lerp(other.place, share, new Vector3f()),
					Math.fma(other.u - this.u, share, this.u), Math.fma(other.v - this.v, share, this.v));
		}
	}

	private record Face(List<Corner> corners, Vector3f normal) {
	}

	/** What is around the bones at one height of a box. The vectors reach from the middle to the outside. */
	private record Ring(float y, Vector3f middle, Vector3f side, Vector3f front, Vector3f back) {
		private static Ring of(float y, Vector3f middle, Matrix3f turn, Girth girth, float unit) {
			return new Ring(y, middle, turn.getColumn(0, new Vector3f()).mul(girth.side() * unit),
					turn.getColumn(2, new Vector3f()).mul(-girth.front() * unit), turn.getColumn(2, new Vector3f()).mul(girth.back() * unit));
		}

		private Ring lerp(Ring other, float share) {
			return new Ring(Math.fma(other.y - this.y, share, this.y), this.middle.lerp(other.middle, share, new Vector3f()),
					this.side.lerp(other.side, share, new Vector3f()), this.front.lerp(other.front, share, new Vector3f()),
					this.back.lerp(other.back, share, new Vector3f()));
		}
	}

	/** Puts a box of Minecraft around a part of an avatar. `width` and `depth` are half of the box, and `pixel` is the thickness of armour. */
	private record Fit(List<Ring> rings, float middle, float width, float depth, float pixel) {
		private Face put(Face face, Matrix4f place) {
			Vector3f normal = new Vector3f();
			List<Corner> corners = face.corners.stream()
					.map(corner -> new Corner(place.transformPosition(this.put(corner.place, face.normal, normal)), corner.u, corner.v)).toList();
			return new Face(corners, place.transformDirection(normal).normalize());
		}

		private Vector3f put(Vector3f corner, Vector3fc normal, Vector3f turnedNormal) {
			int below = 1;
			while (below < this.rings.size() - 1 && this.rings.get(below).y < corner.y) {
				below++;
			}
			Ring first = this.rings.get(below - 1);
			Ring last = this.rings.get(below);
			Ring ring = first.lerp(last, Math.clamp((corner.y - first.y) / (last.y - first.y), 0, 1));
			Vector3f along = last.middle.sub(first.middle, new Vector3f()).normalize();
			Vector3f side = ring.side.normalize(new Vector3f());
			Vector3f back = ring.back.normalize(new Vector3f());
			turnedNormal.set(0).fma(normal.x(), side).fma(normal.y(), along).fma(normal.z(), back);

			// What is outside of the box of the body is armour, and as thick as ever.
			float x = Math.clamp(corner.x - this.middle, -this.width, this.width);
			float y = Math.clamp(corner.y, this.rings.getFirst().y, this.rings.getLast().y);
			float z = Math.clamp(corner.z, -this.depth, this.depth);
			return new Vector3f(ring.middle)
					.fma(x / this.width, ring.side).fma((corner.x - this.middle - x) * this.pixel, side)
					.fma((corner.y - y) * this.pixel, along)
					.fma(Math.abs(z) / this.depth, z < 0 ? ring.front : ring.back).fma((corner.z - z) * this.pixel, back);
		}
	}

	private final List<Face> faces = new ArrayList<>();

	private Armour() {
		super(new ModelPart(List.of(), Map.of()), RenderTypes::entityCutout);
	}

	/** Fits a piece of armour to the avatar as it is posed at the moment. */
	public static Armour fit(Avatars.Worn worn, HumanoidModel<?> piece) {
		Armour armour = new Armour();
		Character character = worn.character;
		Shape shape = character.shape(worn.frame);
		Row trunk = shape == null ? null : Limb.TRUNK.row(character);
		for (Limb limb : Limb.values()) {
			List<Face> faces = faces(limb.part.apply(piece));
			Row row = faces.isEmpty() || trunk == null ? null : limb.row(character);
			if (row != null) {
				float pixel = trunk.length() / Limb.TRUNK.length;
				armour.put(faces, new Fit(rings(limb, row, shape), limb.middle, limb.width, Limb.DEPTH, pixel), worn.place);
			}
		}
		List<Face> helmet = faces(piece.head);
		Skull skull = helmet.isEmpty() || worn.fromInside() ? null : character.skull(worn.frame);
		if (skull != null) {
			Matrix4f neck = character.bone(Pose.HEAD);
			Matrix3f turn = neck.get3x3(new Matrix3f());
			Vector3f joint = neck.getTranslation(new Vector3f());
			Vector3f top = neck.transformPosition(new Vector3f(0, -skull.top(), 0));
			List<Ring> rings = List.of(Ring.of(-8, top, turn, skull.girth(), 1), Ring.of(0, joint, turn, skull.girth(), 1));
			armour.put(helmet, new Fit(rings, 0, 4, 4, skull.top() / 8), worn.place);
		}
		return armour;
	}

	private void put(List<Face> faces, Fit fit, Matrix4f place) {
		faces.stream().map(face -> fit.put(face, place)).forEach(this.faces::add);
	}

	private static List<Ring> rings(Limb limb, Row row, Shape shape) {
		List<Girth> girths = shape.girths(limb);
		float bones = row.length();
		if (limb.isLeg()) {
			row.addFoot(shape.ankle() * bones);
		}
		List<Ring> rings = new ArrayList<>();
		float y = 0;
		for (int step = 0; step < row.steps(); step++) {
			Vector3f from = row.joints.get(step);
			Vector3f to = row.joints.get(step + 1);
			float length = row.length(step) / row.length() * limb.length;
			Matrix3f turn = row.turns.get(step);
			for (float share : step == 0 ? new float[]{0, 0.75F} : step == row.steps() - 1 ? new float[]{0.25F, 1} : new float[]{0.25F, 0.75F}) {
				rings.add(Ring.of(y + share * length, from.lerp(to, share, new Vector3f()), turn, girths.get(step), bones));
			}
			y += length;
		}
		return rings;
	}

	private static List<Face> faces(ModelPart part) {
		return FACES.computeIfAbsent(part, Armour::cut);
	}

	/** Cuts the sides of the boxes into strips of one pixel, so that they can bend. */
	private static List<Face> cut(ModelPart part) {
		List<Face> faces = new ArrayList<>();
		PartPose pose = part.storePose();
		part.loadPose(PartPose.ZERO);
		part.visit(new PoseStack(), (place, path, index, cube) -> {
			for (ModelPart.Polygon polygon : cube.polygons) {
				List<Corner> corners = Arrays.stream(polygon.vertices()).map(vertex -> new Corner(
						place.pose().transformPosition(vertex.worldX(), vertex.worldY(), vertex.worldZ(), new Vector3f()).mul(16),
						vertex.u(), vertex.v())).toList();
				Vector3f normal = place.transformNormal(polygon.normal(), new Vector3f());
				int strips = Math.max(1, (int) Math.ceil(Math.abs(corners.get(0).place.y - corners.get(3).place.y) - 1e-3));
				for (int strip = 0; strip < strips; strip++) {
					float from = strip / (float) strips;
					float to = (strip + 1) / (float) strips;
					faces.add(new Face(List.of(corners.get(0).lerp(corners.get(3), from), corners.get(1).lerp(corners.get(2), from),
							corners.get(1).lerp(corners.get(2), to), corners.get(0).lerp(corners.get(3), to)), normal));
				}
			}
		});
		part.loadPose(pose);
		return faces;
	}

	/** Takes the place of `submitModel`, which could only draw boxes. */
	public void submit(
			OrderedSubmitNodeCollector out, PoseStack poses, RenderType type, int light, int overlay, int color, @Nullable UvMapping uv, int outline
	) {
		out.submitCustom(SubmitRenderPhases.SOLID, new CustomFeatureRenderer.Submit(poses.last().copy(), type,
				(pose, buffer) -> this.draw(pose, uv == null ? buffer : uv.wrap(buffer), light, overlay, color)));
		if (outline != 0) {
			type.outline().ifPresent(silhouette -> out.submitCustom(SubmitRenderPhases.OUTLINE, new CustomFeatureRenderer.Submit(
					poses.last().copy(), silhouette, (pose, buffer) -> this.draw(
							pose, uv == null ? buffer : uv.wrap(buffer), LightCoordsUtil.FULL_BRIGHT, OverlayTexture.NO_OVERLAY, outline))));
		}
	}

	private void draw(PoseStack.Pose pose, VertexConsumer buffer, int light, int overlay, int color) {
		Vector3f place = new Vector3f();
		Vector3f normal = new Vector3f();
		for (Face face : this.faces) {
			pose.transformNormal(face.normal, normal);
			for (Corner corner : face.corners) {
				pose.pose().transformPosition(corner.place, place);
				buffer.addVertex(place.x, place.y, place.z, color, corner.u, corner.v, overlay, light, normal.x, normal.y, normal.z);
			}
		}
	}
}
