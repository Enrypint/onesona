//! Plays reaction sounds itself, so that no game needs its own way to play files from a package.

use std::io::Cursor;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use kira::sound::static_sound::StaticSoundData;
use kira::{AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Panning};

/// Sounds are at full volume up to this distance and fade out from there.
const NEAR: f32 = 2.0;
const FAR: f32 = 32.0;

#[derive(Default)]
pub struct Audio {
    /// Opened with the first sound. None after a failure, for example without an audio device.
    manager: Option<Option<AudioManager<DefaultBackend>>>,
    /// The camera, in engine space.
    pub listener: Mat4,
}

impl Audio {
    pub fn play(&mut self, sound: &Arc<[u8]>, position: Vec3, volume: f32) {
        let offset = self.listener.inverse().transform_point3(position);
        let volume = volume * NEAR / offset.length().max(NEAR);
        if offset.length() > FAR || volume <= 0.0 {
            return;
        }
        let manager = self.manager.get_or_insert_with(|| AudioManager::new(AudioManagerSettings::default()).ok());
        let (Some(manager), Ok(data)) = (manager, StaticSoundData::from_cursor(Cursor::new(sound.clone()))) else { return };
        // The engine faces +Z, which puts +X on the left.
        let side = -offset.x / offset.length().max(NEAR);
        let _ = manager.play(data.volume(Decibels(20.0 * volume.log10())).panning(Panning(side * 0.8)));
    }
}
