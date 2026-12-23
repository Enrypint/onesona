package dev.sona.minecraft;

import static dev.sona.Library.Trigger.*;

import dev.sona.Library;
import net.minecraft.world.damagesource.DamageSource;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.LivingEntity;
import org.jspecify.annotations.Nullable;

/** Reports what happens to those who wear avatars. Other players report for themselves, through the relay. */
public final class Events {
	/** Two of ten hearts, which is when the hearts of a player start to shake. */
	private static final float LOW = 0.2F;

	private Events() {
	}

	static void watch(LivingEntity entity, Character character) {
		if (character.kind == Library.PLAYER) {
			return;
		}
		float health = entity.getHealth() + entity.getAbsorptionAmount();
		boolean alive = !entity.isDeadOrDying();
		// Without the check of `hurtTime`, golden hearts that run out would count as a hit.
		if (health < character.health && entity.hurtTime > 0) {
			character.trigger(DAMAGED, (character.health - health) / entity.getMaxHealth());
		}
		if (character.alive && !alive) {
			character.trigger(DYING, 1);
		}
		character.health = health;
		character.alive = alive;
		character.trigger(DEAD, alive ? 0 : 1);
		character.trigger(LOW_HEALTH, alive && entity.getHealth() <= entity.getMaxHealth() * LOW ? 1 : 0);
		character.trigger(BURNING, entity.isOnFire() ? 1 : 0);
		character.trigger(SLEEPING, entity.isSleeping() ? 1 : 0);
	}

	public static void hit(DamageSource source) {
		report(source.getEntity(), ATTACKING);
	}

	public static void died(@Nullable DamageSource source) {
		if (source != null) {
			report(source.getEntity(), KILLING);
		}
	}

	private static void report(@Nullable Entity cause, Library.Trigger trigger) {
		if (Sona.running() && cause instanceof LivingEntity attacker) {
			Character character = Avatars.of(attacker);
			if (character != null && character.kind != Library.PLAYER) {
				character.trigger(trigger, 1);
			}
		}
	}
}
