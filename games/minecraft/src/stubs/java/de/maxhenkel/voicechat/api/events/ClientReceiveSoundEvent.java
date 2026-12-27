package de.maxhenkel.voicechat.api.events;

import java.util.UUID;

public interface ClientReceiveSoundEvent extends ClientEvent {
	UUID getId();

	short[] getRawAudio();

	interface EntitySound extends ClientReceiveSoundEvent {
		UUID getEntityId();
	}

	interface StaticSound extends ClientReceiveSoundEvent {
	}
}
