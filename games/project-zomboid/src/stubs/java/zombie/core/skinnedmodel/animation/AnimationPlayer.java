package zombie.core.skinnedmodel.animation;

import org.lwjgl.util.vector.Matrix4f;
import zombie.core.skinnedmodel.model.SkinningData;

public final class AnimationPlayer {
	public boolean isReady() {
		throw new AssertionError();
	}

	public float getRenderedAngle() {
		throw new AssertionError();
	}

	public int getSkinningBoneIndex(String a, int b) {
		throw new AssertionError();
	}

	public Matrix4f getModelTransformAt(int a) {
		throw new AssertionError();
	}

	public SkinningData getSkinningData() {
		throw new AssertionError();
	}
}
