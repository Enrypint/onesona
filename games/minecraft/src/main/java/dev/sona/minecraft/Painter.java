package dev.sona.minecraft;

import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.blaze3d.vertex.DefaultVertexFormat;
import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.blaze3d.vertex.VertexFormat;
import com.mojang.blaze3d.vertex.VertexFormatElement;
import com.mojang.renderpearl.api.buffers.GpuBuffer;
import com.mojang.renderpearl.api.buffers.GpuBufferSlice;
import com.mojang.renderpearl.api.commands.RenderPass;
import com.mojang.renderpearl.api.pipeline.IndexType;
import com.mojang.renderpearl.api.pipeline.PrimitiveTopology;
import dev.sona.Library;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Consumer;
import java.util.function.Predicate;
import net.fabricmc.fabric.api.client.rendering.v1.FeatureRendererRegistry;
import net.fabricmc.fabric.api.client.rendering.v1.SubmitRenderPhases;
import net.minecraft.client.Minecraft;
import net.minecraft.client.model.EntityModel;
import net.minecraft.client.model.HeadedModel;
import net.minecraft.client.model.HumanoidModel;
import net.minecraft.client.model.player.PlayerModel;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.MappableRingBuffer;
import net.minecraft.client.renderer.StagedVertexBuffer;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.entity.state.HumanoidRenderState;
import net.minecraft.client.renderer.entity.state.LivingEntityRenderState;
import net.minecraft.client.renderer.feature.FeatureFrameContext;
import net.minecraft.client.renderer.feature.FeatureRenderer;
import net.minecraft.client.renderer.feature.FeatureRendererType;
import net.minecraft.client.renderer.feature.submit.TranslucentSubmit;
import net.minecraft.client.renderer.oit.OitStage;
import net.minecraft.client.renderer.rendertype.PreparedRenderType;
import net.minecraft.client.renderer.rendertype.RenderType;
import net.minecraft.client.renderer.texture.OverlayTexture;
import net.minecraft.client.renderer.texture.TextureResources;
import net.minecraft.resources.Identifier;
import net.minecraft.util.ARGB;
import net.minecraft.util.Mth;
import net.minecraft.world.phys.Vec3;
import org.joml.Matrix4f;
import org.joml.Vector3f;
import org.joml.Vector4f;
import org.jspecify.annotations.Nullable;

/**
 * Draws avatars. Together with {@link Mesh}, this is all code that depends on how Minecraft renders.
 *
 * <p>The engine writes its vertices into our own buffers, and vanilla's render types draw them. That keeps the light, fog,
 * transparency and shader packs that every other mob has.
 */
public final class Painter implements FeatureRenderer<Painter.Part> {
	private static final FeatureRendererType<Part> TYPE = FeatureRendererType.create("Sona Avatar");
	/** Bits of the engine's `Draw.views`. */
	private static final int BODY = 1;
	static final int HEADLESS = 2;
	static final int ARMS = 4;
	private static final int LEFT_ARM = 8;
	private static final int RIGHT_ARM = 16;
	/** Pixels from the shoulder to the wrist of Minecraft's arms. */
	private static final float WRIST = 10;
	/** How tall mobs are whose items have the usual size. */
	private static final float PERSON = 1.8F;
	private static final Vector4f WHITE = new Vector4f(1);
	/** The game cuts holes before it multiplies with this color, so that everything it draws becomes opaque. */
	private static final Vector4f OPAQUE = new Vector4f(1, 1, 1, 256);

	/** One material of an avatar, ready to be drawn. */
	record Part(Copy copy, GpuBuffer indices, RenderType type, Vector4f color, Library.Draw draw) implements TranslucentSubmit {
		@Override
		public FeatureRendererType<Part> featureType() {
			return TYPE;
		}

		@Override
		public float distanceToCameraSq() {
			return TranslucentSubmit.computeDistanceToCameraSq(this.copy.transform);
		}
	}

	/** The vertices of an avatar at one place. They are written when the first part needs them. */
	private static final class Copy {
		private final Character character;
		private final int vertexCount;
		private final Matrix4f transform;
		private final int light;
		private final int overlay;
		private @Nullable VertexFormat format;
		private @Nullable GpuBuffer vertices;

		private Copy(Character character, int vertexCount, Matrix4f transform, int light, int overlay) {
			this.character = character;
			this.vertexCount = vertexCount;
			this.transform = transform;
			this.light = light;
			this.overlay = overlay;
		}

		/** Shader packs ask for longer vertices, and outlines for shorter ones. */
		private GpuBuffer vertices(VertexFormat format) {
			if (!format.equals(this.format)) {
				this.format = format;
				this.vertices = this.character.upload(format, this.vertexCount, target ->
						Sona.engine().write(this.character.id(), LAYOUTS.computeIfAbsent(format, Painter::layout), this.transform, this.light, this.overlay, target));
			}
			return this.vertices;
		}
	}

	private record Draw(PreparedRenderType type, StagedVertexBuffer.ExecuteInfo info) {
	}

	private static final Map<VertexFormat, Library.Layout> LAYOUTS = new HashMap<>();
	private static boolean inPicture;

	private final List<List<Draw>> groups = new ArrayList<>();

	private Painter() {
	}

	static void register() {
		FeatureRendererRegistry.register(TYPE, Painter::new);
	}

	/**
	 * Menus draw people into a picture first and then the picture on the screen. Seen from far, the edges of holes in a texture
	 * are half transparent, as in fur. The world does not care, but the picture would let it shine through.
	 */
	public static void drawPicture(Runnable draw) {
		inPicture = true;
		try {
			draw.run();
		} finally {
			inPicture = false;
		}
	}

	/**
	 * Draws an avatar instead of `model`, which has to be posed. Returns false when the model should be drawn after all.
	 *
	 * @param vanilla what the model would be drawn with: solid, see-through for invisible team mates, or only an outline
	 * @param local   from the space of the model to the entity's position in the world
	 */
	public static boolean drawBody(
			Avatars.Worn worn, LivingEntityRenderState state, EntityModel<?> model, PoseStack poses, SubmitNodeCollector out,
			RenderType vanilla, int light, int overlay, int tint, Matrix4f local
	) {
		Character character = worn.character;
		HumanoidModel<?> human = Pose.isHuman(model) ? (HumanoidModel<?>) model : null;
		if (worn.movement != null) {
			character.move(worn.movement);
		}
		if (human == null && !(character.isReady() && character.height() > 0)) {
			return false;
		}
		boolean ownHeight = Sona.state().settings().height().equals("own");
		Matrix4f place = human == null ? Pose.toModel(local, worn.movement.height() / character.height())
				: Pose.toModel(human, ownHeight ? state.ageScale : 1);
		Matrix4f root = Sona.world(new Vec3(state.x, state.y, state.z), local).mul(place);
		Library.Frame frame = pose(worn, state, human, root);
		Mesh mesh = frame == null ? null : Mesh.of(frame.model(), character);
		if (mesh == null) {
			return worn.movement == null || worn.fromInside();
		}
		Vector3f head = joint(character, Pose.HEAD, place);
		if (human == null) {
			worn.height = worn.movement.height() / PERSON;
		} else if (head != null) {
			worn.height = Pose.heightRatio(head.y, human.head.y / 16);
		}
		Vector3f hips = joint(character, Pose.HIPS, place);
		if (worn.fromInside()) {
			if (head == null) {
				return true;
			}
			Vector3f eyes = character.eyes();
			FirstPerson.align(place, worn.height, joint(character, Pose.HEAD, new Matrix4f()), eyes == null ? 0 : -eyes.y, poses);
			worn.height = 1;
		} else if (human != null && hips != null && state instanceof HumanoidRenderState humanoid && humanoid.isPassenger) {
			// Sits down where the model sits, whatever the length of the legs.
			place.translateLocal(0, Pose.hips(human) - hips.y, 0);
		}
		worn.place = place;
		worn.frame = frame;

		Copy copy = new Copy(character, frame.vertexCount(), poses.last().pose().mul(place, new Matrix4f()), light, overlay);
		boolean ghost = ARGB.alpha(tint) != 255;
		if (!vanilla.isOutline()) {
			submit(out, copy, mesh, frame, worn.fromInside() ? HEADLESS : BODY, ghost ? new Vector4f(1, 1, 1, ARGB.alpha(tint) / 255F) : null);
		}
		if (state.outlineColor != 0) {
			Copy silhouette = new Copy(character, frame.vertexCount(), copy.transform, light, overlay);
			Vector4f color = ARGB.vector4fFromARGB32(state.outlineColor);
			forEachDraw(frame, BODY, draw -> mesh.materials.get(draw.material()).skin().outline().ifPresent(
					type -> out.submitCustom(SubmitRenderPhases.OUTLINE, new Part(silhouette, mesh.indices, type, color, draw))));
		}
		return true;
	}

	/** `human` is null for mobs whose model has no human body. Of them, the avatar only copies where they look. */
	private static Library.@Nullable Frame pose(
			Avatars.Worn worn, LivingEntityRenderState state, @Nullable HumanoidModel<?> human, Matrix4f root
	) {
		if (worn.movement == null) {
			return Sona.inMenu(() -> worn.character.idle(root));
		}
		return human == null ? worn.character.pose(Pose.StandIn.MODEL, Pose.look(state.yRot, state.xRot), root)
				: worn.character.pose(human, worn.movement.own((HumanoidRenderState) state), root);
	}

	/** Draws the local player's arm where vanilla would draw `arm`. Returns false when there is no avatar. */
	public static boolean drawArm(PlayerModel model, boolean left, PoseStack poses, SubmitNodeCollector out, int light) {
		LocalPlayer player = Minecraft.getInstance().player;
		if (!Sona.running() || player == null) {
			return false;
		}
		float partialTicks = Minecraft.getInstance().getDeltaTracker().getGameTimeDeltaPartialTick(true);
		float bodyRot = Mth.rotLerp(partialTicks, player.yBodyRotO, player.yBodyRot);
		model.resetPose();
		// Nobody sees the head here, but the doll shows how its ears swing.
		model.head.yRot = (float) Math.toRadians(Mth.wrapDegrees(player.getViewYRot(partialTicks) - bodyRot));
		model.head.xRot = (float) Math.toRadians(player.getViewXRot(partialTicks));
		model.leftArm.zRot = -0.1F;
		model.rightArm.zRot = 0.1F;
		Character me = Avatars.me();
		Matrix4f body = new Matrix4f().rotateY((float) Math.toRadians(-bodyRot)).mul(Pose.AXES);
		Library.Frame frame = me.pose(model, Pose.of(model, Set.of()), Sona.world(player.getPosition(partialTicks), body));
		Mesh mesh = frame == null ? null : Mesh.of(frame.model(), me);
		Vector3f hand = joint(me, left ? Pose.LEFT_HAND : Pose.RIGHT_HAND, new Matrix4f());
		Vector3f shoulder = joint(me, left ? Pose.LEFT_UPPER_ARM : Pose.RIGHT_UPPER_ARM, new Matrix4f());
		if (mesh == null || hand == null || shoulder == null) {
			return false;
		}
		// The wrists meet, and the arm is as long as the model's, or its other end would show.
		Vector3f wrist = Pose.place(left ? model.leftArm : model.rightArm).transformPosition(new Vector3f(left ? 1 : -1, WRIST, 0).div(16));
		Matrix4f transform = poses.last().pose().translate(wrist, new Matrix4f())
				.scale(WRIST / 16 / hand.distance(shoulder)).translate(hand.negate());
		Copy copy = new Copy(me, frame.vertexCount(), transform, light, OverlayTexture.NO_OVERLAY);
		submit(out, copy, mesh, frame, left ? LEFT_ARM : RIGHT_ARM, null);
		return true;
	}

	/**
	 * Moves from where vanilla holds an item to the avatar's hand. Small avatars get smaller items, but only half as much,
	 * because a sword of their own proportions would be too thin to see. Returns false when the avatar has no hand.
	 */
	public static boolean moveToHand(Avatars.Worn worn, boolean left, PoseStack poses) {
		Matrix4f hand = worn.character.bone(left ? Pose.LEFT_HAND : Pose.RIGHT_HAND);
		if (hand == null) {
			return false;
		}
		float size = worn.fromInside() ? FirstPerson.lowered() : 1;
		poses.mulPose(worn.place.mul(hand, hand).normalize3x3().scale(size * (float) Math.sqrt(worn.height)));
		// `ItemInHandLayer` continues to the middle of a blocky arm and ten pixels down. A fist is two below the wrist.
		poses.translate((left ? -1 : 1) / 16F, -8 / 16F, 0);
		return true;
	}

	/** Moves from the shoulders of the model to those of the avatar, for elytra. */
	public static void moveToBack(Avatars.Worn worn, HumanoidModel<?> model, PoseStack poses) {
		Vector3f head = joint(worn.character, Pose.HEAD, worn.place);
		if (head != null) {
			poses.translate(head.x, head.y, head.z);
			poses.scale(worn.height, worn.height, worn.height);
			poses.translate(-model.head.x / 16, -model.head.y / 16, -model.head.z / 16);
		}
	}

	/** Moves from the head of a model to that of the avatar, for pumpkins and skulls. Returns false when the avatar has no head. */
	public static boolean moveToHead(Avatars.Worn worn, EntityModel<?> model, PoseStack poses) {
		Shape.Skull skull = model instanceof HeadedModel ? worn.character.skull(worn.frame) : null;
		if (skull == null) {
			return false;
		}
		// The head of a model is a box of eight pixels. This one has to be large enough for all but the ears.
		float back = skull.girth().back();
		float size = Math.max(skull.top(), Math.max(2 * skull.girth().side(), skull.snout() + back)) * 2;
		Matrix4f head = worn.character.bone(Pose.HEAD)
				.translate(0, -skull.top() / 2, (back - skull.snout()) / 2).scale(size).translate(0, 0.25F, 0);
		Matrix4f before = Pose.place(model.root()).mul(Pose.place(((HeadedModel) model).getHead()));
		poses.mulPose(worn.place.mul(head, head).mul(before.invert()));
		return true;
	}

	/** The position of a bone after moving it by `place`, or null when the avatar lacks it. */
	private static @Nullable Vector3f joint(Character character, int bone, Matrix4f place) {
		Matrix4f found = character.bone(bone);
		return found == null ? null : place.transformPosition(found.getTranslation(new Vector3f()));
	}

	/** A picture of the engine in a menu. A new one replaces the last under the same id. */
	public static final class Picture implements AutoCloseable {
		public final Identifier id;
		private @Nullable TextureResources texture;

		public Picture(String name) {
			this.id = Sona.id(name);
		}

		public void show(Library.Image image) {
			this.close();
			this.texture = Mesh.show(this.id, image);
		}

		@Override
		public void close() {
			if (this.texture != null) {
				Minecraft.getInstance().getTextureManager().release(this.id);
				this.texture.close();
				this.texture = null;
			}
		}
	}

	/** Submits everything in `view`. A `ghost` color makes it see-through. */
	private static void submit(SubmitNodeCollector out, Copy copy, Mesh mesh, Library.Frame frame, int view, @Nullable Vector4f ghost) {
		forEachDraw(frame, view, draw -> {
			Mesh.Material material = mesh.materials.get(draw.material());
			if (ghost != null) {
				out.submitCustom(SubmitRenderPhases.TRANSLUCENT_MODELS,
						new Part(copy, mesh.indices, material.ghost(), ghost.mul(material.color(), new Vector4f()), draw));
				return;
			}
			Vector4f color = inPicture && !material.blended() ? material.color().mul(OPAQUE, new Vector4f()) : material.color();
			Part part = new Part(copy, mesh.indices, material.skin(), color, draw);
			if (material.blended()) {
				out.submitCustom(SubmitRenderPhases.TRANSLUCENT_MODELS, part);
			} else {
				out.submitCustom(SubmitRenderPhases.SOLID, part);
			}
			if (material.glow() != null) {
				out.submitCustom(SubmitRenderPhases.TRANSLUCENT_MODELS,
						new Part(copy, mesh.indices, material.glow(), material.emissive(), draw));
			}
		});
	}

	private static void forEachDraw(Library.Frame frame, int view, Consumer<Library.Draw> action) {
		for (int i = 0; i < frame.drawCount(); i++) {
			Library.Draw draw = frame.draw(i);
			if ((draw.views() & view) != 0) {
				action.accept(draw);
			}
		}
	}

	@Override
	public void prepareGroup(FeatureFrameContext context, List<Part> parts, boolean strictlyOrdered) {
		List<Draw> draws = new ArrayList<>(parts.size());
		for (Part part : parts) {
			PreparedRenderType type = part.type.prepare();
			if (!part.color.equals(WHITE)) {
				GpuBufferSlice tinted = RenderSystem.getDynamicUniforms().writeTransform(RenderSystem.getModelViewMatrixCopy(), part.color);
				type = new PreparedRenderType(type.name(), type.pipelineProvider(), tinted, type.textures());
			}
			draws.add(new Draw(type, new StagedVertexBuffer.ExecuteInfo(part.copy.vertices(part.type.format()), part.indices,
					IndexType.INT, 0, part.draw.firstIndex(), part.draw.indexCount(), PrimitiveTopology.TRIANGLES)));
		}
		this.groups.add(draws);
	}

	@Override
	public void executeGroup(
			FeatureFrameContext context, @Nullable OitStage stage, RenderPass pass, int group, List<Part> parts, boolean strictlyOrdered
	) {
		for (Draw draw : this.groups.get(group)) {
			if (stage == null) {
				draw.type.drawFromBuffer(draw.info, pass);
			} else {
				draw.type.drawFromBufferOit(draw.info, stage, pass);
			}
		}
	}

	@Override
	public void finishExecute(FeatureFrameContext context) {
		this.groups.clear();
	}

	private static Library.Layout layout(VertexFormat format) {
		return new Library.Layout(format.getVertexSize(), offset(format, DefaultVertexFormat.POSITION_SEMANTIC_NAME),
				offset(format, DefaultVertexFormat.NORMAL_SEMANTIC_NAME), offset(format, DefaultVertexFormat.UV0_SEMANTIC_NAME),
				offset(format, DefaultVertexFormat.COLOR_SEMANTIC_NAME),
				offset(format, DefaultVertexFormat.UV2_SEMANTIC_NAME), offset(format, DefaultVertexFormat.UV1_SEMANTIC_NAME));
	}

	private static int offset(VertexFormat format, String attribute) {
		Predicate<VertexFormatElement> wanted = element -> element.name().equals(attribute);
		return format.getElements().stream().filter(wanted).findFirst().map(VertexFormatElement::offset).orElse(-1);
	}

	/** Vertex buffers of one character. It needs several when it appears more than once in a frame, as in a menu. */
	static final class Buffers implements AutoCloseable {
		private final List<MappableRingBuffer> rings = new ArrayList<>();
		private int frame;
		private int used;

		GpuBuffer fill(int size, Consumer<ByteBuffer> writer) {
			if (this.frame != Sona.frame()) {
				this.frame = Sona.frame();
				this.used = 0;
			}
			// Another avatar may need more. The next buffer was made for the old one, too.
			while (this.used < this.rings.size() && this.rings.get(this.used).size() < size) {
				this.rings.remove(this.used).close();
			}
			if (this.used == this.rings.size()) {
				this.rings.add(new MappableRingBuffer(() -> "Sona vertices", GpuBuffer.USAGE_VERTEX | GpuBuffer.USAGE_MAP_WRITE, size));
			}
			MappableRingBuffer ring = this.rings.get(this.used++);
			ring.rotate();
			GpuBuffer buffer = ring.currentBuffer();
			try (GpuBufferSlice.MappedView view = buffer.slice(0, size).map(false, true)) {
				writer.accept(view.data());
			}
			return buffer;
		}

		@Override
		public void close() {
			this.rings.forEach(MappableRingBuffer::close);
		}
	}
}
