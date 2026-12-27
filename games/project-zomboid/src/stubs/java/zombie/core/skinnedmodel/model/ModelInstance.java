package zombie.core.skinnedmodel.model;

import zombie.core.skinnedmodel.animation.AnimationPlayer;
import zombie.scripting.objects.ModelAttachment;

public class ModelInstance {
	public float targetDepth;
	public String attachmentNameParent;
	public String parentBoneName;
	public AnimationPlayer animPlayer;
	public Model model;

	public ModelAttachment getAttachmentById(String a) {
		throw new AssertionError();
	}

	public static final class EffectLight {
		public void clear() {
			throw new AssertionError();
		}

		public void set(float a, float b, float c, float d, float e, float f, int g) {
			throw new AssertionError();
		}
	}
}
