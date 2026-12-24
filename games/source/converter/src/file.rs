//! Reads numbers, text and lists out of the binary files of the engine.

use anyhow::{Context, Result, ensure};

pub struct File<'a>(pub &'a [u8]);

impl File<'_> {
    pub fn array<const N: usize>(&self, place: usize) -> Result<[u8; N]> {
        let bytes = self.0.get(place..place + N).context("the file is cut off")?;
        Ok(bytes.try_into().expect("the length was asked for"))
    }

    pub fn short(&self, place: usize) -> Result<u16> {
        self.array(place).map(u16::from_le_bytes)
    }

    pub fn int(&self, place: usize) -> Result<i32> {
        self.array(place).map(i32::from_le_bytes)
    }

    pub fn floats<const N: usize>(&self, place: usize) -> Result<[f32; N]> {
        let mut floats = [0.0; N];
        for (i, float) in floats.iter_mut().enumerate() {
            *float = f32::from_le_bytes(self.array(place + i * 4)?);
        }
        Ok(floats)
    }

    /// The text whose distance from `base` stands at `place`.
    pub fn text(&self, base: usize, place: usize) -> Result<String> {
        let from = base + self.int(place)? as usize;
        let bytes = self.0.get(from..).context("the file is cut off")?;
        let end = bytes.iter().position(|byte| *byte == 0).context("the file is cut off")?;
        Ok(String::from_utf8_lossy(&bytes[..end]).into_owned())
    }

    /// The places of all entries of a list that the header knows: first their number, then where they begin.
    pub fn list(&self, place: usize, size: usize) -> Result<impl Iterator<Item = usize> + use<>> {
        self.list_of(0, place, size)
    }

    /// The same inside something that begins at `base`.
    pub fn list_of(&self, base: usize, place: usize, size: usize) -> Result<impl Iterator<Item = usize> + use<>> {
        self.list_from(base, place, place + 4, size)
    }

    /// The same when the two numbers are apart.
    pub fn list_from(&self, base: usize, count: usize, first: usize, size: usize) -> Result<impl Iterator<Item = usize> + use<>> {
        let (count, first) = (self.int(count)?, self.int(first)?);
        ensure!((0..=1 << 22).contains(&count), "the file is damaged");
        Ok((0..count as usize).map(move |i| base + first as usize + i * size))
    }
}
