package zombie.characters;

import zombie.core.skinnedmodel.visual.IAnimalVisual;

public class IsoPlayer extends IsoLivingCharacter implements IAnimalVisual {
	public static IsoPlayer[] players;

	public boolean isAttackStarted() {
		throw new AssertionError();
	}

	public boolean isLocalPlayer() {
		throw new AssertionError();
	}

	public long getSteamID() {
		throw new AssertionError();
	}
}
