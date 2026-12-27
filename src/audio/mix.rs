use super::Format;
use std::io::{self, ErrorKind::InvalidInput};

#[derive(Clone, Copy, Debug)]
pub struct Effects {
    pub gate: bool,
    pub duck: bool,
    /// Linear gain on the original track only, before mixing and limiting.
    pub gain: f64,
}

#[derive(Clone, Copy)]
struct Envelope {
    value: f64,
    rise: f64,
    fall: f64,
}

impl Envelope {
    fn new(rate: u32, rise: f64, fall: f64) -> Self {
        let coefficient = |seconds: f64| 1.0 - (-1.0_f64 / (f64::from(rate) * seconds)).exp();
        Self {
            value: 1.0,
            rise: coefficient(rise),
            fall: coefficient(fall),
        }
    }

    fn next(&mut self, target: f64) -> f64 {
        let speed = if target > self.value {
            self.rise
        } else {
            self.fall
        };
        self.value += (target - self.value) * speed;
        self.value
    }
}

/// Keeps gain envelopes between blocks, without storing audio.
pub struct Mixer {
    format: Format,
    effects: Effects,
    gate: Envelope,
    duck: Envelope,
}

impl Mixer {
    /// # Errors
    /// Gain must be finite and in the range 0 to 8.
    pub fn new(format: Format, effects: Effects) -> io::Result<Self> {
        if !(0.0..=8.0).contains(&effects.gain) {
            return Err(io::Error::new(InvalidInput, "gain outside 0..=8"));
        }
        Ok(Self {
            format,
            effects,
            gate: Envelope::new(format.rate, 0.003, 0.08),
            duck: Envelope::new(format.rate, 0.2, 0.02),
        })
    }

    /// Process one editor block. RMS windows restart per block, envelopes do not.
    /// For identical timing, pass 4096 frames per block except at EOF.
    ///
    /// # Errors
    /// Requires finite, interleaved samples and equally sized complete buffers.
    pub fn process(
        &mut self,
        original: &[f32],
        backing: Option<&[f32]>,
        out: &mut [f32],
    ) -> io::Result<()> {
        self.format.end(0, original)?;
        if original.len() != out.len() || backing.is_some_and(|b| b.len() != out.len()) {
            return Err(io::Error::new(InvalidInput, "audio block lengths differ"));
        }
        if original
            .iter()
            .chain(backing.unwrap_or_default())
            .any(|v| !v.is_finite())
        {
            return Err(io::Error::new(InvalidInput, "non-finite PCM sample"));
        }
        let channels = self.format.channels;
        let window = ((self.format.rate as usize + 50) / 100) * channels;
        for (i, input) in original.chunks(window).enumerate() {
            let begin = i * window;
            let range = begin..begin + input.len();
            let music = backing.map(|b| &b[range.clone()]);
            self.mix_window(input, music, &mut out[range]);
        }
        Ok(())
    }

    fn mix_window(&mut self, pcm: &[f32], music: Option<&[f32]>, out: &mut [f32]) {
        let energy: f64 = pcm.iter().map(|&v| f64::from(v) * f64::from(v)).sum();
        let rms = (energy / pcm.len() as f64).sqrt();
        let gate = if self.effects.gate && rms < 0.008 {
            0.04
        } else {
            1.0
        };
        let duck = if self.effects.duck && rms >= 0.02 {
            0.25
        } else {
            1.0
        };
        let channels = self.format.channels;
        for start in (0..pcm.len()).step_by(channels) {
            let volume = self.effects.gain * self.gate.next(gate);
            let bed = self.duck.next(duck);
            for i in start..start + channels {
                let bg = music.map_or(0.0, |m| f64::from(m[i]) * bed);
                out[i] = (f64::from(pcm[i]) * volume + bg).clamp(-1.0, 1.0) as f32;
            }
        }
    }
}
