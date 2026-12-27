//! Interleaved audio in sample frames. No decoded track is retained.
use std::io::{self, ErrorKind::InvalidInput};

mod mix;
pub use mix::{Effects, Mixer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    rate: u32,
    channels: usize,
}

impl Format {
    /// # Errors
    /// Rejects formats outside 100 Hz to 768 kHz or 1 to 32 channels.
    pub fn new(rate: u32, channels: usize) -> io::Result<Self> {
        if !(100..=768_000).contains(&rate) || !(1..=32).contains(&channels) {
            return Err(io::Error::new(
                InvalidInput,
                "invalid sample rate or channel count",
            ));
        }
        Ok(Self { rate, channels })
    }

    #[must_use]
    pub const fn rate(self) -> u32 {
        self.rate
    }

    #[must_use]
    pub const fn channels(self) -> usize {
        self.channels
    }

    fn end(self, start: u64, data: &[f32]) -> io::Result<u64> {
        if !data.len().is_multiple_of(self.channels) {
            return Err(io::Error::new(InvalidInput, "incomplete audio frame"));
        }
        let frames = (data.len() / self.channels) as u64;
        start
            .checked_add(frames)
            .ok_or_else(|| io::Error::new(InvalidInput, "sample time overflow"))
    }
}

/// Half-open interval in seconds suitable for removal, with 150 ms kept on each side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gap {
    pub from: f64,
    pub to: f64,
}

const AUDIBLE: f64 = 0.005;

// Magnitude bits sort like positive floats. Infinity and NaN exceed every finite value.
fn magnitude(samples: &[f32]) -> u32 {
    match samples {
        [one] => one.abs().to_bits(),
        [left, right] => left.abs().to_bits().max(right.abs().to_bits()),
        _ => samples.iter().map(|v| v.abs().to_bits()).max().unwrap_or(0),
    }
}

/// Largest absolute sample, or zero for an empty block.
///
/// # Errors
/// Returns an error if any sample is not finite.
pub fn peak(samples: &[f32]) -> io::Result<f32> {
    let largest = f32::from_bits(magnitude(samples));
    if !largest.is_finite() {
        return Err(io::Error::new(InvalidInput, "non-finite PCM sample"));
    }
    Ok(largest)
}

/// Linear gain for the largest absolute sample. Leave near-silence alone.
#[must_use]
pub fn gain(peak: f32) -> f64 {
    if f64::from(peak) < AUDIBLE {
        1.0
    } else {
        (0.89 / f64::from(peak)).min(8.0)
    }
}

pub struct Analysis {
    format: Format,
    end: u64,
    after_sound: Option<u64>,
    peak: f32,
}

impl Analysis {
    #[must_use]
    pub const fn new(format: Format) -> Self {
        Self {
            format,
            end: 0,
            after_sound: None,
            peak: 0.0,
        }
    }

    #[must_use]
    pub const fn peak(&self) -> f32 {
        self.peak
    }

    /// Report interior pauses of at least one second. A discontinuity or an
    /// unknown sample breaks a run, so missing audio never becomes a cut.
    ///
    /// # Errors
    /// Returns an error for partial frames or sample counter overflow.
    pub fn push(&mut self, start: u64, pcm: &[f32], mut emit: impl FnMut(Gap)) -> io::Result<()> {
        let end = self.format.end(start, pcm)?;
        if start != self.end {
            self.after_sound = None;
        }
        let rate = self.format.rate;
        let mut largest = self.peak.to_bits();
        for (i, frame) in pcm.chunks_exact(self.format.channels).enumerate() {
            let level = magnitude(frame);
            if level >= f32::INFINITY.to_bits() {
                self.after_sound = None;
                continue;
            }
            largest = largest.max(level);
            if f64::from(f32::from_bits(level)) < AUDIBLE {
                continue;
            }
            let at = start + i as u64;
            if let Some(left) = self.after_sound
                && at - left >= u64::from(rate)
            {
                let margin = f64::from(rate) * 15.0;
                let scale = f64::from(rate) * 100.0;
                emit(Gap {
                    from: (left as f64 * 100.0 + margin) / scale,
                    to: (at as f64 * 100.0 - margin) / scale,
                });
            }
            self.after_sound = Some(at + 1);
        }
        self.peak = f32::from_bits(largest);
        self.end = end;
        Ok(())
    }
}
