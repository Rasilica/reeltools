use crate::{invalid, read_block};
use reeltools::audio::{Analysis, Effects, Format, Mixer, gain};
use std::{
    ffi::OsStr,
    fs::File,
    io::{self, BufWriter, Read, Seek, Write},
};

const FRAMES: usize = 4096;

struct Block {
    bytes: Vec<u8>,
    samples: Vec<f32>,
    channels: usize,
}

impl Block {
    fn new(format: Format) -> Self {
        let n = FRAMES * format.channels();
        Self {
            bytes: vec![0; n * 4],
            samples: vec![0.0; n],
            channels: format.channels(),
        }
    }

    fn read(&mut self, input: &mut impl Read) -> io::Result<usize> {
        let len = read_block(input, &mut self.bytes)?;
        if !len.is_multiple_of(self.channels * 4) {
            return Err(invalid("truncated interleaved f32le frame"));
        }
        for (out, bytes) in self
            .samples
            .iter_mut()
            .zip(self.bytes[..len].as_chunks::<4>().0)
        {
            *out = f32::from_le_bytes(*bytes);
        }
        Ok(len / 4)
    }
}

fn write_pcm(bytes: &mut [u8], samples: &[f32], output: &mut impl Write) -> io::Result<()> {
    for (out, sample) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(samples) {
        *out = sample.to_le_bytes();
    }
    output.write_all(&bytes[..samples.len() * 4])
}

pub fn silence(format: Format, output: &mut impl Write) -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut out = BufWriter::new(output);
    let mut scan = Analysis::new(format);
    let mut block = Block::new(format);
    let mut at = 0;
    let mut gaps = Vec::new();
    let mut separator = "";
    write!(out, "[")?;
    loop {
        let n = block.read(&mut input)?;
        if n == 0 {
            break;
        }
        scan.push(at, &block.samples[..n], |gap| gaps.push(gap))?;
        at += (n / format.channels()) as u64;
        for gap in gaps.drain(..) {
            write!(out, "{separator}[{},{}]", gap.from, gap.to)?;
            separator = ",";
        }
    }
    writeln!(out, "]")?;
    out.flush()
}

fn peak(input: &mut impl Read, block: &mut Block) -> io::Result<f32> {
    let mut peak = 0.0_f32;
    loop {
        let n = block.read(input)?;
        if n == 0 {
            return Ok(peak);
        }
        peak = peak.max(reeltools::audio::peak(&block.samples[..n])?);
    }
}

pub fn report_peak(format: Format, output: &mut impl Write) -> io::Result<()> {
    let value = peak(&mut io::stdin().lock(), &mut Block::new(format))?;
    writeln!(
        output,
        "{{\"peak\":{},\"gain\":{}}}",
        f64::from(value),
        gain(value)
    )
}

pub fn normalize(format: Format, source: &OsStr, output: &mut impl Write) -> io::Result<()> {
    let mut input = File::open(source)?;
    let mut block = Block::new(format);
    let multiplier = gain(peak(&mut input, &mut block)?);
    input.rewind()?;
    loop {
        let n = block.read(&mut input)?;
        if n == 0 {
            return Ok(());
        }
        for sample in &mut block.samples[..n] {
            *sample = (f64::from(*sample) * multiplier).clamp(-1.0, 1.0) as f32;
        }
        write_pcm(&mut block.bytes, &block.samples[..n], output)?;
    }
}

pub fn gate(format: Format, output: &mut impl Write) -> io::Result<()> {
    mix(format, None, output)
}

pub fn duck(format: Format, background: &OsStr, output: &mut impl Write) -> io::Result<()> {
    let track = File::open(background)?;
    if !track
        .metadata()?
        .len()
        .is_multiple_of((format.channels() * 4) as u64)
    {
        return Err(invalid("truncated background audio"));
    }
    mix(format, Some(track), output)
}

fn mix(format: Format, mut backing: Option<File>, output: &mut impl Write) -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut block = Block::new(format);
    let mut music = backing.as_ref().map(|_| Block::new(format));
    let mut result = vec![0.0; block.samples.len()];
    let mut mixer = Mixer::new(
        format,
        Effects {
            gate: backing.is_none(),
            duck: backing.is_some(),
            gain: 1.0,
        },
    )?;
    loop {
        let n = block.read(&mut input)?;
        if n == 0 {
            return Ok(());
        }
        let bg = if let (Some(file), Some(track)) = (&mut backing, &mut music) {
            let count = track.read(file)?;
            track.samples[count..].fill(0.0);
            Some(&track.samples[..n])
        } else {
            None
        };
        mixer.process(&block.samples[..n], bg, &mut result[..n])?;
        write_pcm(&mut block.bytes, &result[..n], output)?;
    }
}
