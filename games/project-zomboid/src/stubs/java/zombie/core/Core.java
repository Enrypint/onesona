package zombie.core;

import zombie.core.opengl.MatrixStack;

public final class Core {
	public MatrixStack modelViewMatrixStack;
	public MatrixStack projectionMatrixStack;
	public static int height;
	public static int width;

	public static Core getInstance() {
		throw new AssertionError();
	}
}
