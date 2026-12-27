//! Raw PCM and RGBA streams. No codec or editor process is needed.
#![forbid(unsafe_code)]

mod pcm;

use reeltools::{
    audio::Format,
    pixels::{Effect, Filter, Region, Size},
};
use std::{
    env,
    ffi::{OsStr, OsString},
    io::{self, ErrorKind, IsTerminal, Read, Write},
    process::ExitCode,
    str::FromStr,
};

const HELP: &str = "reeltools — process raw local media through standard input and output

  reeltools silence HZ CHANNELS              -> [[start_seconds,end_seconds],...]
  reeltools peak HZ CHANNELS                 -> {\"peak\":value,\"gain\":value}
  reeltools normalize HZ CHANNELS INPUT      -> normalized PCM (two passes over INPUT)
  reeltools gate HZ CHANNELS                 -> gated PCM
  reeltools duck HZ CHANNELS BACKGROUND      -> foreground plus ducked background
  reeltools mosaic WIDTH HEIGHT TILE [X Y W H]
  reeltools blur WIDTH HEIGHT RADIUS [X Y W H]
  reeltools key WIDTH HEIGHT green|blue [X Y W H]

Audio is interleaved f32le. INPUT and BACKGROUND are raw files of the same format.
Images are consecutive, packed RGBA8 frames. Optional rectangles use pixel coordinates.
Redirect binary output to a new file or pipe. Discard output if the exit status is nonzero.";

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, message)
}

fn number<T: FromStr>(value: &OsStr) -> io::Result<T> {
    value
        .to_str()
        .and_then(|text| text.parse().ok())
        .ok_or_else(|| invalid("expected an unsigned integer"))
}

fn region(args: &[OsString]) -> io::Result<Option<Region>> {
    match args {
        [] => Ok(None),
        [x, y, w, h] => Ok(Some(Region {
            x: number(x)?,
            y: number(y)?,
            width: number(w)?,
            height: number(h)?,
        })),
        _ => Err(invalid("expected a rectangle as X Y W H")),
    }
}

fn read_block(input: &mut impl Read, buffer: &mut [u8]) -> io::Result<usize> {
    let mut used = 0;
    while used < buffer.len() {
        match input.read(&mut buffer[used..]) {
            Ok(0) => break,
            Ok(n) => used += n,
            Err(err) if err.kind() == ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
    Ok(used)
}

fn images(size: Size, mut filter: Filter, output: &mut impl Write) -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut frame = vec![0; size.bytes()];
    loop {
        let n = read_block(&mut input, &mut frame)?;
        if n == 0 {
            return Ok(());
        }
        filter.apply(&mut frame[..n])?;
        output.write_all(&frame)?;
    }
}

fn run(args: &[OsString]) -> io::Result<()> {
    let mut output = io::stdout().lock();
    if let [flag] = args
        && (flag == "--help" || flag == "-h")
    {
        return writeln!(output, "{HELP}");
    }
    let [command, a, b, tail @ ..] = args else {
        return Err(invalid(HELP));
    };
    let name = command.to_str().ok_or_else(|| invalid(HELP))?;
    if output.is_terminal() && !matches!(name, "silence" | "peak") {
        return Err(invalid("redirect binary output to a file or pipe"));
    }
    match (name, tail) {
        ("silence" | "peak" | "gate", []) | ("normalize" | "duck", [_]) => {
            let format = Format::new(number(a)?, number(b)?)?;
            match name {
                "silence" => pcm::silence(format, &mut output)?,
                "peak" => pcm::report_peak(format, &mut output)?,
                "gate" => pcm::gate(format, &mut output)?,
                "normalize" => pcm::normalize(format, &tail[0], &mut output)?,
                "duck" => pcm::duck(format, &tail[0], &mut output)?,
                _ => return Err(invalid(HELP)),
            }
        }
        ("mosaic" | "blur" | "key", [value, rect @ ..]) => {
            let size = Size::new(number(a)?, number(b)?)?;
            let effect = match name {
                "mosaic" => Effect::Mosaic(number(value)?),
                "blur" => Effect::Blur(number(value)?),
                "key" if value == "green" => Effect::GreenKey,
                "key" if value == "blue" => Effect::BlueKey,
                _ => return Err(invalid("expected green or blue for key")),
            };
            images(size, Filter::new(size, region(rect)?, effect)?, &mut output)?;
        }
        _ => return Err(invalid(HELP)),
    }
    output.flush()
}

fn main() -> ExitCode {
    match run(&env::args_os().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("reeltools: {error}");
            ExitCode::FAILURE
        }
    }
}
