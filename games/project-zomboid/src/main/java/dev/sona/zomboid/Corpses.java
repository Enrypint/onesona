package dev.sona.zomboid;

import java.lang.reflect.Field;
import java.util.Collections;
import java.util.Map;
import java.util.WeakHashMap;
import zombie.characters.IsoPlayer;
import zombie.core.skinnedmodel.DeadBodyAtlas;
import zombie.core.skinnedmodel.DeadBodyAtlas.BodyTexture;
import zombie.iso.IsoObject;
import zombie.iso.objects.IsoDeadBody;
import zombie.network.GameClient;

/**
 * The bodies of dead players. The game paints a body once, with a doll like those in its windows, and then shows the picture.
 *
 * A body notes whose it is where the game saves what mods know about it. A zombie that gets up takes the note along.
 */
final class Corpses {
	private static final String OWNER = "sona";
	private static final Field PLAYER = field(IsoDeadBody.class, "player");
	/** Bodies that were painted as survivors because their avatars were not there yet, with their owners. */
	private static final Map<IsoDeadBody, String> WAITING = Collections.synchronizedMap(new WeakHashMap<>());
	private static long paintedAt;

	private Corpses() {
	}

	/** Like {@link Snapshot#owner}, for a body. */
	static String owner(IsoDeadBody body) {
		String owner = noted(body);
		if (owner != null || body.isZombie()) {
			return owner;
		}
		IsoPlayer player = player(body);
		owner = player == null ? null : Snapshot.owner(player);
		// Online, others may receive this note, too.
		if (owner != null && (!GameClient.client || player.getSteamID() != 0)) {
			body.getModData().rawset(OWNER, Long.toString(player.getSteamID()));
		}
		return owner;
	}

	private static IsoPlayer player(IsoDeadBody body) {
		try {
			IsoPlayer player = PLAYER == null ? null : (IsoPlayer) PLAYER.get(body);
			return player != null || !GameClient.client ? player : GameClient.instance.getPlayerByOnlineID(body.getCharacterOnlineID());
		} catch (IllegalAccessException impossible) {
			return null;
		}
	}

	/** Like {@link Snapshot#owner}, for a body or a zombie with a note. */
	static String noted(IsoObject remains) {
		if (!remains.hasModData() || !(remains.getModData().rawget(OWNER) instanceof String player)) {
			return null;
		}
		IsoPlayer me = IsoPlayer.players[0];
		return !GameClient.client || me != null && player.equals(Long.toString(me.getSteamID())) ? Snapshot.ME : player;
	}

	/** The render thread painted a body, with its avatar or without. */
	static void painted(IsoDeadBody body, String owner, boolean dressed) {
		if (dressed) {
			WAITING.remove(body);
		} else {
			WAITING.put(body, owner);
		}
	}

	/** Has bodies painted again whose avatars have arrived. */
	static void repaint() {
		long now = System.nanoTime();
		if (WAITING.isEmpty() || now - paintedAt < Avatars.SECOND) {
			return;
		}
		paintedAt = now;
		synchronized (WAITING) {
			WAITING.forEach((body, owner) -> {
				BodyTexture picture = body.getAtlasTexture();
				if (picture != null && Avatars.isDressed(owner)) {
					DeadBodyAtlas.instance.invalidateBodyTexture(picture, body);
				}
			});
		}
	}

	/** A private field of the game, or null when a new version does not have it. */
	static Field field(Class<?> owner, String name) {
		try {
			Field field = owner.getDeclaredField(name);
			field.setAccessible(true);
			return field;
		} catch (ReflectiveOperationException missing) {
			return null;
		}
	}
}
