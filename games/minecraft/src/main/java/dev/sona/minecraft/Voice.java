package dev.sona.minecraft;

import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;

/** How wide the mouth of somebody opens who speaks in a voice chat. */
final class Voice {
	/** The player on this computer. */
	static final Voice MINE = new Voice();
	private static final Map<UUID, Voice> OTHERS = new ConcurrentHashMap<>();
	private static final float RATE = 48000;
	/** Anything up to this share of the loudest possible sound is silence. */
	private static final float NOISE = 0.004F;
	/** Seconds of speech that show how loud somebody usually is. */
	private static final float MEMORY = 3;
	/** Seconds without a sound after which the mouth closes. Sounds come in pieces of a fiftieth of a second. */
	private static final float PAUSE = 0.12F;

	private float usual;
	private volatile float width;
	private volatile long heard;

	static Voice of(UUID player) {
		return OTHERS.computeIfAbsent(player, id -> new Voice());
	}

	/** Like {@link #width()}, and 0 for somebody who never spoke. */
	static float width(UUID player) {
		Voice voice = OTHERS.get(player);
		return voice == null ? 0 : voice.width();
	}

	static void forgetOthers() {
		OTHERS.clear();
	}

	/** Runs on the thread of the voice chat. The mouth opens half at the loudness that this player usually has. */
	void hear(short[] samples) {
		double sum = 0;
		for (short sample : samples) {
			sum += sample * sample;
		}
		float loudness = samples.length == 0 ? 0 : (float) Math.sqrt(sum / samples.length) / Short.MAX_VALUE;
		if (loudness > NOISE) {
			this.usual = this.usual == 0 ? loudness : this.usual + (loudness - this.usual) * samples.length / RATE / MEMORY;
		}
		this.width = loudness > NOISE ? Math.min((float) Math.sqrt(loudness / this.usual) / 2, 1) : 0;
		this.heard = System.nanoTime();
	}

	/** From 0 to 1, as it is now. */
	float width() {
		return System.nanoTime() - this.heard < PAUSE * 1e9F ? this.width : 0;
	}
}
