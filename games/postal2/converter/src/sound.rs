//! Sounds: the game wants uncompressed WAV, with one channel so that they come from the character.

use std::io::Cursor;

use anyhow::Result;
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use lewton::inside_ogg::OggStreamReader;

use crate::package::{Ref, Writer};

pub fn write(package: &mut Writer, name: &str, file: &[u8]) -> Result<Ref> {
    let (rate, samples) = if file.starts_with(b"OggS") { read_ogg(file)? } else { read_wav(file)? };
    let spec = WavSpec { channels: 1, sample_rate: rate, bits_per_sample: 16, sample_format: SampleFormat::Int };
    let mut wav = Cursor::new(Vec::new());
    let mut writer = WavWriter::new(&mut wav, spec)?;
    samples.into_iter().try_for_each(|sample| writer.write_sample(sample))?;
    writer.finalize()?;
    Ok(package.add("Engine.Sound", name, |package, object| {
        object.properties(package, &[]);
        object.name(package, "WAV");
        object.lazy(wav.get_ref());
    }))
}

fn read_ogg(file: &[u8]) -> Result<(u32, Vec<i16>)> {
    let mut reader = OggStreamReader::new(Cursor::new(file))?;
    let channels = reader.ident_hdr.audio_channels as usize;
    let mut samples = Vec::new();
    while let Some(packet) = reader.read_dec_packet_itl()? {
        samples.extend(packet);
    }
    Ok((reader.ident_hdr.audio_sample_rate, mix(&samples, channels)))
}

fn read_wav(file: &[u8]) -> Result<(u32, Vec<i16>)> {
    let mut reader = WavReader::new(file)?;
    let spec = reader.spec();
    let samples: Vec<i16> = match spec.sample_format {
        SampleFormat::Float => {
            reader.samples::<f32>().map(|s| Ok((s?.clamp(-1.0, 1.0) * 32767.0) as i16)).collect::<Result<_>>()?
        }
        SampleFormat::Int => {
            let shift = spec.bits_per_sample as i32 - 16;
            reader
                .samples::<i32>()
                .map(|s| Ok(if shift > 0 { s? >> shift } else { s? << -shift } as i16))
                .collect::<Result<_>>()?
        }
    };
    Ok((spec.sample_rate, mix(&samples, spec.channels as usize)))
}

fn mix(samples: &[i16], channels: usize) -> Vec<i16> {
    samples.chunks(channels).map(|frame| (frame.iter().map(|s| *s as i32).sum::<i32>() / frame.len() as i32) as i16).collect()
}
