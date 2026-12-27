package dev.sona.minecraft;

import de.maxhenkel.voicechat.api.VoicechatPlugin;
import de.maxhenkel.voicechat.api.events.ClientReceiveSoundEvent.EntitySound;
import de.maxhenkel.voicechat.api.events.ClientReceiveSoundEvent.StaticSound;
import de.maxhenkel.voicechat.api.events.ClientSoundEvent;
import de.maxhenkel.voicechat.api.events.EventRegistration;

/** Listens to Simple Voice Chat, which loads this if it is installed. */
public final class VoiceChat implements VoicechatPlugin {
	@Override
	public String getPluginId() {
		return "sona";
	}

	@Override
	public void registerEvents(EventRegistration registration) {
		registration.registerEvent(ClientSoundEvent.class, event -> Voice.MINE.hear(event.getRawAudio()));
		registration.registerEvent(EntitySound.class, event -> Voice.of(event.getEntityId()).hear(event.getRawAudio()));
		// A member of the same group far away. Players speak on a channel with their own id.
		registration.registerEvent(StaticSound.class, event -> Voice.of(event.getId()).hear(event.getRawAudio()));
	}
}
