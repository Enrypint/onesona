//! Plays reaction sounds itself, so that no game needs its own way to play files from a package.

use std::io::Cursor;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use kira::sound::FromFileError;
use kira::sound::streaming::StreamingSoundData;
use kira::{AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Panning};
use sona::limits::SOUND_SECONDS;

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
        let (Some(manager), Some(data)) = (manager, open(sound)) else { return };
        // The engine faces +Z, which puts +X on the left.
        let side = -offset.x / offset.length().max(NEAR);
        let _ = manager.play(data.volume(Decibels(20.0 * volume.log10())).panning(Panning(side * 0.8)));
    }
}

/// The sound is decoded while it plays, on a thread of its own, so that a large file does not hold up the game.
fn open(sound: &Arc<[u8]>) -> Option<StreamingSoundData<FromFileError>> {
    let data = StreamingSoundData::from_cursor(Cursor::new(sound.clone())).ok()?;
    let seconds = data.unsliced_duration().as_secs_f64().min(SOUND_SECONDS);
    Some(data.slice(0.0..seconds))
}

#[cfg(test)]
mod tests {
    use super::{SOUND_SECONDS, open};

    /// A silent WAV file.
    fn silence(seconds: u32) -> Vec<u8> {
        let (rate, sample) = (8000u32, 2u32);
        let format = [&[1, 0, 1, 0], &rate.to_le_bytes()[..], &(rate * sample).to_le_bytes(), &[sample as u8, 0, 16, 0]].concat();
        let chunk = |name: &[u8], data: &[u8]| [name, &(data.len() as u32).to_le_bytes(), data].concat();
        let chunks =
            [b"WAVE".to_vec(), chunk(b"fmt ", &format), chunk(b"data", &vec![0; (rate * sample * seconds) as usize])].concat();
        chunk(b"RIFF", &chunks)
    }

    #[test]
    fn long_sounds_end_early() {
        let seconds = |file: Vec<u8>| open(&file.into()).map(|data| data.duration().as_secs_f64());
        assert_eq!(seconds(silence(2)), Some(2.0));
        assert_eq!(seconds(silence(60)), Some(SOUND_SECONDS));
        assert_eq!(seconds(b"no sound".to_vec()), None);
    }

    #[test]
    fn plays_the_sounds_of_the_samples() {
        let avatars = concat!(env!("CARGO_MANIFEST_DIR"), "/../../avatars");
        let folders = ["pip", "rusk"].map(|avatar| std::fs::read_dir(format!("{avatars}/{avatar}/sounds")).unwrap());
        for file in folders.into_iter().flatten().map(|file| file.unwrap().path()) {
            let sound = open(&std::fs::read(&file).unwrap().into()).unwrap_or_else(|| panic!("cannot open {}", file.display()));
            assert!(sound.duration().as_secs_f64() > 0.05);
        }
    }
}
