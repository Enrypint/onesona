package zombie.core.skinnedmodel.advancedanimation;

import org.joml.Matrix4f;
import zombie.characters.IsoGameCharacter;
import zombie.core.skinnedmodel.IGrappleable;
import zombie.core.skinnedmodel.animation.AnimationPlayer;
import zombie.core.skinnedmodel.model.Model;
import zombie.core.skinnedmodel.model.ModelInstance;
import zombie.core.skinnedmodel.visual.IAnimalVisual;

public final class AnimatedModel implements IAnimalVisual {
	public IsoGameCharacter getCharacter() {
		throw new AssertionError();
	}

	public IGrappleable getGrappleable() {
		throw new AssertionError();
	}

	public AnimationPlayer getAnimationPlayer() {
		throw new AssertionError();
	}

	public static class AnimatedModelInstanceRenderData {
		public Matrix4f xfrm;
		public AnimatedModel.AnimatedModelInstanceRenderData parent;
		public Model model;
		public ModelInstance modelInstance;

		public AnimatedModel.AnimatedModelInstanceRenderData transformToParent(AnimatedModel.AnimatedModelInstanceRenderData a) {
			throw new AssertionError();
		}
	}
}
