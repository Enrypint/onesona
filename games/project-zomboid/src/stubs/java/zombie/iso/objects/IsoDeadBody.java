package zombie.iso.objects;

import zombie.core.skinnedmodel.DeadBodyAtlas;
import zombie.core.skinnedmodel.IGrappleable;
import zombie.core.skinnedmodel.visual.IAnimalVisual;
import zombie.iso.IsoMovingObject;

public final class IsoDeadBody extends IsoMovingObject implements IGrappleable, IAnimalVisual {
	public boolean isZombie() {
		throw new AssertionError();
	}

	public short getCharacterOnlineID() {
		throw new AssertionError();
	}

	public DeadBodyAtlas.BodyTexture getAtlasTexture() {
		throw new AssertionError();
	}
}
