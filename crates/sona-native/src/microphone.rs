//! Listens how loud the player speaks, for the mouth of their avatar. Only while they want it, and nothing of it is kept or sent.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream};

/// What stands in for a loudness while there is no microphone to hear.
const DEAF: f32 = -1.0;

pub struct Microphone {
    loudness: Arc<AtomicU32>,
    /// The thread that has the device open ends with this.
    _open: Sender<()>,
}

impl Microphone {
    /// Opening a device can take a moment, so a thread does it.
    pub fn open() -> Self {
        let loudness = Arc::new(AtomicU32::new(0));
        let (open, closed) = channel::<()>();
        let heard = loudness.clone();
        std::thread::spawn(move || {
            let stream = listen(heard.clone());
            if stream.is_none() {
                heard.store(DEAF.to_bits(), Ordering::Relaxed);
            }
            let _ = closed.recv();
        });
        Self { loudness, _open: open }
    }

    /// From 0 to 1, or None if there is no microphone.
    pub fn loudness(&self) -> Option<f32> {
        Some(f32::from_bits(self.loudness.load(Ordering::Relaxed))).filter(|loudness| *loudness != DEAF)
    }
}

fn listen(loudness: Arc<AtomicU32>) -> Option<Stream> {
    let device = cpal::default_host().default_input_device()?;
    let stream = match device.default_input_config().ok()?.sample_format() {
        SampleFormat::F32 => stream::<f32>(&device, loudness),
        SampleFormat::I16 => stream::<i16>(&device, loudness),
        SampleFormat::I32 => stream::<i32>(&device, loudness),
        _ => None,
    }?;
    stream.play().ok()?;
    Some(stream)
}

fn stream<T: SizedSample>(device: &cpal::Device, loudness: Arc<AtomicU32>) -> Option<Stream>
where
    f32: FromSample<T>,
{
    let config = device.default_input_config().ok()?;
    let rate = config.sample_rate() as f32 * f32::from(config.channels());
    let lost = loudness.clone();
    let mut ear = Ear::default();
    let hear = move |samples: &[T], _: &_| {
        let samples = samples.iter().map(|sample| f32::from_sample_(*sample));
        loudness.store(ear.hear(samples, rate).to_bits(), Ordering::Relaxed);
    };
    // Whoever pulls the plug closes the mouth.
    let end = move |_| lost.store(0.0f32.to_bits(), Ordering::Relaxed);
    device.build_input_stream(config.into(), hear, end, None).ok()
}

/// Knows how loud the room and the voice usually are, because every microphone is set up differently.
struct Ear {
    quiet: f32,
    voice: f32,
    open: f32,
}

impl Default for Ear {
    fn default() -> Self {
        Self { quiet: 0.003, voice: 0.05, open: 0.0 }
    }
}

impl Ear {
    /// Takes the next samples, of which there are `rate` in a second, and returns how far the mouth is open.
    fn hear(&mut self, samples: impl ExactSizeIterator<Item = f32>, rate: f32) -> f32 {
        let count = samples.len().max(1) as f32;
        let seconds = count / rate;
        let volume = (samples.map(|sample| sample * sample).sum::<f32>() / count).sqrt();
        let towards = |from: f32, to: f32, time: f32| from + (to - from) * (1.0 - (-seconds / time).exp());
        // The room is what stays when nobody speaks: it sinks at once and rises slowly.
        self.quiet = towards(self.quiet, volume, if volume < self.quiet { 0.2 } else { 20.0 }).clamp(0.0005, 0.05);
        let is_voice = volume > self.quiet * 3.0;
        if is_voice {
            self.voice = towards(self.voice, volume, 1.0).max(self.quiet * 4.0);
        }
        let wanted = if is_voice { (volume / self.voice * 0.6).min(1.0) } else { 0.0 };
        self.open = towards(self.open, wanted, if wanted > self.open { 0.03 } else { 0.08 });
        self.open
    }
}

#[cfg(test)]
mod tests {
    use super::Ear;

    #[test]
    fn a_voice_opens_the_mouth_and_a_noisy_room_does_not() {
        const RATE: f32 = 48_000.0;
        // A hundredth of a second of a tone.
        let tone = |volume: f32| (0..480).map(move |i| (i as f32 * 0.05).sin() * volume);
        for scale in [0.2, 1.0, 4.0] {
            let mut ear = Ear::default();
            let mut hear = |volume: f32, seconds: f32| {
                (0..(seconds * 100.0) as usize).fold(0.0, |_, _| ear.hear(tone(volume * scale), RATE))
            };
            assert!(hear(0.005, 5.0) < 0.05, "a room with a fan");
            assert!(hear(0.08, 3.0) > 0.4, "a voice {scale} times as loud as usual");
            assert!(hear(0.005, 0.5) < 0.05, "the mouth closes");
        }
    }
}
