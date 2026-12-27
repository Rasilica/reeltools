//! WebAssembly exports for reeltools.mjs. Each instance owns its working buffers.
//! The JS caller receives offsets into those buffers, never supplies a pointer.
use reeltools::{
    audio::{Analysis, Effects, Format, Mixer, gain},
    pixels::{Effect, Filter, Region, Size},
};
use std::cell::RefCell;

#[cfg(test)]
mod tests;

struct Stream {
    scan: Analysis,
    mix: Mixer,
    pcm: [Vec<f32>; 3],
    gaps: Vec<f64>,
}

thread_local! {
    static STREAM: RefCell<Option<Stream>> = const { RefCell::new(None) };
    static FRAME: RefCell<Option<(Filter, Vec<u8>)>> = const { RefCell::new(None) };
}

const BLOCK: usize = 4096;

// SAFETY: All exported symbols use the rt_ prefix and are unique in this cdylib.
#[unsafe(no_mangle)]
extern "C" fn rt_audio(rate: u32, channels: usize, gate: bool, duck: bool, gain: f64) -> bool {
    let Ok(format) = Format::new(rate, channels) else {
        return false;
    };
    let Ok(mix) = Mixer::new(format, Effects { gate, duck, gain }) else {
        return false;
    };
    STREAM.set(Some(Stream {
        scan: Analysis::new(format),
        mix,
        pcm: std::array::from_fn(|_| vec![0.0; BLOCK * channels]),
        gaps: Vec::with_capacity(2 * (BLOCK / rate as usize + 1)),
    }));
    true
}

#[unsafe(no_mangle)]
extern "C" fn rt_buffer(index: usize) -> usize {
    STREAM.with_borrow_mut(|state| {
        let Some(stream) = state else { return 0 };
        if index == 3 {
            return stream.gaps.as_ptr().addr();
        }
        stream
            .pcm
            .get_mut(index)
            .map_or(0, |v| v.as_mut_ptr().addr())
    })
}

#[unsafe(no_mangle)]
extern "C" fn rt_scan(start: f64, len: usize) -> i32 {
    STREAM.with_borrow_mut(|state| {
        let Some(stream) = state else { return -1 };
        let Some(samples) = stream.pcm[0].get(..len) else {
            return -1;
        };
        if !(0.0..=9_007_199_254_740_991.0).contains(&start) || start.fract() != 0.0 {
            return -1;
        }
        stream.gaps.clear();
        let result = stream.scan.push(start as u64, samples, |g| {
            stream.gaps.extend([g.from, g.to]);
        });
        if result.is_err() {
            return -1;
        }
        i32::try_from(stream.gaps.len()).unwrap_or(-1)
    })
}

#[unsafe(no_mangle)]
extern "C" fn rt_peak() -> f32 {
    STREAM.with_borrow(|s| s.as_ref().map_or(0.0, |a| a.scan.peak()))
}

#[unsafe(no_mangle)]
extern "C" fn rt_gain() -> f64 {
    gain(rt_peak())
}

#[unsafe(no_mangle)]
extern "C" fn rt_mix(len: usize, backing: bool) -> bool {
    STREAM.with_borrow_mut(|state| {
        let Some(stream) = state else { return false };
        let [original, music, output] = &mut stream.pcm;
        let Some(pcm) = original.get(..len) else {
            return false;
        };
        let bed = backing.then(|| &music[..len]);
        stream.mix.process(pcm, bed, &mut output[..len]).is_ok()
    })
}

#[unsafe(no_mangle)]
extern "C" fn rt_frame(
    width: usize,
    height: usize,
    mode: u32,
    amount: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
) -> usize {
    let Ok(size) = Size::new(width, height) else {
        return 0;
    };
    let effect = match mode {
        0 => Effect::Mosaic(amount),
        1 => Effect::Blur(amount),
        2 => Effect::GreenKey,
        3 => Effect::BlueKey,
        _ => return 0,
    };
    let region = Region {
        x,
        y,
        width: w,
        height: h,
    };
    let Ok(filter) = Filter::new(size, Some(region), effect) else {
        return 0;
    };
    let mut pixels = vec![0; size.bytes()];
    let offset = pixels.as_mut_ptr().addr();
    FRAME.set(Some((filter, pixels)));
    offset
}

#[unsafe(no_mangle)]
extern "C" fn rt_apply() -> bool {
    FRAME.with_borrow_mut(|state| {
        state
            .as_mut()
            .is_some_and(|(filter, pixels)| filter.apply(pixels).is_ok())
    })
}
