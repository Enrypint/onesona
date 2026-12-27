package dev.sona.minecraft;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class VoiceTest {
	/** Somebody quiet opens the mouth as wide as somebody loud. */
	@Test
	void mouthsOpenByWhatIsUsual() {
		for (int volume : new int[]{600, 20000}) {
			Voice voice = new Voice();
			assertEquals(0, voice.width());
			voice.hear(tone(volume));
			assertEquals(0.5F, voice.width(), 1e-3);
			voice.hear(tone(volume * 3 / 2));
			assertTrue(voice.width() > 0.55F);
			voice.hear(tone(10));
			assertEquals(0, voice.width());
		}
	}

	private static short[] tone(int volume) {
		short[] samples = new short[960];
		for (int i = 0; i < samples.length; i++) {
			samples[i] = (short) (volume * Math.sin(i * 0.1));
		}
		return samples;
	}
}
