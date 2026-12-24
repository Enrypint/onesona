package dev.sona.minecraft;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Map;
import net.fabricmc.fabric.api.client.rendering.v1.RenderStateDataKey;
import net.minecraft.client.Minecraft;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.entity.player.AvatarRenderer;
import net.minecraft.client.renderer.entity.state.LivingEntityRenderState;
import net.minecraft.world.entity.LivingEntity;
import org.joml.Matrix4f;
import org.jspecify.annotations.Nullable;

/** Knows who wears an avatar: players, and mobs that are named after one. */
public final class Avatars {
	private static final RenderStateDataKey<Worn> WORN = RenderStateDataKey.create(() -> "sona avatar");
	/** The relay lets one player name this many others. */
	static final int CROWD = 256;
	private static final Character ME = Character.me();
	private static final Map<LivingEntity, Character> OTHERS = new IdentityHashMap<>();
	private static Map<String, String> idsByName = Map.of();

	private Avatars() {
	}

	/** Travels with a render state from the entity to the renderer. */
	public static final class Worn {
		final Character character;
		/** Menus turn the body of the render state afterwards, but it did not turn in the world. */
		private final float bodyRot;
		final boolean posed;
		/** From rig space to the space of the model, set when an avatar was drawn instead of the model. */
		@Nullable Matrix4f place;
		/** Height of the avatar's head, compared to the model's. */
		float height = 1;

		private Worn(Character character, float bodyRot, boolean posed) {
			this.character = character;
			this.bodyRot = bodyRot;
			this.posed = posed;
		}

		public float bodyRot() {
			return this.bodyRot;
		}
	}

	public static void dress(LivingEntity entity, LivingEntityRenderState state, HumanoidModel<?> model) {
		Character character = Sona.running() ? of(entity) : null;
		if (character != null) {
			if (character == ME) {
				ME.appear(model);
			}
			state.setData(WORN, new Worn(character, state.bodyRot, true));
		}
	}

	/** Makes `state` show `character` standing idle. */
	public static void dressPreview(LivingEntityRenderState state, Character character) {
		state.setData(WORN, new Worn(character, state.bodyRot, false));
	}

	public static @Nullable Worn worn(LivingEntityRenderState state) {
		return state.getData(WORN);
	}

	/** How tall somebody looks in a menu, in blocks. */
	public static float height(LivingEntityRenderState state) {
		Worn worn = worn(state);
		return worn == null || worn.character.height() == 0 ? 1.9F : worn.character.height();
	}

	/** Like {@link #worn}, but only once the avatar was drawn. */
	public static @Nullable Worn shown(LivingEntityRenderState state) {
		Worn worn = worn(state);
		return worn == null || worn.place == null ? null : worn;
	}

	static Character me() {
		return ME;
	}

	/** Null for everybody who can only look like themselves. */
	static @Nullable Character of(LivingEntity entity) {
		if (entity == Minecraft.getInstance().player) {
			return ME;
		}
		Character known = OTHERS.get(entity);
		if (entity instanceof AbstractClientPlayer) {
			return known;
		}
		String avatar = entity.getCustomName() == null ? null : idsByName.get(entity.getCustomName().getString());
		if (known != null && !known.name.equals(avatar)) {
			forget(entity);
			known = null;
		}
		if (known == null && avatar != null) {
			known = Character.wearing(avatar);
			OTHERS.put(entity, known);
		}
		return known;
	}

	static void learnNames(List<State.Avatar> avatars) {
		Map<String, String> names = new HashMap<>();
		avatars.stream().filter(avatar -> avatar.error() == null).forEach(avatar -> names.putIfAbsent(avatar.name(), avatar.id()));
		idsByName = names;
	}

	static void tick(Minecraft minecraft) {
		OTHERS.entrySet().removeIf(entry -> {
			boolean gone = entry.getKey().isRemoved() || entry.getKey().level() != minecraft.level;
			if (gone) {
				entry.getValue().close();
			}
			return gone;
		});
		if (minecraft.player != null) {
			meet(minecraft, minecraft.player);
			Events.watch(minecraft.player, ME);
		}
		OTHERS.forEach(Events::watch);
		Mesh.forgetUnused();
	}

	/** Names the players around, drawn or not: the relay tells two players about each other only while both name the other. */
	private static void meet(Minecraft minecraft, LocalPlayer me) {
		List<AbstractClientPlayer> players = new ArrayList<>(minecraft.level.players());
		players.remove(me);
		if (players.size() > CROWD) {
			// Every step changes who is at the edge of the crowd, and once a second is often enough to tell the relay.
			if (me.tickCount % 20 != 0) {
				return;
			}
			players.sort(Comparator.comparingDouble(me::distanceToSqr));
			List<AbstractClientPlayer> far = players.subList(CROWD, players.size());
			far.forEach(Avatars::forget);
			far.clear();
		}
		for (AbstractClientPlayer player : players) {
			AvatarRenderer<?> renderer = (AvatarRenderer<?>) minecraft.getEntityRenderDispatcher().getRenderer(player);
			OTHERS.computeIfAbsent(player, other -> Character.player(other.getUUID().toString())).appear(renderer.getModel());
		}
	}

	private static void forget(LivingEntity entity) {
		Character known = OTHERS.remove(entity);
		if (known != null) {
			known.close();
		}
	}
}
