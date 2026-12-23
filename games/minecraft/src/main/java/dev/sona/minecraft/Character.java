package dev.sona.minecraft;

import com.mojang.blaze3d.vertex.VertexFormat;
import com.mojang.renderpearl.api.buffers.GpuBuffer;
import dev.sona.Library;
import java.nio.ByteBuffer;
import java.util.function.Consumer;
import net.minecraft.client.model.HumanoidModel;
import org.joml.Matrix4f;
import org.jspecify.annotations.Nullable;

/** Somebody in the engine: a player, a mob that wears an avatar, or a preview. */
public final class Character implements AutoCloseable {
	final int kind;
	final @Nullable String name;
	private int rig = -1;
	private int id;
	private long posedAt;
	private long measured;
	private float height;
	private final Painter.Buffers buffers = new Painter.Buffers();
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

	/** Without `posed` the avatar stands idle. Returns null when there is no avatar to draw. */
	Library.@Nullable Frame pose(HumanoidModel<?> model, boolean posed, Matrix4f root) {
		this.appear(model);
		long now = System.nanoTime();
		float seconds = Math.min((now - this.posedAt) / 1e9F, 0.25F);
		this.posedAt = now;
		Library.Frame frame = Sona.engine().pose(this.id, posed ? Pose.of(model) : null, root, seconds);
		if (frame != null && frame.model() != this.measured) {
			this.measured = frame.model();
			this.height = Pose.height(frame);
		}
		return frame;
	}

	/** The height of the avatar with its ears or hat, in blocks. Zero before it was drawn for the first time. */
	public float height() {
		return this.height;
	}

	/** Where a bone of the posed avatar is, in rig space. Null when the avatar lacks it, like a prop without a skeleton. */
	@Nullable Matrix4f bone(int bone) {
		return Sona.engine().bone(this.id, bone);
	}

	/** Puts on these toggles, one bit each, without saving them. */
	public void tryOn(long toggles) {
		Sona.engine().tryOn(this.id, toggles);
	}

	void trigger(Library.Trigger trigger, float value) {
		Sona.engine().trigger(this.id, trigger, value);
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
