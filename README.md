<h1 align="center">reeltools</h1>
<p align="center">Process raw audio and image frames locally with eight Rust tools.</p>
<p align="center">
  <img alt="release v0.1.0" src="https://img.shields.io/badge/release-v0.1.0-087f70?style=flat-square">
  <img alt="license MIT" src="https://img.shields.io/badge/license-MIT-526378?style=flat-square">
  <img alt="language Rust" src="https://img.shields.io/badge/language-Rust-3568a5?style=flat-square">
  <img alt="target WASM" src="https://img.shields.io/badge/target-WASM-7857a2?style=flat-square">
</p>
<p align="center">
  <a href="https://rasilica.github.io/reeltools/"><img src="docs/demo.png" width="540" alt="reeltools · Process raw audio and image frames locally with eight Rust tools."></a>
</p>
<p align="center">
  <strong><a href="https://rasilica.github.io/reeltools/">Try the demo</a></strong> ·
  <a href="https://github.com/Rasilica/reeltools/releases/tag/v0.1.0">Downloads</a> ·
  <a href="README.ko.md">한국어</a>
</p>

For developers working with f32le audio or RGBA8 frames. Try the built-in samples.

```sh
cargo install --git https://github.com/Rasilica/reeltools --tag v0.1.0 --locked reeltools
```

## Get started

Open **reeltools.html** in the unpacked folder. It marks two pauses in an eight-second test signal. Pick another operation in the left menu or the selector on narrow screens. Image operations have a built-in colour sample. There is no audio playback.

Choose a local file, enter its sample rate and channel count or frame dimensions, run the tool and save the result. Check the values carefully because raw data has no format metadata. For PCM or RGBA output above 32 MiB the page needs a browser that can write directly to a selected file. Use the CLI if that feature is unavailable. Silence and peak reports have no such size limit.

- Audio must be headerless, interleaved little-endian 32-bit float PCM (`f32le`). Each sample frame contains one value per channel. Rates range from 100 to 768,000 Hz and channel counts from 1 to 32.
- Images must be tightly packed RGBA8 with straight alpha. Use one byte each for red, green, blue and alpha, with no row padding. Multiple same-size frames can follow one another. The limit per dimension is 16,384 pixels and per frame is 64 million pixels.
- Decode containers and encoded files such as MP4, MP3, WAV or PNG to raw samples or frames first. Changing the extension does not convert the data.

## Command line

Run these commands from the unpacked folder. For a source build use `./target/release/reeltools` in place of `./reeltools`. Always redirect output to a new file. The shell truncates the destination of `>` before starting the program. Discard any partial output on failure.

```sh
./reeltools silence 48000 2 < voice.f32le
./reeltools peak 48000 2 < voice.f32le
./reeltools normalize 48000 2 voice.f32le > normalized.f32le
./reeltools gate 48000 2 < voice.f32le > gated.f32le
./reeltools duck 48000 2 bed.f32le < voice.f32le > mixed.f32le
./reeltools mosaic 1920 1080 12 100 50 400 300 < frames.rgba > mosaic.rgba
./reeltools blur 1920 1080 8 < frames.rgba > blurred.rgba
./reeltools key 1920 1080 green < frames.rgba > keyed.rgba
```

| Command | Behaviour |
| --- | --- |
| `silence` | Detects interior pauses of at least one second in which every channel stays below 0.005 in magnitude. Leaves 0.15 s on each side. Prints `[[start,end],…]` JSON in seconds. No audio is removed. |
| `peak` | Reports the largest absolute sample and a linear gain, for example `{"peak":0.5,"gain":1.78}`. |
| `normalize` | Reads the named file twice, targets a peak of 0.89 and caps gain at 8. Leaves peaks below 0.005 unchanged. |
| `gate` | Smoothly lowers the gain toward 4% when the RMS in a roughly 10 ms window falls below 0.008. |
| `duck` | Mixes matching background PCM, reducing its target level to 25% when the foreground RMS reaches 0.02. Pads short backgrounds with silence and stops at the end of the foreground. |
| `mosaic` | Averages RGB within each tile of the specified pixel size and preserves alpha. |
| `blur` | Averages horizontally then vertically using a pixel radius, clamping edges to the selected region. |
| `key` | Reduces alpha in proportion to how much `green` or `blue` exceeds the other two channels. |

Append an optional `X Y WIDTH HEIGHT` rectangle to any image command. The origin is the top left. By default the entire frame is processed. The offline page also accepts a rectangle and previews the first frame. The CLI reads blocks of 4,096 sample frames or one RGBA frame at a time. Blur uses one additional line of scratch space.

## Tools

**Audio** · silence detection, peak measurement, normalization, noise gate, ducking

**Frames** · mosaic, blur, chroma key

## Rust and browser integration

`src/main.rs` → `src/lib.rs` ← `web/`

For JavaScript, download `reeltools-0.1.0.tgz` from the release and run `npm install ./reeltools-0.1.0.tgz`. Import `loadReelTools` from `reeltools`. Serve the bundled WASM next to the module or supply its bytes explicitly. To package from the source checkout, run `npm pack` after the web build.

Add `reeltools = { path = "reeltools" }` to your Cargo dependencies, adjusting the source path as needed. The first argument to `Analysis::push` is the starting sample frame. A discontinuity or a non-finite sample breaks a pause. Use `audio::peak` to check an isolated block.

```rust
use reeltools::audio::{Analysis, Format};
use reeltools::pixels::{Effect, Filter, Size};

fn main() -> std::io::Result<()> {
    let mut analysis = Analysis::new(Format::new(48_000, 2)?);
    let pcm = [0.25, -0.5];
    analysis.push(0, &pcm, |gap| println!("{} {}", gap.from, gap.to))?;
    assert_eq!(analysis.peak(), 0.5);

    let mut frame = [0, 255, 0, 255];
    Filter::new(Size::new(1, 1)?, None, Effect::GreenKey)?.apply(&mut frame)?;
    assert_eq!(frame[3], 0);
    Ok(())
}
```

Place `reeltools.mjs` and `reeltools.wasm` together in your app. The loader fetches the adjacent WASM file by default. You can also supply the bytes with `loadReelTools(bytes)`. In this example `pcm` and `background` are equal-length `Float32Array` buffers and `rgba` is a single frame in a `Uint8Array` or `Uint8ClampedArray`.

```js
import { loadReelTools } from './reeltools.mjs'

const tools = await loadReelTools()
const scan = tools.audio(48000, 2)
const gaps = scan.scan(pcm)
const fixed = tools.audio(48000, 2, { gain: scan.gain }).process(pcm)
const fx = tools.audio(48000, 2, { gate: true, duck: true })
const mixed = fx.process(pcm, background)
const mask = tools.filter(1920, 1080, 'blur', 8, [100, 50, 400, 300])
const blurred = mask(rgba)
```

`scan` returns pauses completed in the current call. For normalization, scan the whole input first, then read it again with a fixed gain. Reuse each analyser and mixer across its stream. Long arrays are split into blocks of 4,096 frames. For identical gate and duck timing to the CLI, call with multiples of 4,096 frames except at the end. Pass a reusable destination with `process(pcm, background, out)` or `mask(rgba, out)`. In-place PCM processing is supported. Partial overlap is rejected.

## Build and test from source

Run from the crate root. The two crates use Rust edition 2024 and the standard library. Install the `wasm32-unknown-unknown` target before the web build. Web tests need Node.js 22 or later. The last command also needs Playwright, Chrome, Firefox and WebKit.

```sh
cargo build --release --locked --offline
cargo test --release --workspace --locked --offline
cargo build --release --locked --offline -p reeltools-web --target wasm32-unknown-unknown
cargo run --release --locked --offline --example pack
node --test tests/web.mjs
node --test --test-concurrency=1 tests/browser.mjs tests/page.mjs
```

The CLI is written to `target/release/reeltools`. The standalone HTML file and the two browser module files are written to `target/browser/`. The HTML can be moved by itself.

## Benchmark

On an Apple M4 Pro running macOS 27.3.1, both programs read the same 230.4 MB fixture through standard input. It contains ten minutes of synthetic 48 kHz stereo f32le. After one warm-up, the harness runs each command seven times in alternating order. Figures are the medians of elapsed time including process startup and peak resident memory from `/usr/bin/time -l`.

| Task | reeltools | FFmpeg 7.1 |
| --- | --- | --- |
| Silence detection | 49.13 ms · 1.73 MiB | 67.63 ms · 19.27 MiB |
| Peak measurement | 24.12 ms · 1.73 MiB | 130.61 ms · 16.62 MiB |

FFmpeg uses `silencedetect` or `astats` limited to the overall minimum and maximum. Its PCM output is discarded. Each run checks the expected peak or all 120 interval boundaries, accounting for the 0.15 s margins in reeltools. The figures cover these commands and this fixture only. They exclude compressed input decoding and the browser interface. To reproduce on macOS with FFmpeg installed, run after a release build.

```sh
rustc --edition=2024 -O bench/compare.rs -o target/compare
target/compare
```

[MIT license](LICENSE)
