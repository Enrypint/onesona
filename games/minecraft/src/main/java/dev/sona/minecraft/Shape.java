package dev.sona.minecraft;

import dev.sona.Library;
import dev.sona.minecraft.Limb.Row;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.EnumMap;
import java.util.List;
import java.util.Map;
import java.util.function.IntPredicate;
import java.util.function.Predicate;
import java.util.function.ToDoubleFunction;
import java.util.stream.IntStream;
import org.joml.Matrix4f;
import org.joml.Vector3f;
import org.jspecify.annotations.Nullable;

/**
 * How wide an avatar is where Minecraft puts armour and pumpkins. The engine only tells about bones, so this looks at the vertices
 * around them.
 */
final class Shape {
	/** So many vertices have to fit. The rest sticks out, like tufts of fur. */
	private static final double MOST = 0.98;
	/** How far from its bones something still belongs to a limb or to its foot, compared to the length of the limb. */
	private static final float REACH = 0.45F;
	private static final float FOOT_REACH = 1;
	/** This close to its first joint, a limb is as wide as what it hangs on. Compared to the way to the next joint. */
	private static final float MARGIN = 0.25F;
	/** The steps of the trunk are short, and what is wide at their ends counts for both. Compared to the length of the trunk. */
	private static final float OVERLAP = 0.1F;
	/** Nobody is much deeper than wide. What is behind that is a tail. */
	private static final float DEEPEST = 1.2F;
	/** Nothing is so thin that its direction gets lost. In blocks. */
	private static final float LEAST = 0.01F;

	/** How far something reaches to both sides, to the front and to the back. */
	record Girth(float side, float front, float back) {
		private static Girth around(List<Vector3f> points, float unit) {
			float side = most(points, point -> Math.abs(point.x));
			float front = most(points, point -> -point.z);
			float back = Math.min(most(points, point -> point.z), DEEPEST * Math.max(side, front));
			return new Girth(side / unit, front / unit, back / unit);
		}
	}

	/** The skull without ears and snout, above the joint of the neck, and how far the snout reaches. */
	record Skull(Girth girth, float top, float snout) {
	}

	private final long model;
	private final int look;
	private final Map<Limb, List<Girth>> girths = new EnumMap<>(Limb.class);
	private float ankle;
	/** Compared to how high the eyes are. */
	private @Nullable Skull skull;

	/** Measures the avatar, which has to stand still. */
	Shape(Character character, Library.Frame frame) {
		this.model = frame.model();
		this.look = frame.look();
		List<Vector3f> body = vertices(character, frame, views -> (views & Painter.HEADLESS) != 0 && (views & Painter.ARMS) == 0);
		List<Vector3f> arms = vertices(character, frame, views -> (views & Painter.ARMS) != 0);
		List<Vector3f> head = vertices(character, frame, views -> (views & Painter.HEADLESS) == 0);
		Matrix4f hips = character.bone(Pose.HIPS);
		Matrix4f toHips = hips == null ? new Matrix4f() : hips.invert(new Matrix4f());
		for (Limb limb : Limb.values()) {
			Row row = limb.row(character);
			if (row != null) {
				// The other arm or leg is not far away.
				List<Vector3f> cloud = limb == Limb.TRUNK ? body : (limb.isLeg() ? body : arms).stream()
						.filter(point -> toHips.transformPosition(point, new Vector3f()).x > 0 == limb.isLeft()).toList();
				this.girths.put(limb, this.measure(limb, row, cloud));
			}
		}
		Matrix4f neck = character.bone(Pose.HEAD);
		Vector3f eyes = character.eyes();
		if (neck != null && eyes != null && eyes.y < 0) {
			Matrix4f toHead = neck.invert(new Matrix4f());
			List<Vector3f> seen = head.stream().map(point -> toHead.transformPosition(point, new Vector3f())).toList();
			// Ears and hats are above the height of the eyes, and a snout is in front of them.
			Girth girth = Girth.around(seen.stream().filter(point -> Math.abs(point.y - eyes.y) < -0.3F * eyes.y).toList(), 1);
			float top = most(seen.stream().filter(point -> Math.abs(point.x) < 0.3F * girth.side).toList(), point -> -point.y);
			this.skull = new Skull(new Girth(girth.side / -eyes.y, eyes.z / eyes.y, girth.back / -eyes.y),
					top / -eyes.y, most(seen, point -> -point.z) / -eyes.y);
		}
	}

	private List<Girth> measure(Limb limb, Row row, List<Vector3f> cloud) {
		float length = row.length();
		List<Girth> girths = new ArrayList<>();
		for (int step = 0; step < row.steps(); step++) {
			float overlap = limb == Limb.TRUNK ? OVERLAP * length : 0;
			float begin = step > 0 || limb == Limb.TRUNK ? -overlap : MARGIN * row.length(step);
			float end = row.length(step) + overlap;
			girths.add(Girth.around(near(row, step, cloud, REACH * length, point -> point.y > begin && point.y < end), length));
		}
		if (limb.isLeg()) {
			int shin = row.steps() - 1;
			float below = row.length(shin);
			List<Vector3f> foot = near(row, shin, cloud, FOOT_REACH * length, point -> point.y > below);
			this.ankle = Math.max(LEAST, most(foot, point -> point.y) - below) / length;
			girths.add(Girth.around(foot, length));
		}
		return girths;
	}

	/** The points around a step of a limb, seen from there. */
	private static List<Vector3f> near(Row row, int step, List<Vector3f> cloud, float reach, Predicate<Vector3f> where) {
		return cloud.stream().map(point -> row.seen(step, point)).filter(where)
				.filter(point -> Math.hypot(point.x, point.z) < reach).toList();
	}

	private static List<Vector3f> vertices(Character character, Library.Frame frame, IntPredicate views) {
		ByteBuffer vertices = frame.vertices();
		ByteBuffer indices = character.model().indices();
		return IntStream.range(0, frame.drawCount()).mapToObj(frame::draw).filter(draw -> views.test(draw.views()))
				.flatMapToInt(draw -> IntStream.range(draw.firstIndex(), draw.firstIndex() + draw.indexCount()))
				.map(index -> indices.getInt(index * 4)).distinct().mapToObj(vertex -> new Vector3f(vertex * 32, vertices)).toList();
	}

	private static float most(List<Vector3f> points, ToDoubleFunction<Vector3f> measure) {
		double[] sorted = points.stream().mapToDouble(measure).sorted().toArray();
		return sorted.length == 0 ? LEAST : (float) Math.max(LEAST, sorted[(int) (MOST * (sorted.length - 1))]);
	}

	/** One per step of the limb's row, and one for the foot, compared to the length of its bones. */
	List<Girth> girths(Limb limb) {
		return this.girths.get(limb);
	}

	/** How high the ankles are, compared to the bones above them. */
	float ankle() {
		return this.ankle;
	}

	/** Null when the avatar has no head. `eyes` is the way there from the neck. */
	@Nullable Skull skull(Vector3f eyes) {
		if (this.skull == null) {
			return null;
		}
		float height = -eyes.y;
		Girth girth = this.skull.girth;
		return new Skull(new Girth(girth.side * height, girth.front * height, girth.back * height),
				this.skull.top * height, this.skull.snout * height);
	}

	/** Whether the avatar still looks the same. */
	boolean fits(Library.Frame frame) {
		return this.isOf(frame) && this.look == frame.look();
	}

	/** Whether it is still the same avatar. */
	boolean isOf(Library.Frame frame) {
		return this.model == frame.model();
	}
}
