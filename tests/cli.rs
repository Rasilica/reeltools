use std::fs::{self, File};
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_reeltools"))
        .args(args)
        .env("PATH", "")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    let data = input.to_vec();
    let sender = std::thread::spawn(move || pipe.write_all(&data));
    let output = child.wait_with_output().unwrap();
    sender.join().unwrap().unwrap();
    output
}

fn ok(args: &[&str], input: &[u8]) -> Vec<u8> {
    let result = run(args, input);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

fn bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn with_file(label: &str, contents: &[u8], check: impl FnOnce(&str)) {
    let path = std::env::temp_dir().join(format!("reeltools-{}-{label}.f32le", std::process::id()));
    File::create_new(&path)
        .unwrap()
        .write_all(contents)
        .unwrap();
    check(path.to_str().unwrap());
    assert_eq!(fs::read(&path).unwrap(), contents);
    fs::remove_file(path).unwrap();
}

#[test]
fn prints_seconds_across_stream_blocks_and_does_not_cut_the_ends() {
    let mut data = vec![0.0; 16000 * 2];
    data[3999 * 2 + 1] = 0.5;
    data[8000 * 2] = -0.5;
    data[14000 * 2] = 0.1;
    let result = ok(&["silence", "4000", "2"], &bytes(&data));
    assert_eq!(result, b"[[1.15,1.85],[2.15025,3.35]]\n");
    assert_eq!(ok(&["silence", "48000", "2"], &[]), b"[]\n");
}

#[test]
fn peak_uses_both_channels_and_a_second_pass_normalizes_the_entire_file() {
    let mut data = vec![0.25; 10000];
    data[9999] = -0.5;
    let source = bytes(&data);
    assert_eq!(
        ok(&["peak", "48000", "2"], &source),
        b"{\"peak\":0.5,\"gain\":1.78}\n"
    );
    with_file("normalize", &source, |path| {
        let mut expected = vec![0.445; 10000];
        expected[9999] = -0.89;
        assert_eq!(
            ok(&["normalize", "48000", "2", path], &[]),
            bytes(&expected)
        );
    });
}

#[test]
fn peak_json_retains_the_sample_value_read_by_the_browser() {
    let result = ok(&["peak", "8000", "1"], &bytes(&[-0.1]));
    assert_eq!(result, b"{\"peak\":0.10000000149011612,\"gain\":8}\n");
}

#[test]
fn peak_accepts_signed_zero_and_rejects_invalid_values_late_in_a_stream() {
    assert_eq!(
        ok(&["peak", "48000", "1"], &bytes(&[-0.0, 0.0])),
        b"{\"peak\":0,\"gain\":1}\n"
    );
    for v in [f32::NEG_INFINITY, f32::INFINITY, -f32::NAN] {
        let mut raw = vec![-0.5; 4101];
        raw[4098] = v;
        let out = run(&["peak", "48000", "1"], &bytes(&raw));
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn gate_writes_interleaved_floats_and_pads_a_short_background_with_zeros() {
    let levels = bytes(&vec![0.002; 16000]);
    let output = ok(&["gate", "8000", "2"], &levels);
    assert_eq!(output.len(), levels.len());
    let last = f32::from_le_bytes(output[output.len() - 4..].try_into().unwrap());
    assert!((last - 0.00008).abs() < 1e-6);
    with_file("duck", &bytes(&[0.25; 16]), |path| {
        let mut expected = vec![0.25; 16];
        expected.resize(22, 0.0);
        assert_eq!(
            ok(&["duck", "48000", "2", path], &bytes(&[0.0; 22])),
            bytes(&expected)
        );
    });
}

#[test]
fn repeated_frames_are_independent_and_only_the_selected_region_is_changed() {
    let rgba = [
        0, 255, 0, 255, 0, 255, 0, 160, 0, 0, 255, 255, 0, 0, 255, 160,
    ];
    let keyed = ok(&["key", "2", "1", "green", "1", "0", "1", "1"], &rgba);
    assert_eq!(
        keyed,
        [0, 255, 0, 255, 0, 255, 0, 0, 0, 0, 255, 255, 0, 0, 255, 160]
    );
    assert_eq!(ok(&["key", "2", "1", "blue"], &rgba)[15], 0);
    let mixed = [0, 0, 0, 42, 255, 0, 0, 17];
    for command in ["blur", "mosaic"] {
        assert_eq!(
            ok(&[command, "2", "1", "2"], &mixed),
            [128, 0, 0, 42, 128, 0, 0, 17]
        );
    }
}

#[test]
fn malformed_streams_and_unusable_settings_fail() {
    let cases: &[(&[&str], &[u8])] = &[
        (&[], &[]),
        (&["mix"], &[]),
        (&["silence", "48000", "2"], &[0; 7]),
        (&["gate", "48000", "2"], &[0; 4]),
        (&["peak", "0", "2"], &[]),
        (&["peak", "8000", "1"], &f32::NAN.to_le_bytes()),
        (&["blur", "1", "2", "3"], &[0; 7]),
        (&["key", "1", "2", "red"], &[]),
        (&["mosaic", "5", "1", "0"], &[]),
        (&["blur", "1", "2", "3", "0", "0", "1"], &[]),
        (&["key", "1", "2", "green", "0", "1", "1", "2"], &[]),
        (&["duck", "44100", "2", "does-not-exist.f32le"], &[]),
        (&["normalize", "44100", "2"], &[]),
    ];
    for (args, input) in cases {
        let out = run(args, input);
        assert!(!out.status.success() && !out.stderr.is_empty(), "{args:?}");
    }
    with_file("partial", &[0; 7], |path| {
        assert!(!run(&["duck", "8000", "2", path], &[]).status.success());
    });
}
