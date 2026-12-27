use reeltools::audio::{Analysis, Format, Gap, gain};

fn stereo() -> Format {
    Format::new(100, 2).unwrap()
}

#[test]
fn a_pause_across_packets_is_trimmed_only_between_known_sounds() {
    let mut scan = Analysis::new(stereo());
    let mut gaps = vec![];
    let mut samples = vec![0.0; 500];
    samples[199] = -0.5;
    samples[400] = 0.25;
    for (index, chunk) in samples.chunks(50).enumerate() {
        scan.push(index as u64 * 25, chunk, |gap| gaps.push(gap))
            .unwrap();
    }
    assert_eq!(
        gaps,
        [Gap {
            from: 1.15,
            to: 1.85
        }]
    );
    assert_eq!(scan.peak(), 0.5);
}

#[test]
fn either_channel_can_interrupt_a_gap_and_missing_samples_never_count_as_silence() {
    let mut samples = vec![0.0; 204];
    samples[0] = 0.5;
    samples[202] = 0.5;
    for value in [0.5, -0.5, f32::NAN, f32::INFINITY] {
        samples[101] = value;
        let mut scan = Analysis::new(stereo());
        scan.push(0, &samples, |_| panic!("invalid cut")).unwrap();
    }
    let mut scan = Analysis::new(stereo());
    scan.push(0, &[0.0, 0.25], |_| panic!("leading silence"))
        .unwrap();
    scan.push(200, &[0.25, 0.0], |_| panic!("missing packet"))
        .unwrap();
    scan.push(201, &[0.0; 300], |_| panic!("trailing silence"))
        .unwrap();
}

#[test]
fn gap_ends_and_peak_do_not_depend_on_packet_boundaries() {
    let mut pcm = [0.0; 605];
    for i in [0, 100, 201, 303, 403, 604] {
        pcm[i] = -0.125;
    }
    for width in 1..=pcm.len() {
        let mut scan = Analysis::new(Format::new(100, 1).unwrap());
        let mut got = vec![];
        for (n, chunk) in pcm.chunks(width).enumerate() {
            scan.push((n * width) as u64, chunk, |g| got.push(g))
                .unwrap();
        }
        assert_eq!(
            got,
            [
                Gap {
                    from: 1.16,
                    to: 1.86
                },
                Gap {
                    from: 2.17,
                    to: 2.88
                },
                Gap {
                    from: 4.19,
                    to: 5.89
                }
            ]
        );
        assert_eq!(scan.peak(), 0.125);
    }
}

#[test]
fn every_channel_count_agrees_at_the_exact_silence_threshold() {
    let quiet = 0.005_f32;
    assert!(f64::from(quiet) < 0.005);
    for channels in [1, 2, 3, 6, 32] {
        let mut pcm = vec![-quiet; 205 * channels];
        pcm[channels - 1] = quiet.next_up();
        pcm[101 * channels] = -0.75;
        pcm[102 * channels] = -f32::NAN;
        pcm[204 * channels] = 0.25;
        let mut scan = Analysis::new(Format::new(100, channels).unwrap());
        let mut found = Vec::new();
        scan.push(0, &pcm, |g| found.push(g)).unwrap();
        assert_eq!(
            found,
            [Gap {
                from: 0.16,
                to: 0.86
            }]
        );
        assert_eq!(scan.peak(), 0.75);
    }
}

#[test]
fn peak_gain_limits_boost_and_leaves_near_silence_alone() {
    for (peak, expected) in [
        (0.0, 1.0),
        (0.002, 1.0),
        (0.05, 8.0),
        (0.5, 1.78),
        (2.0, 0.445),
    ] {
        assert!((gain(peak) - expected).abs() < 1e-6);
    }
}

#[test]
fn peak_checks_the_whole_block_and_does_not_require_a_stream() {
    use reeltools::audio::peak;
    assert_eq!(peak(&[]).unwrap(), 0.0);
    assert_eq!(peak(&[-0.8, 0.2]).unwrap(), 0.8);
    for bad in [-f32::INFINITY, f32::NAN, f32::INFINITY] {
        assert!(peak(&[0.6, bad, -1.0]).is_err());
        assert!(peak(&[bad, -1.0]).is_err());
    }
}

#[test]
fn invalid_stream_descriptions_and_truncated_frames_are_rejected() {
    for (rate, channels) in [(0, 1), (48000, 0), (48000, 256), (u32::MAX, 2)] {
        assert!(Format::new(rate, channels).is_err());
    }
    let mut scan = Analysis::new(stereo());
    assert!(scan.push(0, &[1.0], |_| {}).is_err());
    assert!(scan.push(u64::MAX, &[0.0; 2], |_| {}).is_err());
}
