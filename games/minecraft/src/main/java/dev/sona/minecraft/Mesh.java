package dev.sona.minecraft;

import com.mojang.blaze3d.platform.NativeImage;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.renderpearl.api.GpuFormat;
import com.mojang.renderpearl.api.buffers.GpuBuffer;
import com.mojang.renderpearl.api.device.GpuDevice;
import com.mojang.renderpearl.api.textures.FilterMode;
import com.mojang.renderpearl.api.textures.GpuTexture;
import dev.sona.Library;
import dev.sona.Library.Alpha;
import java.nio.ByteBuffer;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Queue;
import java.util.concurrent.CompletableFuture;
import java.util.function.UnaryOperator;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.rendertype.RenderType;
import net.minecraft.client.renderer.rendertype.RenderTypes;
import net.minecraft.client.renderer.texture.ExternalTextureProvider;
import net.minecraft.client.renderer.texture.MipmapGenerator;
import net.minecraft.client.renderer.texture.MipmapStrategy;
import net.minecraft.client.renderer.texture.TextureResources;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Mth;
import net.minecraft.util.Util;
import org.joml.Vector4f;
import org.jspecify.annotations.Nullable;

/** The indices, textures and materials of one avatar on the graphics card, shared by everybody who wears it. */
final class Mesh implements AutoCloseable {
	/** Frames without a use after which the memory is given back, about ten seconds. */
	private static final int PATIENCE = 600;
	private static final int MOST_MIPS = 6;
	/** Where Minecraft's shaders cut holes. */
	private static final float GAME_EDGE = 0.1F;
	/** Where it expects them when it makes smaller versions of a texture. */
	private static final float MIP_EDGE = 0.5F;
	private static final Map<Long, Mesh> MESHES = new HashMap<>();

	/** How to draw one material. `ghost` is for invisible team mates and `glow` for the light it gives off. */
	record Material(RenderType skin, RenderType ghost, @Nullable RenderType glow, boolean blended, Vector4f color, Vector4f emissive) {
	}

	/** What a texture has to become: glTF ignores the alpha channel of opaque materials and cuts others at a place of their own. */
	private record Picture(int image, Alpha alpha, float cutoff) {
	}

	private record Upload(Identifier id, CompletableFuture<NativeImage[]> mips) {
	}

	final GpuBuffer indices;
	final List<Material> materials = new ArrayList<>();
	private final Queue<Upload> waiting = new ArrayDeque<>();
	private final Map<Identifier, TextureResources> textures = new HashMap<>();
	private int lastUse;

	/** Returns null while the textures of a new avatar are being prepared. `character` wears the model `key`. */
	static @Nullable Mesh of(long key, Character character) {
		Mesh mesh = MESHES.computeIfAbsent(key, id -> new Mesh(id, Sona.engine().model(character.id())));
		mesh.lastUse = Sona.frame();
		mesh.uploadNext();
		return mesh.waiting.isEmpty() ? mesh : null;
	}

	static void forgetUnused() {
		MESHES.values().removeIf(mesh -> {
			boolean unused = Sona.frame() - mesh.lastUse > PATIENCE;
			if (unused) {
				mesh.close();
			}
			return unused;
		});
	}

	private Mesh(long key, Library.Model model) {
		this.indices = RenderSystem.getDevice().createBuffer(() -> "Sona indices", GpuBuffer.USAGE_INDEX, model.indices());
		Map<Picture, Identifier> pictures = new HashMap<>();
		for (Library.Material material : model.materials()) {
			Identifier skin = this.picture(key, pictures, model.images(), new Picture(material.texture(), material.alpha(), material.cutoff()));
			boolean blended = material.alpha() == Alpha.BLENDED;
			RenderType solid = material.doubleSided() ? RenderTypes.entityCutout(skin) : RenderTypes.entityCutoutCull(skin);
			RenderType ghost = material.doubleSided() ? RenderTypes.entityTranslucent(skin) : RenderTypes.entityTranslucentCull(skin);
			RenderType glow = material.emissive().equals(0, 0, 0) ? null : RenderTypes.energySwirl(
					this.picture(key, pictures, model.images(), new Picture(material.emissiveTexture(), Alpha.OPAQUE, 0)), 0, 0);
			this.materials.add(new Material(
					blended ? ghost : solid, ghost, glow, blended, material.color(), new Vector4f(material.emissive(), 1)));
		}
	}

	private Identifier picture(long key, Map<Picture, Identifier> pictures, Library.Image[] images, Picture picture) {
		return pictures.computeIfAbsent(picture, wanted -> {
			Identifier id = Sona.id("avatar/" + key + "/" + pictures.size());
			NativeImage image;
			if (wanted.image < 0) {
				image = new NativeImage(1, 1, false);
				image.setPixelABGR(0, 0, -1);
			} else {
				image = copy(images[wanted.image]);
			}
			this.waiting.add(new Upload(id, CompletableFuture.supplyAsync(() -> prepare(id, image, wanted), Util.backgroundExecutor())));
			return id;
		});
	}

	private static NativeImage copy(Library.Image source) {
		NativeImage image = new NativeImage(source.width(), source.height(), false);
		image.getPixelBytes().put(source.pixels());
		return image;
	}

	/** Makes a picture of the engine available to menus. Whoever shows it closes it. */
	static TextureResources show(Identifier id, Library.Image picture) {
		try (NativeImage image = copy(picture)) {
			TextureResources resources = TextureResources.from2dImage(id::toString, image);
			Minecraft.getInstance().getTextureManager().registerProvider(id, new ExternalTextureProvider(resources));
			return resources;
		}
	}

	/** Runs in the background. */
	private static NativeImage[] prepare(Identifier id, NativeImage image, Picture picture) {
		if (picture.alpha == Alpha.OPAQUE) {
			changeAlpha(image, alpha -> 1F);
		} else if (picture.alpha == Alpha.CUTOUT) {
			changeAlpha(image, alpha -> moveEdge(alpha, picture.cutoff, MIP_EDGE));
		}
		int most = Mth.log2(Math.min(Integer.lowestOneBit(image.getWidth()), Integer.lowestOneBit(image.getHeight())));
		NativeImage[] mips = MipmapGenerator.generateMipLevels(
				id, new NativeImage[]{image}, Math.min(most, MOST_MIPS), MipmapStrategy.AUTO, 0, image.computeTransparency());
		if (picture.alpha == Alpha.CUTOUT) {
			for (NativeImage mip : mips) {
				changeAlpha(mip, alpha -> moveEdge(alpha, MIP_EDGE, GAME_EDGE));
			}
		}
		return mips;
	}

	/** Stretches the alpha channel so that what was `from` becomes `to`. Holes stay holes, also between two pixels. */
	static float moveEdge(float alpha, float from, float to) {
		return alpha < from ? alpha / from * to : from >= 1 ? 1 : to + (alpha - from) / (1 - from) * (1 - to);
	}

	private static void changeAlpha(NativeImage image, UnaryOperator<Float> change) {
		byte[] changed = new byte[256];
		for (int alpha = 0; alpha < 256; alpha++) {
			changed[alpha] = (byte) Math.round(change.apply(alpha / 255F) * 255);
		}
		ByteBuffer pixels = image.getPixelBytes();
		for (int at = 3; at < pixels.capacity(); at += 4) {
			pixels.put(at, changed[pixels.get(at) & 255]);
		}
	}

	/** Uploads at most one texture per frame, so that nobody notices a new avatar by a stutter. */
	private void uploadNext() {
		if (this.waiting.isEmpty() || !this.waiting.peek().mips.isDone()) {
			return;
		}
		Upload upload = this.waiting.remove();
		NativeImage[] mips = upload.mips.join();
		GpuDevice device = RenderSystem.getDevice();
		GpuTexture texture = device.createTexture(upload.id::toString, GpuTexture.USAGE_COPY_DST | GpuTexture.USAGE_TEXTURE_BINDING,
				GpuFormat.RGBA8_UNORM, mips[0].getWidth(), mips[0].getHeight(), 1, mips.length);
		for (int level = 0; level < mips.length; level++) {
			mips[level].writeToGpuTexture(device.createCommandEncoder(), texture, level, 0, 0, 0);
			mips[level].close();
		}
		TextureResources resources = new TextureResources(
				texture, device.createTextureView(texture), RenderSystem.getSamplerCache().getRepeat(FilterMode.LINEAR, true));
		this.textures.put(upload.id, resources);
		Minecraft.getInstance().getTextureManager().registerProvider(upload.id, new ExternalTextureProvider(resources));
	}

	@Override
	public void close() {
		this.indices.close();
		this.waiting.forEach(upload -> upload.mips.thenAccept(mips -> List.of(mips).forEach(NativeImage::close)));
		this.textures.forEach((id, resources) -> {
			Minecraft.getInstance().getTextureManager().release(id);
			resources.close();
		});
	}
}
