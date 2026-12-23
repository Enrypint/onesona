package dev.sona.zomboid;

import static org.lwjgl.opengl.GL11.*;
import static org.lwjgl.opengl.GL13.GL_TEXTURE0;
import static org.lwjgl.opengl.GL13.GL_TEXTURE1;
import static org.lwjgl.opengl.GL13.glActiveTexture;
import static org.lwjgl.opengl.GL14.GL_GENERATE_MIPMAP;
import static org.lwjgl.opengl.GL15.*;
import static org.lwjgl.opengl.GL20.*;

import dev.sona.Library;
import dev.sona.Library.Alpha;
import java.nio.ByteBuffer;
import java.util.HashMap;
import java.util.Map;
import org.joml.Matrix4f;
import org.joml.Vector3f;
import org.joml.Vector4f;
import zombie.core.Core;
import zombie.core.ShaderHelper;
import zombie.core.rendering.ShaderPropertyBlock;
import zombie.core.skinnedmodel.model.ModelSlotRenderData;
import zombie.core.textures.Texture;

/** Draws avatars with OpenGL 2.1, which is all that the game asks for on macOS. */
final class Painter {
	private static final int LIGHTS = 5;
	/** The view of the engine that shows the whole avatar. */
	private static final int FULL = 1;
	/** Follows the engine's three kinds of shading. */
	private static final int OUTLINE = 3;

	private static final String VERTEX_SHADER = """
			#version 120
			attribute vec3 position;
			attribute vec3 normal;
			attribute vec2 uv;
			uniform mat4 place;
			uniform float depth;
			varying vec3 facing;
			varying vec2 spot;

			void main() {
				gl_Position = place * vec4(position, 1.0);
				gl_Position.z += depth * gl_Position.w;
				facing = normal;
				spot = uv;
			}
			""";

	/** Lit materials follow the game's `basicEffect`, so that avatars and survivors look alike in the same light. */
	private static final String FRAGMENT_SHADER = """
			#version 120
			uniform sampler2D paint;
			uniform sampler2D glow;
			uniform vec4 color;
			uniform vec3 emissive;
			uniform float cutoff;
			uniform bool blended;
			uniform float alpha;
			uniform int shading;
			uniform vec3 around;
			uniform vec3 directions[5];
			uniform vec3 colors[5];
			varying vec3 facing;
			varying vec2 spot;

			void main() {
				vec4 surface = texture2D(paint, spot) * color;
				if (surface.a < cutoff) discard;
				vec3 normal = normalize(gl_FrontFacing ? facing : -facing);
				vec3 light = shading == 2 ? around : around * 0.45;
				if (shading < 2) {
					for (int i = 0; i < 5; i++) {
						float reach = dot(normal, directions[i]);
						light += colors[i] * (shading == 1 ? 0.6 * smoothstep(-0.05, 0.15, reach) : max(reach, 0.0));
					}
				}
				vec3 seen = shading == 3 ? color.rgb : surface.rgb * min(light, 1.0) + emissive * texture2D(glow, spot).rgb;
				gl_FragColor = vec4(seen, (blended ? surface.a : 1.0) * alpha);
			}
			""";

	private static final Map<Long, Model> MODELS = new HashMap<>();
	private static final Map<String, Integer> UNIFORMS = new HashMap<>();
	private static int program;
	/** Stands in for missing textures. */
	private static int white;

	private Painter() {
	}

	/** An avatar's indices and textures on the graphics card, shared by all who wear it. */
	static final class Model {
		final long number;
		private final Library.Material[] materials;
		private final int indices = glGenBuffers();
		private final int[] textures;
		private int users;

		Model(long number, Library.Model model) {
			this.number = number;
			this.materials = model.materials();
			glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, this.indices);
			glBufferData(GL_ELEMENT_ARRAY_BUFFER, model.indices(), GL_STATIC_DRAW);
			glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, 0);
			this.textures = new int[model.images().length];
			for (int i = 0; i < this.textures.length; i++) {
				Library.Image image = model.images()[i];
				this.textures[i] = texture(image.width(), image.height(), image.pixels());
			}
		}

		private int textureOf(int image) {
			return image < 0 ? white : this.textures[image];
		}
	}

	/** What shines on a body, in the body's own space. */
	record Light(float[] around, float[] directions, float[] colors) {
		static Light in(ModelSlotRenderData slot) {
			return new Light(
					new float[] {slot.ambientR, slot.ambientG, slot.ambientB},
					list(slot.properties, "LightDirection"), list(slot.properties, "LightColour"));
		}

		/** Windows have the two lamps that the sky puts next to everybody outdoors. */
		static Light ofWindow(float angle) {
			float[] directions = new float[LIGHTS * 3];
			float[] colors = new float[LIGHTS * 3];
			for (int i = 0; i < 2; i++) {
				float side = i == 0 ? -2F / 3F : 2F / 3F;
				directions[i * 3] = -side * (float) (Math.cos(angle) + Math.sin(angle));
				directions[i * 3 + 1] = 1F / 3F;
				directions[i * 3 + 2] = side * (float) (Math.cos(angle) - Math.sin(angle));
				colors[i * 3] = colors[i * 3 + 1] = colors[i * 3 + 2] = 1.7F / 4F;
			}
			return new Light(new float[] {1, 1, 1}, directions, colors);
		}

		private static float[] list(ShaderPropertyBlock properties, String name) {
			org.lwjgl.util.vector.Vector3f[] vectors = properties.GetParameter(name).GetVector3Array();
			float[] list = new float[LIGHTS * 3];
			for (int i = 0; i < LIGHTS; i++) {
				list[i * 3] = vectors[i].x;
				list[i * 3 + 1] = vectors[i].y;
				list[i * 3 + 2] = vectors[i].z;
			}
			return list;
		}
	}

	/** The highest vertex. */
	static float top(Library.Frame frame) {
		ByteBuffer vertices = frame.vertices();
		float top = 0;
		for (int vertex = 0; vertex < frame.vertexCount(); vertex++) {
			top = Math.max(top, vertices.getFloat(vertex * 32 + 4));
		}
		return top;
	}

	/** Gives out a model for `character`, who wears the avatar with this number. */
	static Model model(Library library, int character, long number) {
		Model model = MODELS.computeIfAbsent(number, key -> new Model(key, library.model(character)));
		model.users++;
		return model;
	}

	/** Takes back a model, or nothing. */
	static void release(Model model) {
		if (model != null && --model.users == 0) {
			MODELS.remove(model.number);
			glDeleteBuffers(model.indices);
			glDeleteTextures(model.textures);
		}
	}

	static void fill(int buffer, ByteBuffer vertices) {
		glBindBuffer(GL_ARRAY_BUFFER, buffer);
		glBufferData(GL_ARRAY_BUFFER, vertices, GL_STREAM_DRAW);
		glBindBuffer(GL_ARRAY_BUFFER, 0);
	}

	/**
	 * Draws a body with the game's current camera.
	 *
	 * @param depth where the game sorts the body among walls and furniture, 0.5 being where it is
	 * @param outline the colour of a silhouette to draw instead, or null
	 */
	static void paint(Model model, int buffer, Library.Draw[] draws, float depth, float alpha, Light light, Vector4f outline) {
		if (program == 0) {
			program = build();
		}
		Core core = Core.getInstance();
		Matrix4f place = core.projectionMatrixStack.peek().mul(core.modelViewMatrixStack.peek(), new Matrix4f());
		glUseProgram(program);
		glUniformMatrix4fv(uniform("place"), false, place.get(new float[16]));
		glUniform1f(uniform("depth"), 2 * depth - 1);
		glUniform1f(uniform("alpha"), alpha);
		glUniform3fv(uniform("around"), light.around);
		glUniform3fv(uniform("directions"), light.directions);
		glUniform3fv(uniform("colors"), light.colors);
		glUniform1i(uniform("paint"), 0);
		glUniform1i(uniform("glow"), 1);

		glBindBuffer(GL_ARRAY_BUFFER, buffer);
		glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, model.indices);
		// The game leaves the texture coordinates of its last body or item on, which belong to a shorter buffer.
		glDisableVertexAttribArray(3);
		glDisableVertexAttribArray(4);
		for (int attribute = 0; attribute < 3; attribute++) {
			glEnableVertexAttribArray(attribute);
			glVertexAttribPointer(attribute, attribute == 2 ? 2 : 3, GL_FLOAT, false, 32, attribute * 12L);
		}
		glEnable(GL_DEPTH_TEST);
		glDepthFunc(GL_LESS);
		glCullFace(GL_BACK);
		// The game mirrors bodies in some of its cameras.
		glFrontFace(place.determinant3x3() > 0 ? GL_CCW : GL_CW);
		for (boolean blended : new boolean[] {false, true}) {
			for (Library.Draw draw : draws) {
				Library.Material material = model.materials[draw.material()];
				if ((draw.views() & FULL) != 0 && material.alpha() == Alpha.BLENDED == blended) {
					use(model, material, outline);
					glDrawElements(GL_TRIANGLES, draw.indexCount(), GL_UNSIGNED_INT, draw.firstIndex() * 4L);
				}
			}
		}

		glFrontFace(GL_CCW);
		for (int attribute = 0; attribute < 3; attribute++) {
			glDisableVertexAttribArray(attribute);
		}
		glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, 0);
		glBindBuffer(GL_ARRAY_BUFFER, 0);
		glActiveTexture(GL_TEXTURE1);
		glBindTexture(GL_TEXTURE_2D, 0);
		glActiveTexture(GL_TEXTURE0);
		Texture.lastTextureID = -1;
		ShaderHelper.forgetCurrentlyBound();
		ShaderHelper.glUseProgramObjectARB(0);
	}

	private static void use(Model model, Library.Material material, Vector4f outline) {
		Vector4f color = outline == null ? material.color() : outline;
		Vector3f emissive = material.emissive();
		glUniform4f(uniform("color"), color.x, color.y, color.z, color.w);
		glUniform3f(uniform("emissive"), emissive.x, emissive.y, emissive.z);
		glUniform1f(uniform("cutoff"), material.cutoff());
		glUniform1i(uniform("blended"), material.alpha() == Alpha.BLENDED ? 1 : 0);
		glUniform1i(uniform("shading"), outline == null ? material.shading().ordinal() : OUTLINE);
		glActiveTexture(GL_TEXTURE1);
		glBindTexture(GL_TEXTURE_2D, model.textureOf(material.emissiveTexture()));
		glActiveTexture(GL_TEXTURE0);
		glBindTexture(GL_TEXTURE_2D, model.textureOf(material.texture()));
		if (material.doubleSided()) {
			glDisable(GL_CULL_FACE);
		} else {
			glEnable(GL_CULL_FACE);
		}
	}

	private static int texture(int width, int height, ByteBuffer pixels) {
		int texture = glGenTextures();
		glBindTexture(GL_TEXTURE_2D, texture);
		glTexParameteri(GL_TEXTURE_2D, GL_GENERATE_MIPMAP, GL_TRUE);
		glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR_MIPMAP_LINEAR);
		glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
		glPixelStorei(GL_UNPACK_ALIGNMENT, 4);
		glPixelStorei(GL_UNPACK_ROW_LENGTH, 0);
		glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, width, height, 0, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
		glBindTexture(GL_TEXTURE_2D, 0);
		return texture;
	}

	private static int build() {
		int program = glCreateProgram();
		glAttachShader(program, shader(GL_VERTEX_SHADER, VERTEX_SHADER));
		glAttachShader(program, shader(GL_FRAGMENT_SHADER, FRAGMENT_SHADER));
		glBindAttribLocation(program, 0, "position");
		glBindAttribLocation(program, 1, "normal");
		glBindAttribLocation(program, 2, "uv");
		glLinkProgram(program);
		if (glGetProgrami(program, GL_LINK_STATUS) == GL_FALSE) {
			throw new IllegalStateException("The graphics driver rejects the avatar shader: " + glGetProgramInfoLog(program));
		}
		white = texture(1, 1, ByteBuffer.allocateDirect(4).putInt(0, -1));
		return program;
	}

	/** Mistakes come to light when the program is linked. */
	private static int shader(int kind, String source) {
		int shader = glCreateShader(kind);
		glShaderSource(shader, source);
		glCompileShader(shader);
		return shader;
	}

	private static int uniform(String name) {
		return UNIFORMS.computeIfAbsent(name, key -> glGetUniformLocation(program, key));
	}
}
