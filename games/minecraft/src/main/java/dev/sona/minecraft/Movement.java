package dev.sona.minecraft;

import static dev.sona.minecraft.Pose.isHuman;

import dev.sona.Library.Posture;
import dev.sona.minecraft.Pose.Part;
import java.util.EnumSet;
import java.util.Set;
import net.minecraft.client.model.EntityModel;
import net.minecraft.client.model.HumanoidModel.ArmPose;
import net.minecraft.client.renderer.entity.state.HumanoidRenderState;
import net.minecraft.world.entity.HumanoidArm;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.Pose;
import net.minecraft.world.entity.TamableAnimal;
import net.minecraft.world.entity.ambient.Bat;
import net.minecraft.world.entity.animal.Animal;
import net.minecraft.world.entity.animal.allay.Allay;
import net.minecraft.world.entity.animal.bee.Bee;
import net.minecraft.world.entity.animal.camel.Camel;
import net.minecraft.world.entity.animal.chicken.Chicken;
import net.minecraft.world.entity.animal.fox.Fox;
import net.minecraft.world.entity.animal.happyghast.HappyGhast;
import net.minecraft.world.entity.animal.panda.Panda;
import net.minecraft.world.entity.animal.parrot.Parrot;
import net.minecraft.world.entity.boss.wither.WitherBoss;
import net.minecraft.world.entity.monster.Blaze;
import net.minecraft.world.entity.monster.Endermite;
import net.minecraft.world.entity.monster.Ghast;
import net.minecraft.world.entity.monster.Phantom;
import net.minecraft.world.entity.monster.Ravager;
import net.minecraft.world.entity.monster.Silverfish;
import net.minecraft.world.entity.monster.Strider;
import net.minecraft.world.entity.monster.Vex;
import net.minecraft.world.entity.monster.Zoglin;
import net.minecraft.world.entity.monster.cubemob.AbstractCubeMob;
import net.minecraft.world.entity.monster.spider.Spider;

/**
 * What somebody does while their avatar moves by itself.
 *
 * @param speed  in blocks per second along the ground
 * @param usual  the posture of somebody like this who has nothing to do
 * @param climbs or attacks: Minecraft has poses for these that the render state does not tell about
 * @param height of the avatar in its usual posture, in blocks, or 0 for people, whose avatars have their own height
 */
record Movement(float speed, Posture posture, Posture usual, boolean climbs, boolean attacks, float height) {
	static final Movement NONE = new Movement(0, Posture.UPRIGHT, Posture.UPRIGHT, false, false, 0);
	/** Blocks per tick up or down. Whoever hovers does not fall. */
	private static final double FALL = 0.1;

	static Movement of(LivingEntity entity, EntityModel<?> model) {
		boolean isInAir = !entity.onGround() && !entity.isPassenger();
		boolean falls = isInAir && !entity.isInWater() && Math.abs(entity.getY() - entity.yo) > FALL;
		float speed = 20 * (float) Math.hypot(entity.getX() - entity.xo, entity.getZ() - entity.zo);
		if (isHuman(model)) {
			return new Movement(isInAir && !falls ? 0 : speed, falls ? Posture.AIRBORNE : Posture.UPRIGHT, Posture.UPRIGHT,
					entity.onClimbable(), entity instanceof Mob mob && mob.isAggressive(), 0);
		}
		Posture usual = isAnimal(entity) ? Posture.ON_FOURS : Posture.UPRIGHT;
		boolean flies = falls || isInAir && (entity.isInWater() || canFly(entity));
		Posture posture = isSitting(entity) ? Posture.SITTING : usual == Posture.UPRIGHT && flies ? Posture.AIRBORNE : usual;
		return new Movement(speed, posture, usual, false, false, entity.getDimensions(Pose.STANDING).height());
	}

	/** Whether somebody goes on all fours, or on even more. */
	private static boolean isAnimal(LivingEntity entity) {
		return switch (entity) {
			case Bee _, Chicken _, HappyGhast _, Parrot _, Strider _ -> false;
			case Animal _, AbstractCubeMob _, Endermite _, Ravager _, Silverfish _, Spider _, Zoglin _ -> true;
			default -> false;
		};
	}

	private static boolean canFly(LivingEntity entity) {
		return switch (entity) {
			case Allay _, Bat _, Bee _, Blaze _, Ghast _, HappyGhast _, Parrot _, Phantom _, Vex _, WitherBoss _ -> true;
			default -> false;
		};
	}

	private static boolean isSitting(LivingEntity entity) {
		return entity.isPassenger() || switch (entity) {
			case TamableAnimal animal -> animal.isInSittingPose();
			case Camel camel -> camel.isCamelSitting();
			case Fox fox -> fox.isSitting() || fox.isSleeping();
			case Panda panda -> panda.isSitting();
			default -> false;
		};
	}

	/** The parts that an avatar moves by itself instead of copying Minecraft, if the player wants that. */
	Set<Part> own(HumanoidRenderState state) {
		boolean isUpright = state.hasPose(Pose.STANDING) && state.swimAmount == 0 && !state.isPassenger && !this.climbs;
		if (Sona.state().options().animations() != State.Animations.OWN || !isUpright) {
			return Set.of();
		}
		Set<Part> own = EnumSet.of(Part.BODY);
		if (this.rests(state, HumanoidArm.LEFT)) {
			own.add(Part.LEFT_ARM);
		}
		if (this.rests(state, HumanoidArm.RIGHT)) {
			own.add(Part.RIGHT_ARM);
		}
		return own;
	}

	private boolean rests(HumanoidRenderState state, HumanoidArm arm) {
		ArmPose pose = state.getArmPose(arm);
		boolean uses = state.isUsingItem && state.useItemHand.asArm(state.mainArm) == arm;
		boolean swings = state.swingAnimation > 0 && state.currentSwing != null && state.currentSwing.hand().asArm(state.mainArm) == arm;
		return (pose == ArmPose.EMPTY || pose == ArmPose.ITEM) && !uses && !swings && !this.attacks
				&& !state.getArmPose(arm.getOpposite()).affectsOffhandPose();
	}
}
