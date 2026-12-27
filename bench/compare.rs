//! Reproducible macOS comparison. Run from the crate root after a release build.
use std::{
    fs::{self, File},
    io::{self, Seek, Write},
    process::{Command, Stdio},
    time::Instant,
};

const RATE: usize = 48_000;
const REPEATS: usize = 120;
const RUNS: usize = 7;
const REEL: &str = "target/release/reeltools";

fn fixture() -> io::Result<File> {
    let path = format!("target/compare-{}.f32le", std::process::id());
    let mut file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)?;
    // macOS keeps the data accessible via the handle and reclaims it even on a failed check.
    fs::remove_file(path)?;
    let mut cycle = Vec::with_capacity(5 * RATE * 8);
    for i in 0..5 * RATE {
        let (l, r): (f32, f32) = if (2 * RATE..7 * RATE / 2).contains(&i) {
            (0.001, -0.001)
        } else if i % 5 == 0 {
            (0.0, -0.5)
        } else {
            (0.25, 0.125)
        };
        cycle.extend(l.to_le_bytes());
        cycle.extend(r.to_le_bytes());
    }
    for _ in 0..REPEATS {
        file.write_all(&cycle)?;
    }
    file.flush()?;
    Ok(file)
}

fn check_ffmpeg(log: &str, task: &str) {
    if task == "peak" {
        assert!(
            log.contains("Min level: -0.500000") && log.contains("Max level: 0.250000"),
            "{log}"
        );
        return;
    }
    for (label, offset) in [("silence_start: ", 2.0), ("silence_end: ", 3.5)] {
        let found: Vec<_> = log
            .lines()
            .filter_map(|line| line.split_once(label))
            .map(|(_, value)| {
                value
                    .split_whitespace()
                    .next()
                    .unwrap()
                    .parse::<f64>()
                    .unwrap()
            })
            .collect();
        assert_eq!(found.len(), REPEATS, "{log}");
        for (i, time) in found.iter().enumerate() {
            assert!((time - (i * 5) as f64 - offset).abs() < 1.0 / RATE as f64);
        }
    }
}

fn check_reel(data: &[u8], task: &str) {
    if task == "peak" {
        assert_eq!(data, b"{\"peak\":0.5,\"gain\":1.78}\n");
        return;
    }
    let expected: Vec<_> = (0..REPEATS)
        .map(|i| format!("[{}.15,{}.35]", i * 5 + 2, i * 5 + 3))
        .collect();
    assert_eq!(data, format!("[{}]\n", expected.join(",")).as_bytes());
}

fn measure(file: &mut File, task: &str, ffmpeg: bool) -> io::Result<(f64, u64)> {
    let mut cmd = Command::new("/usr/bin/time");
    file.rewind()?;
    cmd.arg("-l").stdin(Stdio::from(file.try_clone()?));
    if ffmpeg {
        let filter = if task == "silence" {
            "silencedetect=noise=0.005:duration=1"
        } else {
            "astats=reset=0:measure_perchannel=none:measure_overall=Min_level+Max_level"
        };
        cmd.args([
            "ffmpeg",
            "-hide_banner",
            "-nostats",
            "-f",
            "f32le",
            "-ar",
            "48000",
            "-ac",
            "2",
            "-i",
            "pipe:0",
            "-af",
            filter,
            "-c:a",
            "pcm_f32le",
            "-f",
            "null",
            "-",
        ]);
    } else {
        cmd.args([REEL, task, "48000", "2"]);
    }
    let start = Instant::now();
    let result = cmd.output()?;
    let millis = start.elapsed().as_secs_f64() * 1_000.0;
    let log = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{log}");
    if ffmpeg {
        check_ffmpeg(&log, task);
    } else {
        check_reel(&result.stdout, task);
    }
    let rss = log
        .lines()
        .find_map(|line| line.split_once("maximum resident set size"))
        .expect("macOS /usr/bin/time -l")
        .0
        .trim()
        .parse::<u64>()
        .unwrap();
    Ok((millis, rss))
}

fn main() -> io::Result<()> {
    let mut file = fixture()?;
    for task in ["silence", "peak"] {
        let mut timings = [Vec::new(), Vec::new()];
        let mut rss = [Vec::new(), Vec::new()];
        for i in 0..=RUNS {
            for reference in [i % 2 == 0, i % 2 != 0] {
                let (wall, peak) = measure(&mut file, task, reference)?;
                if i != 0 {
                    timings[usize::from(reference)].push(wall);
                    rss[usize::from(reference)].push(peak);
                }
            }
        }
        for (n, name) in ["reeltools", "ffmpeg"].iter().enumerate() {
            timings[n].sort_by(f64::total_cmp);
            rss[n].sort_unstable();
            println!(
                "{task} {name} median {:.2} ms, median peak RSS {:.2} MiB, range {:.2}..{:.2} ms",
                timings[n][RUNS / 2],
                rss[n][RUNS / 2] as f64 / 1_048_576.0,
                timings[n][0],
                timings[n][RUNS - 1]
            );
        }
    }
    Ok(())
}
