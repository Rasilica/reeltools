use super::*;

#[test]
fn exported_audio_calls_reject_bad_offsets_and_lengths_without_a_js_guard() {
    assert_eq!(rt_scan(0.0, 1), -1);
    assert!(!rt_mix(2, true));
    assert_eq!(rt_buffer(0), 0);
    assert!(!rt_audio(0, 2, false, true, 1.0));
    assert!(!rt_audio(48000, 2, true, true, f64::INFINITY));
    assert!(rt_audio(48000, 2, true, true, 1.0));
    let inputs = [rt_buffer(0), rt_buffer(1), rt_buffer(2)];
    assert!(
        inputs
            .iter()
            .all(|&offset| offset != 0 && offset.is_multiple_of(4))
    );
    assert!(rt_buffer(3).is_multiple_of(8));
    assert_eq!(rt_buffer(4), 0);
    assert_eq!(rt_scan(0.0, usize::MAX), -1);
    assert_eq!(rt_scan(0.0, 1), -1);
    for start in [-1.0, 0.1, f64::NAN, f64::INFINITY, 9_007_199_254_740_992.0] {
        assert_eq!(rt_scan(start, 2), -1);
    }
    assert!(!rt_mix(BLOCK * 2 + 1, false));
    assert_eq!(rt_scan(0.0, BLOCK * 2), 0);
    assert!(rt_mix(BLOCK * 2, true));
    assert_eq!(rt_peak().to_bits(), 0.0f32.to_bits());
    assert_eq!(rt_gain().to_bits(), 1.0f64.to_bits());
    assert_eq!(inputs, [rt_buffer(0), rt_buffer(1), rt_buffer(2)]);
}

#[test]
fn invalid_filter_setup_does_not_discard_the_current_frame() {
    assert!(!rt_apply());
    for mode in 0..=3 {
        assert_ne!(rt_frame(3, 2, mode, 1, 0, 0, 3, 2), 0);
        assert!(rt_apply());
    }
    assert_eq!(rt_frame(0, 1, 2, 1, 0, 0, 1, 1), 0);
    assert_eq!(rt_frame(2, 1, 99, 1, 0, 0, 1, 1), 0);
    assert_eq!(rt_frame(2, 1, 0, 1, 0, 0, 3, 1), 0);
    assert!(rt_apply());
}
