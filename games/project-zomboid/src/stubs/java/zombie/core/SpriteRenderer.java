package zombie.core;

import zombie.core.textures.TextureDraw;

public final class SpriteRenderer {
	public static SpriteRenderer instance;
	public static SpriteRenderer.RingBuffer ringBuffer;

	public int getRenderStateIndex() {
		throw new AssertionError();
	}

	public TextureDraw drawGeneric(TextureDraw.GenericDrawer a) {
		throw new AssertionError();
	}

	public static final class RingBuffer {
		public boolean restoreVbos;
	}
}
