package dev.sona.minecraft;

import net.minecraft.SharedConstants;
import org.junit.jupiter.api.Test;
import org.spongepowered.asm.mixin.MixinEnvironment;

class MixinTest {
	/** Loads every class that a mixin changes. A hook that no longer finds its place fails here. */
	@Test
	void everyMixinApplies() {
		SharedConstants.tryDetectVersion();
		MixinEnvironment.getCurrentEnvironment().audit();
	}
}
