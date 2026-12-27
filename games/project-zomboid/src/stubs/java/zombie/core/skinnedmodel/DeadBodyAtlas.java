package zombie.core.skinnedmodel;

import zombie.iso.objects.IsoDeadBody;

public final class DeadBodyAtlas {
	public static DeadBodyAtlas instance;

	public void invalidateBodyTexture(DeadBodyAtlas.BodyTexture a, IsoDeadBody b) {
		throw new AssertionError();
	}

	public static final class BodyTexture {
	}
}
