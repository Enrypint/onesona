package dev.sona;

import static java.lang.foreign.ValueLayout.ADDRESS;
import static java.lang.foreign.ValueLayout.JAVA_BOOLEAN;
import static java.lang.foreign.ValueLayout.JAVA_BYTE;
import static java.lang.foreign.ValueLayout.JAVA_FLOAT;
import static java.lang.foreign.ValueLayout.JAVA_INT;
import static java.lang.foreign.ValueLayout.JAVA_LONG;

import java.io.IOException;
import java.io.InputStream;
import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SymbolLookup;
import java.lang.invoke.MethodHandle;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.HexFormat;
import java.util.Locale;
import org.joml.Matrix3f;
import org.joml.Matrix4f;
import org.joml.Vector3f;
import org.joml.Vector4f;

/**
 * The engine's C interface for mods written in Java. `crates/sona-native/src/lib.rs` describes every function.
 *
 * One thread at a time may use it, in practice the render thread. Buffers in the results show the engine's own memory
 * and end with the next call for the same character.
 */
public final class Library {
	/** Kinds of characters. */
	public static final int ME = 0;
	public static final int PLAYER = 1;
	public static final int AVATAR = 2;
	/** How many bones a pose has, in the order of `crates/sona/src/human.rs`. A missing bone is null. */
	public static final int BONES = 55;

	private static final int VERSION = 1;
	private static final Matrix4f MISSING = new Matrix4f().scaling(Float.NaN);

	/** The same memory carries every matrix and layout, because each call reads its arguments before it returns. */
	private final MemorySegment bones = Arena.global().allocate(BONES * 64L, 16);
	private final MemorySegment matrix = Arena.global().allocate(64, 16);
	private final MemorySegment layout = Arena.global().allocate(44, 4);
	private final FloatBuffer boneFloats = floats(this.bones);
	private final FloatBuffer matrixFloats = floats(this.matrix);

	private final SymbolLookup symbols;
	private final MethodHandle version = this.bind("version", JAVA_INT);
	private final MethodHandle start = this.bind("start", JAVA_BOOLEAN, ADDRESS, ADDRESS);
	private final MethodHandle stop = this.bind("stop", null);
	private final MethodHandle tick = this.bind("tick", JAVA_INT);
	private final MethodHandle state = this.bind("state", ADDRESS);
	private final MethodHandle set = this.bind("set", JAVA_BOOLEAN, ADDRESS);
	private final MethodHandle toggle = this.bind("toggle", null, ADDRESS, JAVA_BOOLEAN);
	private final MethodHandle play = this.bind("play", null, ADDRESS);
	private final MethodHandle rig = this.bind("rig", JAVA_INT, ADDRESS, JAVA_FLOAT, JAVA_BOOLEAN, ADDRESS);
	private final MethodHandle add = this.bind("add", JAVA_INT, JAVA_INT, JAVA_INT, ADDRESS);
	private final MethodHandle remove = this.bind("remove", null, JAVA_INT);
	private final MethodHandle pose = this.bind("pose", ADDRESS, JAVA_INT, ADDRESS, ADDRESS, JAVA_FLOAT);
	private final MethodHandle write = this.bind("write", JAVA_BOOLEAN, JAVA_INT, ADDRESS, ADDRESS, ADDRESS, JAVA_LONG);
	private final MethodHandle model = this.bind("model", ADDRESS, JAVA_INT);
	private final MethodHandle bone = this.bind("bone", JAVA_BOOLEAN, JAVA_INT, JAVA_INT, ADDRESS);
	private final MethodHandle eyes = this.bind("eyes", JAVA_BOOLEAN, JAVA_INT, ADDRESS);
	private final MethodHandle trigger = this.bind("trigger", null, JAVA_INT, JAVA_INT, JAVA_FLOAT);
	private final MethodHandle stance = this.bind("stance", null, JAVA_INT, JAVA_FLOAT, JAVA_INT);
	private final MethodHandle speak = this.bind("speak", null, JAVA_INT, JAVA_FLOAT);
	private final MethodHandle wheelOpen = this.bind("wheel_open", JAVA_BOOLEAN);
	private final MethodHandle wheelPoint = this.bind("wheel_point", JAVA_INT, JAVA_FLOAT, JAVA_FLOAT);
	private final MethodHandle wheelView = this.bind("wheel_view", ADDRESS);
	private final MethodHandle wheelPicture = this.bind("wheel_picture", ADDRESS, JAVA_INT);
	private final MethodHandle wheelTryOn = this.bind("wheel_try_on", null, JAVA_INT);
	private final MethodHandle wheelPress = this.bind("wheel_press", null);
	private final MethodHandle wheelBack = this.bind("wheel_back", JAVA_BOOLEAN);
	private final MethodHandle wheelTurn = this.bind("wheel_turn", null, JAVA_INT);
	private final MethodHandle wheelRelease = this.bind("wheel_release", JAVA_BOOLEAN);
	private final MethodHandle wheelClose = this.bind("wheel_close", null);
	private final MethodHandle listen = this.bind("listen", null, ADDRESS);
	private final MethodHandle join = this.bind("join", null, ADDRESS);
	private final MethodHandle leave = this.bind("leave", null);

	/** What the game can report. The first four are events, the others last from 1 until 0. */
	public enum Trigger { DAMAGED, DYING, ATTACKING, KILLING, DEAD, LOW_HEALTH, BURNING, SLEEPING }

	/** What the bones do that the game leaves to the avatar. */
	public enum Posture { UPRIGHT, AIRBORNE, ON_FOURS, SITTING }

	public enum Alpha { OPAQUE, CUTOUT, BLENDED }

	public enum Shading { LIT, TOON, UNLIT }

	/** A posed character. The mod has to fetch the {@link Model} again when the number of `model` changes. `look` changes with the draws. */
	public record Frame(long model, int vertexCount, int drawCount, int look, MemorySegment memory) {
		/** Position, normal and texture coordinates of every vertex, 32 bytes each. */
		public ByteBuffer vertices() {
			return bytes(this.memory, 8, this.vertexCount * 32L);
		}

		public Draw draw(int index) {
			MemorySegment draw = this.memory.get(ADDRESS, 16).reinterpret(this.drawCount * 16L).asSlice(index * 16L, 16);
			return new Draw(draw.get(JAVA_INT, 0), draw.get(JAVA_INT, 4), draw.get(JAVA_INT, 8), draw.get(JAVA_INT, 12));
		}
	}

	/** A run of indices with one material. `views` combines the numbers from `docs/adding-a-game.md`. */
	public record Draw(int firstIndex, int indexCount, int material, int views) {
	}

	/** Everything about an avatar that does not move. Indices are 32-bit integers. */
	public record Model(ByteBuffer indices, Material[] materials, Image[] images) {
	}

	/** Colours are sRGB. Textures are positions in {@link Model#images}, or -1. */
	public record Material(
		Vector4f color, Vector3f emissive, float cutoff, int texture, int emissiveTexture, Alpha alpha, boolean doubleSided, Shading shading
	) {
	}

	/** Four bytes per pixel, red first, from the top row down. */
	public record Image(int width, int height, ByteBuffer pixels) {
	}

	/** Where the attributes are inside one vertex of the game, in bytes, or -1. */
	public record Layout(int stride, int position, int normal, int uv, int color, int light, int overlay) {
	}

	private Library(SymbolLookup symbols) {
		// Comes before `super`, because the functions above are looked up in it.
		this.symbols = symbols;
		super();
	}

	/**
	 * Unpacks the library from the mod's jar into `cache` and starts it for a game such as `minecraft`.
	 *
	 * @throws IllegalStateException when Sona cannot run on this computer, with a message for the player
	 */
	public static Library start(String game, Path cache) {
		Library library;
		try {
			library = new Library(SymbolLookup.libraryLookup(unpack(cache), Arena.global()));
		} catch (IOException | IllegalArgumentException error) {
			throw new IllegalStateException("The Sona library cannot be loaded from " + cache, error);
		}
		if (call(() -> (int) library.version.invokeExact()) != VERSION) {
			throw new IllegalStateException("The Sona library belongs to another version of this mod");
		}
		if (!call(() -> (boolean) library.start.invokeExact(text(game), MemorySegment.NULL))) {
			throw new IllegalStateException("Sona cannot use its folder for avatars and settings");
		}
		return library;
	}

	public void stop() {
		run(() -> { this.stop.invokeExact(); });
	}

	public int tick() {
		return call(() -> (int) this.tick.invokeExact());
	}

	public String state() {
		return call(() -> (MemorySegment) this.state.invokeExact()).reinterpret(Long.MAX_VALUE).getString(0);
	}

	/** Returns false when the engine does not understand the patch. */
	public boolean set(String patch) {
		return call(() -> (boolean) this.set.invokeExact(text(patch)));
	}

	public void toggle(String name, boolean on) {
		run(() -> { this.toggle.invokeExact(text(name), on); });
	}

	/** Plays a reaction as if its event had happened, or starts and ends its state. */
	public void play(String name) {
		run(() -> { this.play.invokeExact(text(name)); });
	}

	public int rig(Matrix3f axes, float metersPerUnit, boolean followJoints, Matrix4f[] rest) {
		MemorySegment directions = Arena.ofAuto().allocate(36, 4);
		axes.get(floats(directions));
		this.fill(rest);
		return call(() -> (int) this.rig.invokeExact(directions, metersPerUnit, followJoints, this.bones));
	}

	/** `name` is null for {@link #ME}. */
	public int add(int rig, int kind, String name) {
		MemorySegment text = name == null ? MemorySegment.NULL : text(name);
		return call(() -> (int) this.add.invokeExact(rig, kind, text));
	}

	public void remove(int character) {
		run(() -> { this.remove.invokeExact(character); });
	}

	/**
	 * Bones that are null move by themselves, as {@link #stance} says, and without a pose all of them do. Returns null when
	 * the character wears nothing that is ready.
	 */
	public Frame pose(int character, Matrix4f[] pose, Matrix4f root, float seconds) {
		if (pose != null) {
			this.fill(pose);
		}
		root.get(this.matrixFloats);
		MemorySegment bones = pose == null ? MemorySegment.NULL : this.bones;
		MemorySegment frame = call(() -> (MemorySegment) this.pose.invokeExact(character, bones, this.matrix, seconds)).reinterpret(40);
		return frame.address() == 0
				? null : new Frame(frame.get(JAVA_LONG, 0), frame.get(JAVA_INT, 24), frame.get(JAVA_INT, 28), frame.get(JAVA_INT, 32), frame);
	}

	/** Writes the vertices of the last pose in the game's own layout, in white. */
	public void write(int character, Layout layout, Matrix4f transform, int light, int overlay, ByteBuffer target) {
		int white = -1;
		int[] fields = {
			layout.stride, layout.position, layout.normal, 1, layout.uv,
			layout.color, white, layout.light, light, layout.overlay, overlay
		};
		MemorySegment.copy(fields, 0, this.layout, JAVA_INT, 0, fields.length);
		transform.get(this.matrixFloats);
		MemorySegment out = MemorySegment.ofBuffer(target);
		call(() -> (boolean) this.write.invokeExact(character, this.layout, this.matrix, out, out.byteSize()));
	}

	public Model model(int character) {
		MemorySegment model = call(() -> (MemorySegment) this.model.invokeExact(character)).reinterpret(40);
		MemorySegment materials = model.get(ADDRESS, 8).reinterpret(model.get(JAVA_INT, 28) * 56L);
		MemorySegment images = model.get(ADDRESS, 16).reinterpret(model.get(JAVA_INT, 32) * 16L);
		return new Model(
				bytes(model, 0, model.get(JAVA_INT, 24) * 4L),
				materials.elements(MemoryLayout.sequenceLayout(56, JAVA_BYTE)).map(Library::material).toArray(Material[]::new),
				images.elements(MemoryLayout.sequenceLayout(16, JAVA_BYTE)).map(Library::image).toArray(Image[]::new));
	}

	/** Where the avatar's bone is, relative to the feet. Returns null when the avatar lacks it. */
	public Matrix4f bone(int character, int bone) {
		boolean known = call(() -> (boolean) this.bone.invokeExact(character, bone, this.matrix));
		return known ? new Matrix4f(this.matrixFloats) : null;
	}

	/** The way from the head's joint to the eyes while the avatar looks ahead. Returns null when nobody can tell. */
	public Vector3f eyes(int character) {
		boolean known = call(() -> (boolean) this.eyes.invokeExact(character, this.matrix));
		return known ? new Vector3f(this.matrixFloats) : null;
	}

	public void trigger(int character, Trigger trigger, float value) {
		run(() -> { this.trigger.invokeExact(character, trigger.ordinal(), value); });
	}

	/** `speed` is in metres per second along the ground. */
	public void stance(int character, float speed, Posture posture) {
		run(() -> { this.stance.invokeExact(character, speed, posture.ordinal()); });
	}

	/** Opens the mouth, from 0 to 1, until the next call. */
	public void speak(int character, float loudness) {
		run(() -> { this.speak.invokeExact(character, loudness); });
	}

	/** Returns false when the worn avatar has nothing to choose. */
	public boolean openWheel() {
		return call(() -> (boolean) this.wheelOpen.invokeExact());
	}

	/** The point is measured from the middle, right and down, in halves of the picture's size. The result changes with the wheel. */
	public int pointAtWheel(float x, float y) {
		return call(() -> (int) this.wheelPoint.invokeExact(x, y));
	}

	/** JSON, or `null` in it when the wheel is gone. */
	public String wheelView() {
		return call(() -> (MemorySegment) this.wheelView.invokeExact()).reinterpret(Long.MAX_VALUE).getString(0);
	}

	/** The ring as a white square of `size` pixels. Returns null when the wheel is gone. */
	public Image wheelPicture(int size) {
		MemorySegment picture = call(() -> (MemorySegment) this.wheelPicture.invokeExact(size)).reinterpret(16);
		return picture.address() == 0 ? null : image(picture);
	}

	/** Dresses a character as the avatar would look after a click, without saving it. */
	public void tryOnFromWheel(int character) {
		run(() -> { this.wheelTryOn.invokeExact(character); });
	}

	public void pressWheel() {
		run(() -> { this.wheelPress.invokeExact(); });
	}

	/** Returns false when there is no opened group to leave. */
	public boolean backOnWheel() {
		return call(() -> (boolean) this.wheelBack.invokeExact());
	}

	public void turnWheel(int pages) {
		run(() -> { this.wheelTurn.invokeExact(pages); });
	}

	/** The player let go of the key. Returns whether the wheel stays open. */
	public boolean releaseWheel() {
		return call(() -> (boolean) this.wheelRelease.invokeExact());
	}

	public void closeWheel() {
		run(() -> { this.wheelClose.invokeExact(); });
	}

	public void listen(Matrix4f camera) {
		camera.get(this.matrixFloats);
		run(() -> { this.listen.invokeExact(this.matrix); });
	}

	public void join(String player) {
		run(() -> { this.join.invokeExact(text(player)); });
	}

	public void leave() {
		run(() -> { this.leave.invokeExact(); });
	}

	private interface Call<T> {
		T run() throws Throwable;
	}

	/** Needs braces around the call. Without them Java takes it for one that returns something, and the handle refuses. */
	private interface Action {
		void run() throws Throwable;
	}

	private static <T> T call(Call<T> call) {
		try {
			return call.run();
		} catch (Throwable error) {
			throw new IllegalStateException("The Sona library was called the wrong way", error);
		}
	}

	private static void run(Action action) {
		call(() -> {
			action.run();
			return null;
		});
	}

	private MethodHandle bind(String name, MemoryLayout result, MemoryLayout... arguments) {
		FunctionDescriptor type = result == null ? FunctionDescriptor.ofVoid(arguments) : FunctionDescriptor.of(result, arguments);
		return Linker.nativeLinker().downcallHandle(this.symbols.findOrThrow("sona_" + name), type);
	}

	/**
	 * Copies the library out of the jar, so that whoever trusts the jar knows all of the mod. The folder is named after
	 * its hash, since a running game locks the file on Windows.
	 */
	private static Path unpack(Path cache) throws IOException {
		String os = System.getProperty("os.name").toLowerCase(Locale.ROOT);
		String platform = (os.contains("win") ? "windows" : os.contains("mac") ? "macos" : "linux")
				+ (System.getProperty("os.arch").equals("aarch64") ? "-arm64" : "-x64");
		String name = System.mapLibraryName("sona_native");
		try (InputStream input = Library.class.getResourceAsStream("/natives/" + platform + "/" + name)) {
			if (input == null) {
				throw new IllegalStateException("This mod has no Sona library for " + platform);
			}
			byte[] bytes = input.readAllBytes();
			String hash = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes), 0, 8);
			Path file = cache.resolve(hash).resolve(name);
			if (!Files.exists(file)) {
				Files.createDirectories(file.getParent());
				Path draft = Files.createTempFile(file.getParent(), "sona", ".tmp");
				Files.write(draft, bytes);
				Files.move(draft, file);
			}
			return file.toAbsolutePath();
		} catch (NoSuchAlgorithmException error) {
			throw new AssertionError(error);
		}
	}

	private static Material material(MemorySegment from) {
		return new Material(
				new Vector4f(from.get(JAVA_FLOAT, 0), from.get(JAVA_FLOAT, 4), from.get(JAVA_FLOAT, 8), from.get(JAVA_FLOAT, 12)),
				new Vector3f(from.get(JAVA_FLOAT, 16), from.get(JAVA_FLOAT, 20), from.get(JAVA_FLOAT, 24)),
				from.get(JAVA_FLOAT, 28), from.get(JAVA_INT, 32), from.get(JAVA_INT, 36),
				Alpha.values()[from.get(JAVA_INT, 44)], from.get(JAVA_INT, 48) != 0, Shading.values()[from.get(JAVA_INT, 52)]);
	}

	private static Image image(MemorySegment from) {
		int width = from.get(JAVA_INT, 8);
		int height = from.get(JAVA_INT, 12);
		return new Image(width, height, bytes(from, 0, width * height * 4L));
	}

	private void fill(Matrix4f[] bones) {
		for (int bone = 0; bone < BONES; bone++) {
			(bones[bone] == null ? MISSING : bones[bone]).get(bone * 16, this.boneFloats);
		}
	}

	private static MemorySegment text(String text) {
		return Arena.ofAuto().allocateFrom(text);
	}

	/** The memory that a struct points to. */
	private static ByteBuffer bytes(MemorySegment struct, long pointer, long size) {
		return struct.get(ADDRESS, pointer).reinterpret(size).asByteBuffer().order(ByteOrder.nativeOrder());
	}

	private static FloatBuffer floats(MemorySegment segment) {
		return segment.asByteBuffer().order(ByteOrder.nativeOrder()).asFloatBuffer();
	}
}
