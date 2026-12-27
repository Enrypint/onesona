package zombie.core.skinnedmodel.model;

import zombie.characters.IsoGameCharacter;
import zombie.core.rendering.ShaderPropertyBlock;
import zombie.core.skinnedmodel.ModelManager;
import zombie.core.skinnedmodel.animation.AnimationPlayer;
import zombie.core.skinnedmodel.shader.Shader;
import zombie.core.textures.TextureDraw;

public final class ModelSlotRenderData extends TextureDraw.GenericDrawer {
	public ShaderPropertyBlock properties;
	public ModelInstance.EffectLight[] effectLights;
	public float alpha;
	public float ambientB;
	public float ambientG;
	public float ambientR;
	public float animPlayerAngle;
	public float x;
	public float y;
	public float z;
	public static Shader solidColor;
	public IsoGameCharacter character;
	public ModelManager.ModelSlot modelSlot;
	public AnimationPlayer animPlayer;

	public static ModelSlotRenderData alloc() {
		throw new AssertionError();
	}

	public void initModel(ModelManager.ModelSlot a) {
		throw new AssertionError();
	}

	public void postRender() {
		throw new AssertionError();
	}

	public ModelInstanceRenderDataList getModelData() {
		throw new AssertionError();
	}

	@Override
	public void render() {
		throw new AssertionError();
	}
}
