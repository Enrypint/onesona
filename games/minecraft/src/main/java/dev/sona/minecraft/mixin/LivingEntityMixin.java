package dev.sona.minecraft.mixin;

import dev.sona.minecraft.Events;
import net.minecraft.world.damagesource.DamageSource;
import net.minecraft.world.entity.EntityEvent;
import net.minecraft.world.entity.LivingEntity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Both methods only run on the client, when the server reports a hit or a death. */
@Mixin(LivingEntity.class)
abstract class LivingEntityMixin {
	@Shadow
	public abstract DamageSource getLastDamageSource();

	@Inject(method = "handleDamageEvent", at = @At("TAIL"))
	private void sona$reportHit(DamageSource source, CallbackInfo ci) {
		Events.hit(source);
	}

	@Inject(method = "handleEntityEvent", at = @At("TAIL"))
	private void sona$reportDeath(byte event, CallbackInfo ci) {
		if (event == EntityEvent.DEATH) {
			Events.died(this.getLastDamageSource());
		}
	}
}
