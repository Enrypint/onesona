package dev.sona.zomboid;

import dev.sona.Library;
import java.nio.FloatBuffer;
import java.util.Arrays;
import java.util.Comparator;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.IntFunction;
import java.util.stream.Collectors;
import org.joml.Matrix4f;
import zombie.characters.IsoGameCharacter;
import zombie.characters.IsoPlayer;
import zombie.core.skinnedmodel.animation.AnimationPlayer;
import zombie.core.skinnedmodel.model.SkinningData;
import zombie.iso.objects.IsoDeadBody;
import zombie.network.GameClient;

/** Somebody's pose, copied on the game thread, which already moves on when the render thread draws it. */
final class Snapshot {
	/** The engine's human bones, in the order of `crates/sona/src/human.rs`. The game has one bone for all four fingers. */
	private static final String[] NAMES = {
		"Pelvis", "Spine", "Spine1", null, "Neck", "Head", null, null, null,
		"L_Thigh", "L_Calf", "L_Foot", "L_Toe0", "R_Thigh", "R_Calf", "R_Foot", "R_Toe0",
		"L_Clavicle", "L_UpperArm", "L_Forearm", "L_Hand", "R_Clavicle", "R_UpperArm", "R_Forearm", "R_Hand",
		"L_Finger0", null, null, "L_Finger1", null, null, "L_Finger1", null, null, "L_Finger1", null, null, "L_Finger1", null, null,
		"R_Finger0", null, null, "R_Finger1", null, null, "R_Finger1", null, null, "R_Finger1", null, null, "R_Finger1", null, null
	};
	private static final String PREFIX = "Bip01_";
	/** Sockets for items, and the bones that carry them. */
	private static final Map<String, String> SOCKETS = Map.of("Prop1", "R_Hand", "Prop2", "L_Hand", "BackPack", "Spine1");

	/** A model unit is one and a half squares, and a storey is the square root of six squares high. */
	private static final float SQUARES_PER_UNIT = 1.5F;
	private static final float UNITS_PER_STOREY = 2.44949F / SQUARES_PER_UNIT;
	/** Farther out, in squares, 32-bit positions become too coarse for swinging hair. */
	private static final float REACH = 1000;
	private static float originX;
	private static float originY;

	/** The relay takes no more names. */
	private static final int MOST_OTHERS = 256;

	private static final Matrix4f NOTHING = new Matrix4f();
	private static final Map<SkinningData, Skeleton> SKELETONS = new ConcurrentHashMap<>();

	/** Where the bones of a body are in its lists, and its pose at rest. */
	record Skeleton(int[] bones, Matrix4f[] rest) {
	}

	/** The {@link #owner} at this computer. */
	static final String ME = "";

	/** The Steam id of another player, or null for the player at this computer. */
	final String player;
	final Skeleton skeleton;
	final Matrix4f[] bones;
	/** From the body to the world. */
	final Matrix4f root;
	/** How far the body is turned. */
	final float angle;
	/** The dead body that this is, or null. */
	final IsoDeadBody remains;

	private Snapshot(String player, AnimationPlayer animation, Matrix4f place, IsoDeadBody remains) {
		this.player = player;
		this.remains = remains;
		this.skeleton = SKELETONS.computeIfAbsent(animation.getSkinningData(), data -> skeleton(animation));
		this.bones = read(this.skeleton.bones, animation::getModelTransformAt);
		this.angle = animation.getRenderedAngle();
		this.root = place.rotateY(this.angle);
	}

	/** The ids of the players in range, seen or not. The game drops whoever the server has not mentioned for five seconds. */
	static Set<String> others(IsoPlayer me) {
		return GameClient.instance.getPlayers(Snapshot::isOther).stream()
				.sorted(Comparator.comparingDouble(me::DistToSquared))
				.limit(MOST_OTHERS)
				.map(player -> Long.toString(player.getSteamID()))
				.collect(Collectors.toSet());
	}

	private static boolean isOther(IsoPlayer player) {
		return !player.isLocalPlayer() && player.getSteamID() != 0;
	}

	/** The Steam id of a player, {@link #ME}, or null for those who cannot wear an avatar. Animals count as players here. */
	static String owner(IsoPlayer player) {
		return player == IsoPlayer.players[0] ? ME : isOther(player) ? Long.toString(player.getSteamID()) : null;
	}

	/** Returns null when nobody owns the body. */
	static Snapshot take(String owner, AnimationPlayer animation, Matrix4f place, IsoDeadBody remains) {
		return owner == null || !animation.isReady() ? null : new Snapshot(owner.equals(ME) ? null : owner, animation, place, remains);
	}

	/** Places a body in the world. The game's x runs east and its y south, a body's x runs to its left. */
	static Matrix4f place(IsoGameCharacter somebody) {
		if (Math.hypot(somebody.getX() - originX, somebody.getY() - originY) > REACH) {
			originX = somebody.getX();
			originY = somebody.getY();
		}
		return new Matrix4f().translation(
				(originX - somebody.getX()) / SQUARES_PER_UNIT, somebody.getZ() * UNITS_PER_STOREY,
				(somebody.getY() - originY) / SQUARES_PER_UNIT);
	}

	/** Finds the human bone behind one of the game's bone names, or -1. */
	static int boneNamed(String name) {
		String plain = name.replace(PREFIX, "");
		return Arrays.asList(NAMES).indexOf(SOCKETS.getOrDefault(plain, plain));
	}

	/**
	 * The pose at rest is what the mesh was modelled in, which its offsets undo. The game also has a method for the bind
	 * pose, but its result is wrong and the game itself never asks.
	 */
	private static Skeleton skeleton(AnimationPlayer animation) {
		int[] bones = new int[Library.BONES];
		Arrays.setAll(bones, i -> animation.getSkinningBoneIndex(PREFIX + NAMES[i], -1));
		Matrix4f[] rest = read(bones, animation.getSkinningData().boneOffset::get);
		for (int i = 0; i < rest.length; i++) {
			// Bones that move no part of the mesh, such as the toes, have no offset.
			rest[i] = rest[i] == null || rest[i].equals(NOTHING) ? null : rest[i].invert();
		}
		return new Skeleton(bones, rest);
	}

	/** The game keeps its matrices transposed. */
	private static Matrix4f[] read(int[] bones, IntFunction<org.lwjgl.util.vector.Matrix4f> from) {
		Matrix4f[] matrices = new Matrix4f[bones.length];
		float[] floats = new float[16];
		for (int i = 0; i < bones.length; i++) {
			if (bones[i] >= 0) {
				from.apply(bones[i]).storeTranspose(FloatBuffer.wrap(floats));
				matrices[i] = new Matrix4f().set(floats);
			}
		}
		return matrices;
	}
}
