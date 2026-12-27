package zombie.core.textures;

public final class TextureDraw {
	public static abstract class GenericDrawer {
		public abstract void render();

		public void postRender() {
			throw new AssertionError();
		}
	}
}
