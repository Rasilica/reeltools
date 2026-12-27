//! Effects on tightly packed, straight-alpha RGBA8. One filter can process a stream of frames.
use std::io::{self, ErrorKind::InvalidInput};

#[derive(Debug, Clone, Copy)]
pub struct Size {
    width: usize,
    height: usize,
}

impl Size {
    /// # Errors
    /// Each dimension must be 1..=16384 and the frame at most 64 megapixels.
    pub fn new(width: usize, height: usize) -> io::Result<Self> {
        if !(1..=16384).contains(&width)
            || !(1..=16384).contains(&height)
            || width * height > 64_000_000
        {
            return Err(io::Error::new(InvalidInput, "invalid frame dimensions"));
        }
        Ok(Self { width, height })
    }

    #[must_use]
    pub const fn bytes(self) -> usize {
        self.width * self.height * 4
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

#[derive(Debug, Clone, Copy)]
pub enum Effect {
    Mosaic(usize),
    Blur(usize),
    GreenKey,
    BlueKey,
}

/// Owns at most one line of scratch storage, only needed for blur.
pub struct Filter {
    size: Size,
    region: Region,
    effect: Effect,
    line: Vec<[u8; 3]>,
}

impl Filter {
    /// # Errors
    /// The rectangle must be non-empty and fully inside the frame. Tile size
    /// and blur radius are in pixels and must be positive.
    pub fn new(size: Size, region: Option<Region>, effect: Effect) -> io::Result<Self> {
        let r = region.unwrap_or(Region {
            x: 0,
            y: 0,
            width: size.width,
            height: size.height,
        });
        if r.width == 0
            || r.height == 0
            || r.width > size.width
            || r.height > size.height
            || r.x > size.width - r.width
            || r.y > size.height - r.height
        {
            return Err(io::Error::new(InvalidInput, "region outside frame"));
        }
        let line = match effect {
            Effect::Mosaic(0) | Effect::Blur(0) => {
                return Err(io::Error::new(InvalidInput, "size must be positive"));
            }
            Effect::Blur(_) => vec![[0; 3]; r.width.max(r.height)],
            Effect::Mosaic(_) | Effect::GreenKey | Effect::BlueKey => Vec::new(),
        };
        Ok(Self {
            size,
            region: r,
            effect,
            line,
        })
    }

    /// Process the supplied working frame in place. Mask edges are clamped to the region.
    ///
    /// # Errors
    /// Returns an error without touching a buffer that has the wrong byte count.
    pub fn apply(&mut self, rgba: &mut [u8]) -> io::Result<()> {
        if rgba.len() != self.size.bytes() {
            return Err(io::Error::new(InvalidInput, "wrong RGBA frame length"));
        }
        let (pixels, _) = rgba.as_chunks_mut::<4>();
        let r = self.region;
        let width = self.size.width;
        let data = &mut pixels[r.y * width + r.x..];
        match self.effect {
            Effect::Mosaic(tile) => mosaic(
                data,
                width,
                (r.width, r.height, tile.min(r.width.max(r.height))),
            ),
            Effect::Blur(radius) => {
                for y in 0..r.height {
                    blur(
                        &mut data[y * width..],
                        &mut self.line[..r.width],
                        (1, radius.min(r.width)),
                    );
                }
                for x in 0..r.width {
                    blur(
                        &mut data[x..],
                        &mut self.line[..r.height],
                        (width, radius.min(r.height)),
                    );
                }
            }
            Effect::GreenKey | Effect::BlueKey => {
                let key = if matches!(self.effect, Effect::GreenKey) {
                    1
                } else {
                    2
                };
                for row in data.chunks_mut(width).take(r.height) {
                    key_pixels(&mut row[..r.width], key);
                }
            }
        }
        Ok(())
    }
}

fn key_pixels(pixels: &mut [[u8; 4]], key: usize) {
    for p in pixels {
        let excess = i16::from(p[key]) - i16::from(p[0].max(p[3 - key]));
        if excess > 20 {
            let opacity = f64::from((90 - excess).max(0)) / 70.0;
            p[3] = (f64::from(p[3]) * opacity).round_ties_even() as u8;
        }
    }
}

fn mosaic(data: &mut [[u8; 4]], stride: usize, (width, height, tile): (usize, usize, usize)) {
    for y in (0..height).step_by(tile) {
        let rows = tile.min(height - y);
        for x in (0..width).step_by(tile) {
            let cols = tile.min(width - x);
            let start = y * stride + x;
            let mut sum = [0_u64; 3];
            for row in data[start..].chunks(stride).take(rows) {
                for p in &row[..cols] {
                    for c in 0..3 {
                        sum[c] += u64::from(p[c]);
                    }
                }
            }
            let average = sum.map(|v| (v as f64 / (rows * cols) as f64).round_ties_even() as u8);
            for row in data[start..].chunks_mut(stride).take(rows) {
                for p in &mut row[..cols] {
                    p[..3].copy_from_slice(&average);
                }
            }
        }
    }
}

fn blur(data: &mut [[u8; 4]], line: &mut [[u8; 3]], (stride, radius): (usize, usize)) {
    let mut sum = [0_u32; 3];
    let (mut left, mut right) = (0, 0);
    for i in 0..line.len() {
        while right < line.len() && right <= i + radius {
            for c in 0..3 {
                sum[c] += u32::from(data[right * stride][c]);
            }
            right += 1;
        }
        if left + radius < i {
            for c in 0..3 {
                sum[c] -= u32::from(data[left * stride][c]);
            }
            left += 1;
        }
        line[i] = sum.map(|v| (f64::from(v) / (right - left) as f64).round_ties_even() as u8);
    }
    for (p, rgb) in data.iter_mut().step_by(stride).zip(line) {
        p[..3].copy_from_slice(rgb);
    }
}
