package dev.sona.zomboid;

import me.zed_0xff.zombie_buddy.Patch;

/**
 * Where the mod steps into the game. ZombieBuddy copies the bodies of these methods into the game's own.
 *
 * Parameters are objects, so that a class that is missing in a new version of the game does no harm here.
 */
public final class Hooks {
	static final String SLOT = "zombie.core.skinnedmodel.model.ModelSlotRenderData";
	static final String PART = "zombie.core.skinnedmodel.model.ModelInstanceRenderData";
	static final String DOLL = "zombie.core.skinnedmodel.advancedanimation.AnimatedModel";

	private Hooks() {
	}

	/** The game thread collected everything it needs to draw somebody in the world. */
	@Patch(className = SLOT, methodName = "initModel")
	public static final class WorldPose {
		@Patch.OnExit
		public static void exit(@Patch.This Object slot) {
			Avatars.captureInWorld(slot);
		}
	}

	/** The render thread draws the body, a garment or an item of somebody in the world. */
	@Patch(className = PART, methodName = "RenderCharacter")
	public static final class WorldDraw {
		@Patch.OnEnter(skipOn = true)
		public static boolean enter(@Patch.This Object part, @Patch.Argument(0) Object slot) {
			return Avatars.drawInWorld(part, slot);
		}
	}

	/** The same two moments for characters in windows. `state` is the frame buffer that the render thread will read. */
	@Patch(className = DOLL, methodName = "renderMain")
	public static final class DollPose {
		@Patch.OnExit
		public static void exit(@Patch.This Object doll, @Patch.Return int state) {
			Avatars.captureDoll(doll, state);
		}
	}

	@Patch(className = DOLL, methodName = "DrawChar")
	public static final class DollDraw {
		@Patch.OnEnter(skipOn = true)
		public static boolean enter(@Patch.This Object doll, @Patch.Argument(0) Object part) {
			return Avatars.drawDoll(doll, part);
		}
	}
}
