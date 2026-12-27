package zombie.characters;

import zombie.characters.BodyDamage.BodyDamage;
import zombie.core.skinnedmodel.IGrappleable;
import zombie.core.skinnedmodel.animation.AnimationPlayer;
import zombie.iso.IsoMovingObject;
import zombie.iso.sprite.IsoSprite;

public abstract class IsoGameCharacter extends IsoMovingObject implements IGrappleable {
	public IsoSprite legsSprite;

	public boolean isAsleep() {
		throw new AssertionError();
	}

	public boolean isDead() {
		throw new AssertionError();
	}

	public boolean isOnFire() {
		throw new AssertionError();
	}

	public int getZombieKills() {
		throw new AssertionError();
	}

	public BodyDamage getBodyDamage() {
		throw new AssertionError();
	}

	public AnimationPlayer getAnimationPlayer() {
		throw new AssertionError();
	}
}
