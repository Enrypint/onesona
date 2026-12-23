package dev.sona.zomboid;

import static org.lwjgl.opengl.GL11.GL_ALL_ATTRIB_BITS;
import static org.lwjgl.opengl.GL11.GL_BLEND;
import static org.lwjgl.opengl.GL11.GL_DEPTH_BUFFER_BIT;
import static org.lwjgl.opengl.GL11.glClear;
import static org.lwjgl.opengl.GL11.glDepthMask;
import static org.lwjgl.opengl.GL11.glDepthRange;
import static org.lwjgl.opengl.GL11.glEnable;
import static org.lwjgl.opengl.GL11.glPopAttrib;
import static org.lwjgl.opengl.GL11.glPopClientAttrib;
import static org.lwjgl.opengl.GL11.glPushAttrib;
import static org.lwjgl.opengl.GL11.glPushClientAttrib;
import static org.lwjgl.opengl.GL11.glViewport;

import zombie.characters.IsoPlayer;
import zombie.core.Core;
import zombie.core.SpriteRenderer;
import zombie.core.Styles.UIFBOStyle;
import zombie.core.opengl.GLStateRenderThread;
import zombie.core.skinnedmodel.ModelManager.ModelSlot;
import zombie.core.skinnedmodel.model.ModelInstance.EffectLight;
import zombie.core.skinnedmodel.model.ModelInstanceRenderData;
import zombie.core.skinnedmodel.model.ModelSlotRenderData;
import zombie.core.textures.Texture;
import zombie.core.textures.TextureDraw;
import zombie.iso.IsoCamera;

/** The player once more, in a corner of the screen. The game's map shows players in the same way. */
final class Doll extends TextureDraw.GenericDrawer {
	/** The distance to the edges of the screen, in pixels. */
	private static final int MARGIN = 10;
	/** Free space above and below, as a share of the size. */
	private static final float AIR = 0.08F;
	/** The doll faces the screen and turns a little towards its middle. */
	private static final float FRONT = (float) Math.PI;
	private static final float SIDE = (float) Math.toRadians(20);

	private final ModelSlotRenderData body = ModelSlotRenderData.alloc();
	private final IsoPlayer player;
	private final int x;
	private final int y;
	private final int size;

	/** Runs on the game thread. */
	Doll(IsoPlayer player, Sona.Options options) {
		boolean right = options.dollCorner().endsWith("Right");
		boolean top = options.dollCorner().startsWith("top");
		this.player = player;
		this.size = IsoCamera.getScreenHeight(0) * options.dollSize() / 100;
		int middle = MARGIN + this.size * 3 / 8;
		this.x = IsoCamera.getScreenLeft(0) + (right ? IsoCamera.getScreenWidth(0) - middle : middle);
		int bottom = top ? MARGIN + this.size : IsoCamera.getScreenHeight(0) - MARGIN;
		this.y = Core.height - IsoCamera.getScreenTop(0) - bottom;

		ModelSlot slot = player.legsSprite.modelSlot;
		this.body.initModel(slot);
		Avatars.capture(this.body, true);
		slot.renderRefCount++;
		// Of the game's own preparations only these matter here. The others also belong to its helper threads.
		this.body.animPlayer = player.getAnimationPlayer();
		for (ModelInstanceRenderData part : this.body.getModelData()) {
			part.transformToParent(part.parent);
		}
		this.body.animPlayerAngle = right ? FRONT + SIDE : FRONT - SIDE;
		this.light(slot);
	}

	/** Replaces the light of the place by the one in the game's windows, so that the doll is visible at night. */
	private void light(ModelSlot slot) {
		this.body.alpha = this.body.ambientR = this.body.ambientG = this.body.ambientB = 1;
		EffectLight[] lights = this.body.effectLights;
		for (EffectLight light : lights) {
			light.clear();
		}
		float strength = 1.7F / 4;
		lights[0].set(this.body.x - 2, this.body.y - 2, this.body.z + 1, strength, strength, strength, 5000);
		lights[1].set(this.body.x + 2, this.body.y + 2, this.body.z + 1, strength, strength, strength, 5000);
		slot.model.model.setLightsInst(this.body, lights.length);
	}

	@Override
	public void render() {
		Sona.attempt(() -> {
			this.draw(this.size * (1 - 2 * AIR) / Avatars.height(this.player));
			return true;
		});
	}

	private void draw(float scale) {
		glPushClientAttrib(-1);
		glPushAttrib(GL_ALL_ATTRIB_BITS);
		glViewport(0, 0, Core.width, Core.height);
		glDepthRange(0, 1);
		glDepthMask(true);
		glClear(GL_DEPTH_BUFFER_BIT);
		glEnable(GL_BLEND);
		UIFBOStyle.instance.setupState();

		Core core = Core.getInstance();
		core.projectionMatrixStack.push(core.projectionMatrixStack.alloc()
				.setOrtho(0, Core.width, 0, Core.height, -10, 10)
				.translate(this.x, this.y + this.size * AIR, 0)
				.scale(-scale, scale, 1));
		core.modelViewMatrixStack.push(core.modelViewMatrixStack.alloc().rotationY(this.body.animPlayerAngle));
		for (ModelInstanceRenderData part : this.body.getModelData()) {
			part.modelInstance.targetDepth = 0.5F;
			part.RenderCharacter(this.body);
		}
		core.modelViewMatrixStack.pop();
		core.projectionMatrixStack.pop();

		glPopAttrib();
		glPopClientAttrib();
		Texture.lastTextureID = -1;
		SpriteRenderer.ringBuffer.restoreVbos = true;
		GLStateRenderThread.restore();
		UIFBOStyle.instance.setupState();
	}

	@Override
	public void postRender() {
		this.body.postRender();
	}
}
