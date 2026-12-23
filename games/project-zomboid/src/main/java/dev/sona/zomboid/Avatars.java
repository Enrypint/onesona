package dev.sona.zomboid;

import static org.lwjgl.opengl.GL15.glDeleteBuffers;
import static org.lwjgl.opengl.GL15.glGenBuffers;
import static org.lwjgl.opengl.GL20.glGetUniformLocation;
import static org.lwjgl.opengl.GL20.glGetUniformfv;

import dev.sona.Library;
import dev.sona.Library.Trigger;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.Map;
import java.util.Set;
import java.util.WeakHashMap;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Consumer;
import java.util.stream.IntStream;
import org.joml.Matrix3f;
import org.joml.Matrix4f;
import org.joml.Vector3f;
import org.joml.Vector4f;
import zombie.characters.IsoPlayer;
import zombie.core.SpriteRenderer;
import zombie.core.skinnedmodel.advancedanimation.AnimatedModel;
import zombie.core.skinnedmodel.advancedanimation.AnimatedModel.AnimatedModelInstanceRenderData;
import zombie.core.skinnedmodel.model.ModelInstance;
import zombie.core.skinnedmodel.model.ModelSlotRenderData;
import zombie.scripting.objects.ModelAttachment;

/** Puts avatars in the place of players, and tells the engine what happens to the one at this computer. */
public final class Avatars {
	/** Lets game axes and engine axes agree: a body's x points left, y up and z back. */
	private static final Matrix3f AXES = new Matrix3f().scaling(1, 1, -1);
	/** The survivor's body is 0.98 units high, which stands for a person of 1.75 metres. */
	private static final float METERS_PER_UNIT = 1.75F / 0.98F;
	private static final long SECOND = 1_000_000_000;
	/** Whoever was not drawn for this long left. */
	private static final long FORGET_AFTER = 30 * SECOND;
	/** Hunger and bleeding take less than this share of the health at a time, and are no hits. A guess. */
	private static final float HIT = 0.01F;
	private static final float LOW_HEALTH_BELOW = 0.25F;

	/** Poses on their way from the game thread to the render thread, by the object that the game sends along. */
	private static final Map<Object, Snapshot> WORLD = new ConcurrentHashMap<>();
	/** One for each frame the game prepares ahead. */
	private static final Map<Object, Snapshot[]> DOLLS = Collections.synchronizedMap(new WeakHashMap<>());
	private static final Map<Object, Wearer> WEARERS = new IdentityHashMap<>();
	private static final Map<Snapshot.Skeleton, Integer> RIGS = new IdentityHashMap<>();
	private static Report before;
	/** Whether the game ever called one of the hooks. */
	static volatile boolean hooked;

	private Avatars() {
	}

	/** How the player at this computer is doing. Health goes from 0 to 1. */
	record Report(IsoPlayer player, float health, int kills, boolean dead, boolean burning, boolean asleep, boolean attacking) {
	}

	public static void captureInWorld(Object data) {
		hooked = true;
		capture((ModelSlotRenderData) data, Sona.options().world());
	}

	/** Remembers the pose of somebody who is about to be drawn, or that the game shall draw them itself. */
	static void capture(ModelSlotRenderData slot, boolean wanted) {
		Sona.attempt(() -> {
			Snapshot snapshot = wanted && slot.character instanceof IsoPlayer player
					? Snapshot.take(player, slot.modelSlot.model.animPlayer, Snapshot.place(player)) : null;
			if (snapshot == null) {
				WORLD.remove(slot);
			} else {
				WORLD.put(slot, snapshot);
			}
			return true;
		});
	}

	public static void captureDoll(Object data, int state) {
		Sona.attempt(() -> {
			AnimatedModel doll = (AnimatedModel) data;
			if (doll.getCharacter() instanceof IsoPlayer player) {
				Snapshot snapshot = Sona.options().dolls() ? Snapshot.take(player, doll.getAnimationPlayer(), new Matrix4f()) : null;
				DOLLS.computeIfAbsent(doll, key -> new Snapshot[3])[state] = snapshot;
			}
			return true;
		});
	}

	/** Returns true when the game must not draw this part of somebody. */
	public static boolean drawInWorld(Object data, Object owner) {
		return Sona.attempt(() -> {
			ModelSlotRenderData slot = (ModelSlotRenderData) owner;
			AnimatedModelInstanceRenderData part = (AnimatedModelInstanceRenderData) data;
			return draw(slot.character, WORLD.get(slot), Sona.options().worldRate(), part, wearer -> {
				// The game makes this shader with the first outline it draws.
				boolean silhouette = ModelSlotRenderData.solidColor != null && part.model.effect == ModelSlotRenderData.solidColor;
				wearer.paint(part.modelInstance.targetDepth, slot.alpha, Painter.Light.in(slot), silhouette ? silhouetteColor() : null);
			});
		});
	}

	public static boolean drawDoll(Object doll, Object data) {
		return Sona.attempt(() -> {
			Snapshot[] snapshots = DOLLS.get(doll);
			Snapshot snapshot = snapshots == null ? null : snapshots[SpriteRenderer.instance.getRenderStateIndex()];
			AnimatedModelInstanceRenderData part = (AnimatedModelInstanceRenderData) data;
			return draw(doll, snapshot, Sona.options().dollRate(), part,
					wearer -> wearer.paint(part.modelInstance.targetDepth, 1, Painter.Light.ofWindow(snapshot.angle), null));
		});
	}

	/** How tall the avatar of the player at this computer stands, with ears and hat, in the game's units. */
	static float height(IsoPlayer player) {
		Wearer wearer = WEARERS.get(player);
		return wearer == null ? 1 : wearer.height();
	}

	private static boolean draw(
			Object who, Snapshot snapshot, int rate, AnimatedModelInstanceRenderData part, Consumer<Wearer> body
	) {
		if (snapshot == null) {
			return false;
		}
		Wearer wearer = WEARERS.computeIfAbsent(who, key -> new Wearer(snapshot));
		if (!wearer.pose(snapshot, rate)) {
			return false;
		}
		if (part.parent != null) {
			return wearer.hides(part);
		}
		body.accept(wearer);
		return true;
	}

	/** The game's events miss bites and scratches, so the changes of its numbers have to tell what happened. */
	static void report(Report now) {
		Report before = Avatars.before;
		Avatars.before = now;
		Wearer me = WEARERS.get(now.player);
		if (me == null) {
			return;
		}
		if (before != null && before.player == now.player) {
			float harm = before.health - now.health;
			me.event(Trigger.DAMAGED, harm >= HIT, harm);
			me.event(Trigger.DYING, now.dead && !before.dead, 1);
			me.event(Trigger.KILLING, now.kills > before.kills, 1);
			me.event(Trigger.ATTACKING, now.attacking && !before.attacking, 1);
		}
		me.state(Trigger.DEAD, now.dead);
		me.state(Trigger.LOW_HEALTH, !now.dead && now.health < LOW_HEALTH_BELOW);
		me.state(Trigger.BURNING, now.burning);
		me.state(Trigger.SLEEPING, now.asleep);
	}

	static void forgetTheAbsent() {
		long now = System.nanoTime();
		WEARERS.values().removeIf(wearer -> now - wearer.seenAt > FORGET_AFTER && wearer.close());
	}

	static void clear() {
		WEARERS.values().forEach(Wearer::close);
		WEARERS.clear();
		WORLD.clear();
		DOLLS.clear();
		RIGS.clear();
		before = null;
	}

	/** The game has just told its own shader, and keeps no public copy. */
	private static Vector4f silhouetteColor() {
		float[] color = new float[4];
		int shader = ModelSlotRenderData.solidColor.getID();
		glGetUniformfv(shader, glGetUniformLocation(shader, "u_color"), color);
		return new Vector4f(color);
	}

	/** One character in the engine: a player in the world, or a player's doll in a window. */
	private static final class Wearer {
		private final Library library = Sona.library();
		private final int rig;
		private final int character;
		private final int buffer = glGenBuffers();
		/** Items that already moved to the avatar's hands in this snapshot. An outline draws them twice. */
		private final Set<Object> carried = Collections.newSetFromMap(new IdentityHashMap<>());
		private Snapshot snapshot;
		private long posedAt;
		private long seenAt;
		/** A copy, since a reaction may change the engine's own list before the next pose. Null without an avatar. */
		private Library.Draw[] draws;
		private Painter.Model model;
		private float height = 1;
		private Sona.Options measuredWith;

		Wearer(Snapshot snapshot) {
			this.rig = RIGS.computeIfAbsent(snapshot.skeleton, key -> this.library.rig(AXES, METERS_PER_UNIT, false, key.rest()));
			this.character = this.library.add(this.rig, snapshot.player == null ? Library.ME : Library.PLAYER, snapshot.player);
		}

		/** Moves the avatar, at most `rate` times per second. Returns false when there is none to show. */
		boolean pose(Snapshot snapshot, int rate) {
			if (snapshot == this.snapshot) {
				return this.draws != null;
			}
			this.snapshot = snapshot;
			this.carried.clear();
			long now = System.nanoTime();
			this.seenAt = now;
			// A quarter less than the interval, because frames never come exactly on time.
			if (this.draws != null && now - this.posedAt < SECOND * 3 / 4 / rate) {
				return true;
			}
			float seconds = Math.min((float) (now - this.posedAt) / SECOND, 0.25F);
			this.posedAt = now;
			Library.Frame frame = this.library.pose(this.character, snapshot.bones, snapshot.root, seconds);
			if (frame == null) {
				this.draws = null;
				return false;
			}
			this.draws = IntStream.range(0, frame.drawCount()).mapToObj(frame::draw).toArray(Library.Draw[]::new);
			Painter.fill(this.buffer, frame.vertices());
			if (this.model == null || this.model.number != frame.model()) {
				Painter.release(this.model);
				this.model = Painter.model(this.library, this.character, frame.model());
			}
			return true;
		}

		/** Settings and toggles can change it. A twin that stands still shows it, because this one may sit right now. */
		float height() {
			if (this.measuredWith != Sona.options()) {
				int twin = this.library.add(this.rig, Library.ME, null);
				Library.Frame still = this.library.pose(twin, null, new Matrix4f(), 0);
				if (still != null) {
					this.height = Painter.top(still);
					this.measuredWith = Sona.options();
				}
				this.library.remove(twin);
			}
			return this.height;
		}

		void paint(float depth, float alpha, Painter.Light light, Vector4f outline) {
			// The game does not draw anybody who has faded further than this.
			if (alpha >= 0.01F) {
				Painter.paint(this.model, this.buffer, this.draws, depth, alpha, light, outline);
			}
		}

		/** Clothes and hair disappear under the avatar. What is held or strapped on moves to the avatar's bones. */
		boolean hides(AnimatedModelInstanceRenderData part) {
			AnimatedModelInstanceRenderData item = part;
			while (item.parent.parent != null) {
				item = item.parent;
			}
			ModelInstance thing = item.modelInstance;
			String bone = thing.parentBoneName;
			if (thing.attachmentNameParent != null) {
				// Mods attach things to places that the body does not have.
				ModelAttachment socket = item.parent.modelInstance.getAttachmentById(thing.attachmentNameParent);
				bone = socket == null ? null : socket.getBone();
			} else if (bone == null || !bone.startsWith("Bip01_Prop")) {
				return true;
			}
			int human = bone == null ? -1 : Snapshot.boneNamed(bone);
			Matrix4f place = human >= 0 && this.carried.add(part) ? this.library.bone(this.character, human) : null;
			if (place != null) {
				Vector3f way = place.getTranslation(new Vector3f()).sub(this.snapshot.bones[human].getTranslation(new Vector3f()));
				// The game keeps this matrix transposed.
				Matrix4f matrix = part.xfrm;
				matrix.m03(matrix.m03() + way.x).m13(matrix.m13() + way.y).m23(matrix.m23() + way.z);
			}
			return false;
		}

		void event(Trigger trigger, boolean happened, float strength) {
			if (happened) {
				this.library.trigger(this.character, trigger, strength);
			}
		}

		void state(Trigger trigger, boolean on) {
			this.library.trigger(this.character, trigger, on ? 1 : 0);
		}

		boolean close() {
			Painter.release(this.model);
			glDeleteBuffers(this.buffer);
			this.library.remove(this.character);
			return true;
		}
	}
}
