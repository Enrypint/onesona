package dev.sona.minecraft;

import com.mojang.blaze3d.vertex.VertexFormat;
import com.mojang.renderpearl.api.buffers.GpuBuffer;
import dev.sona.Library;
import dev.sona.minecraft.Pose.Part;
import java.nio.ByteBuffer;
import java.util.Set;
import java.util.function.Consumer;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.util.Mth;
import org.joml.Matrix4f;
import org.joml.Vector3f;
import org.jspecify.annotations.Nullable;

/** Somebody in the engine: a player, a mob that wears an avatar, or a preview. */
public final class Character implements AutoCloseable {
	/** Seconds in which Minecraft and an avatar take a part of the body over from each other. */
	private static final float TAKEOVER = 0.15F;
	/** Seconds after which springs look where they are. */
	private static final float INSTANT = 1e-5F;
	/** So far from anywhere that nothing swings when the avatar gets to its place. */
	private static final Matrix4f FAR = new Matrix4f().translation(0, 100, 0);
	/** The engine expects people of about this height to walk as fast as they do. In blocks. */
	private static final float PERSON = 1.7F;

	/** What the height of an avatar depends on. Hats that the player puts on do not count, or menus would keep zooming. */
	private record Size(long model, State.Body body, String height, Library.Posture posture) {
	}

	final int kind;
	final @Nullable String name;
	private int rig = -1;
	private int id;
	private double posedAt;
	private boolean ready;
	private Movement movement = Movement.NONE;
	private @Nullable Size measured;
	private float height;
	private @Nullable Shape shape;
	/** Somebody needs the shape of the avatar, and it looks different than before. */
	private boolean changedShape;
	private final Painter.Buffers buffers = new Painter.Buffers();
	/** What the avatar moves by itself, now and before that changed, and how far it is from one to the other. */
	private @Nullable Set<Part> own;
	private Set<Part> ownBefore = Set.of();
	private float changed = 1;
	/** Where the bones would be without the last change. Null once it is complete. */
	private Matrix4f @Nullable [] bonesBefore;
	/** What {@link Events} saw last. */
	float health;
	boolean alive = true;

	private Character(int kind, @Nullable String name) {
		this.kind = kind;
		this.name = name;
	}

	static Character me() {
		return new Character(Library.ME, null);
	}

	static Character player(String uuid) {
		return new Character(Library.PLAYER, uuid);
	}

	/** Wears the avatar with this id, whatever the player wears. */
	public static Character wearing(String avatar) {
		return new Character(Library.AVATAR, avatar);
	}

	/** Enters the engine with the skeleton of `model`. Growing up changes the skeleton. */
	void appear(HumanoidModel<?> model) {
		int rig = Pose.rig(model);
		if (this.rig != rig) {
			Sona.engine().remove(this.id);
			this.rig = rig;
			this.id = Sona.engine().add(rig, this.kind, this.name);
		}
	}

	/** Lets the avatar stand idle. Returns null when there is no avatar to draw, like the other ways to pose. */
	Library.@Nullable Frame idle(Matrix4f root) {
		return this.pose(Pose.StandIn.MODEL, (Matrix4f[]) null, root);
	}

	/** Bones without a matrix move by themselves. */
	Library.@Nullable Frame pose(HumanoidModel<?> model, Matrix4f @Nullable [] pose, Matrix4f root) {
		this.bonesBefore = null;
		return this.pose(model, pose, root, this.step());
	}

	/**
	 * Copies the pose of `model` except for the parts in `own`. The engine knows no way between a pose and its own movement, so when
	 * `own` changes, this shows both for a moment and mixes them.
	 */
	Library.@Nullable Frame pose(HumanoidModel<?> model, Set<Part> own, Matrix4f root) {
		float seconds = this.step();
		if (this.own == null) {
			this.own = own;
		} else if (!this.own.equals(own)) {
			this.changed = own.equals(this.ownBefore) ? 1 - this.changed : 0;
			this.ownBefore = this.own;
			this.own = own;
		}
		this.changed = Math.min(1, this.changed + seconds / TAKEOVER);
		this.bonesBefore = null;
		if (this.changed == 1) {
			return this.pose(model, Pose.of(model, own), root, seconds);
		}
		Library.Frame before = this.pose(model, Pose.of(model, this.ownBefore), root, 0);
		if (before == null) {
			return null;
		}
		ByteBuffer shown = before.vertices();
		ByteBuffer vertices = ByteBuffer.allocate(shown.capacity()).order(shown.order()).put(shown).flip();
		Matrix4f[] bones = new Matrix4f[Pose.LIMBS];
		for (int bone = 0; bone < bones.length; bone++) {
			bones[bone] = this.bone(bone);
		}
		Library.Frame now = this.pose(model, Pose.of(model, own), root, seconds);
		this.bonesBefore = bones;
		mix(vertices, now.vertices(), this.changed);
		return now;
	}

	/** Moves positions and normals from where they were `before` to where they are `now`. */
	private static void mix(ByteBuffer before, ByteBuffer now, float share) {
		for (int vertex = 0; vertex < now.capacity(); vertex += 32) {
			for (int at = vertex; at < vertex + 24; at += 4) {
				now.putFloat(at, Mth.lerp(share, before.getFloat(at), now.getFloat(at)));
			}
		}
	}

	/**
	 * Seconds since the last pose. A frame can show somebody twice, as in the world and as the doll. The head looks elsewhere there,
	 * and ears would shake between both if any time passed.
	 */
	private float step() {
		double now = Sona.clock();
		float seconds = (float) Math.min(now - this.posedAt, 0.25);
		this.posedAt = now;
		return seconds;
	}

	private Library.@Nullable Frame pose(HumanoidModel<?> model, Matrix4f @Nullable [] pose, Matrix4f root, float seconds) {
		this.appear(model);
		Library.Frame frame = Sona.engine().pose(this.id, pose, root, seconds);
		if (frame == null) {
			return null;
		}
		State state = Sona.state();
		Size size = new Size(frame.model(), state.body(), state.settings().height(), this.movement.usual());
		if (size.equals(this.measured) && !this.changedShape) {
			return frame;
		}
		// Measures the avatar while it stands still. The engine takes less than a second to get there.
		Sona.engine().stance(this.id, 0, this.movement.usual());
		Library.Frame still = Sona.engine().pose(this.id, null, FAR, 1);
		this.measured = size;
		this.height = Pose.height(still);
		if (this.changedShape) {
			this.changedShape = false;
			this.shape = new Shape(this, still);
		}
		this.move(this.movement);
		return Sona.engine().pose(this.id, pose, root, INSTANT);
	}

	/** Loads the avatar before it is drawn for the first time. Returns false until then. */
	public boolean isReady() {
		if (!this.ready) {
			Library.Frame frame = this.idle(FAR);
			this.ready = frame != null && Mesh.of(frame.model(), this) != null;
		}
		return this.ready;
	}

	/** The height of the avatar with its ears or hat, in blocks. On all fours for somebody who usually is. Zero before the first pose. */
	public float height() {
		return this.height;
	}

	/** Decides what the avatar does by itself. Somebody small has to take more steps for the same way. */
	void move(Movement movement) {
		this.movement = movement;
		float height = movement.height() > 0 ? movement.height() : this.height;
		float speed = height > 0 ? movement.speed() * PERSON / height : 0;
		Sona.engine().stance(this.id, speed, movement.posture());
	}

	/** Where a bone of the posed avatar is, in rig space. Null when the avatar lacks it, like a prop without a skeleton. */
	@Nullable Matrix4f bone(int bone) {
		Matrix4f now = Sona.engine().bone(this.id, bone);
		return now == null || this.bonesBefore == null ? now : this.bonesBefore[bone].lerp(now, this.changed, now).normalize3x3();
	}

	/** The way from the joint of the head to the eyes while the avatar looks ahead, in rig space. */
	@Nullable Vector3f eyes() {
		return Sona.engine().eyes(this.id);
	}

	/**
	 * How wide the avatar is that `frame` shows. Null until the next pose if nobody asked before, or if that was another avatar, which
	 * can have other bones. After a change of clothes, the last shape is good enough for so long.
	 */
	@Nullable Shape shape(Library.Frame frame) {
		this.changedShape = this.shape == null || !this.shape.fits(frame);
		return this.shape == null || this.shape.isOf(frame) ? this.shape : null;
	}

	/** Null when the avatar has no head, or as {@link #shape}. */
	Shape.@Nullable Skull skull(Library.Frame frame) {
		Vector3f eyes = this.eyes();
		Shape shape = this.shape(frame);
		return eyes == null || shape == null ? null : shape.skull(eyes);
	}

	Library.Model model() {
		return Sona.engine().model(this.id);
	}

	/** Dresses this preview as the avatar would look after a click on the wheel. */
	public void tryOnFromWheel() {
		Sona.engine().tryOnFromWheel(this.id);
	}

	void trigger(Library.Trigger trigger, float value) {
		Sona.engine().trigger(this.id, trigger, value);
	}

	void speak(float loudness) {
		Sona.engine().speak(this.id, loudness);
	}

	int id() {
		return this.id;
	}

	/** Fills a graphics buffer that nobody else uses during this frame. */
	GpuBuffer upload(VertexFormat format, int vertexCount, Consumer<ByteBuffer> writer) {
		return this.buffers.fill(format.getVertexSize() * vertexCount, writer);
	}

	@Override
	public void close() {
		Sona.engine().remove(this.id);
		this.buffers.close();
	}
}
