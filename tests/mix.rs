use reeltools::audio::{Effects, Format, Mixer};

fn stereo() -> Format {
    Format::new(48000, 2).unwrap()
}

#[test]
fn speech_opens_the_gate_and_reduces_the_backing_then_it_recovers() {
    let mut mix = Mixer::new(
        stereo(),
        Effects {
            gate: true,
            duck: true,
            gain: 2.0,
        },
    )
    .unwrap();
    let mut out = vec![0.0; 8192];
    let speech = vec![0.1; 8192];
    let background = vec![0.2; 8192];
    let noise = vec![0.002; 8192];
    let silence = vec![0.0; 8192];
    for _ in 0..9 {
        mix.process(&noise, Some(&background), &mut out).unwrap();
    }
    assert!((out[8191] - 0.2).abs() < 0.0005);
    for _ in 0..2 {
        mix.process(&speech, Some(&background), &mut out).unwrap();
    }
    assert!((out[8191] - 0.25).abs() < 0.002);
    mix.process(&silence, Some(&background), &mut out).unwrap();
    assert!((out[0] - 0.05).abs() < 0.002 && out[8191] > 0.05);
    for _ in 0..15 {
        mix.process(&silence, Some(&background), &mut out).unwrap();
    }
    assert!((out[8191] - 0.2).abs() < 0.001);
    assert!(out.as_chunks::<2>().0.iter().all(|pair| pair[0] == pair[1]));
}

#[test]
fn gate_without_background_attenuates_room_noise_and_does_not_clip_loud_peaks() {
    let mut gate = Mixer::new(
        stereo(),
        Effects {
            gate: true,
            duck: false,
            gain: 1.0,
        },
    )
    .unwrap();
    let noise = vec![0.002; 8192];
    let mut result = vec![0.0; noise.len()];
    for _ in 0..10 {
        gate.process(&noise, None, &mut result).unwrap();
    }
    assert!((result[8191] - 0.00008).abs() < 0.000001);
    gate.process(&[2.0; 8192], None, &mut result).unwrap();
    assert_eq!(result[8191], 1.0);
}

#[test]
fn gain_is_for_original_only_and_sum_is_clamped() {
    let mut processor = Mixer::new(
        stereo(),
        Effects {
            gate: false,
            duck: false,
            gain: 2.0,
        },
    )
    .unwrap();
    let mut result = [0.0; 4];
    processor
        .process(&[0.001, 0.0, 1.0, -1.0], Some(&[0.2; 4]), &mut result)
        .unwrap();
    assert_eq!(result, [0.202, 0.2, 1.0, -1.0]);
}

#[test]
fn reject_invalid_gain_missing_samples_and_non_finite_data_before_writing() {
    for gain in [f64::NAN, -1.0, f64::INFINITY, 9.0] {
        assert!(
            Mixer::new(
                stereo(),
                Effects {
                    gate: true,
                    duck: false,
                    gain
                }
            )
            .is_err()
        );
    }
    let mut mix = Mixer::new(
        stereo(),
        Effects {
            gate: true,
            duck: true,
            gain: 1.0,
        },
    )
    .unwrap();
    let mut output = [0.7; 2];
    assert!(mix.process(&[0.0], None, &mut output).is_err());
    assert!(mix.process(&[0.0; 2], Some(&[0.0]), &mut output).is_err());
    assert!(mix.process(&[f32::NAN, 0.0], None, &mut output).is_err());
    assert!(
        mix.process(&[0.0; 2], Some(&[0.0, f32::INFINITY]), &mut output)
            .is_err()
    );
    assert_eq!(output, [0.7; 2]);
}
