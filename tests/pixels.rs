use reeltools::pixels::{Effect, Filter, Region, Size};

fn row(effect: Effect) -> Vec<u8> {
    let mut rgba: Vec<u8> = [0, 0, 255, 255, 255]
        .into_iter()
        .enumerate()
        .flat_map(|(i, v)| [v, v, v, i as u8])
        .collect();
    let mut filter = Filter::new(Size::new(5, 1).unwrap(), None, effect).unwrap();
    filter.apply(&mut rgba).unwrap();
    assert_eq!(
        rgba.iter().skip(3).step_by(4).copied().collect::<Vec<_>>(),
        [0, 1, 2, 3, 4]
    );
    rgba.into_iter().step_by(4).collect()
}

#[test]
fn partial_tiles_and_clipped_blur_windows_preserve_alpha() {
    assert_eq!(row(Effect::Mosaic(3)), [85, 85, 85, 255, 255]);
    assert_eq!(row(Effect::Blur(2)), [85, 128, 153, 191, 255]);
    assert_eq!(row(Effect::Blur(100)), [153; 5]);
}

#[test]
fn chroma_key_feathers_existing_alpha_and_leaves_other_hues_untouched() {
    let mut rgba = [
        0, 255, 0, 255, 0, 0, 255, 255, 80, 80, 80, 95, 10, 65, 10, 180,
    ];
    let size = Size::new(4, 1).unwrap();
    Filter::new(size, None, Effect::GreenKey)
        .unwrap()
        .apply(&mut rgba)
        .unwrap();
    assert_eq!(
        rgba,
        [0, 255, 0, 0, 0, 0, 255, 255, 80, 80, 80, 95, 10, 65, 10, 90]
    );
    Filter::new(size, None, Effect::BlueKey)
        .unwrap()
        .apply(&mut rgba)
        .unwrap();
    assert_eq!(rgba[7], 0);
}

#[test]
fn a_region_has_its_own_edges_and_never_draws_outside() {
    let size = Size::new(5, 4).unwrap();
    let region = Region {
        x: 1,
        y: 1,
        width: 3,
        height: 2,
    };
    for effect in [Effect::Blur(4), Effect::Mosaic(3)] {
        let mut filter = Filter::new(size, Some(region), effect).unwrap();
        let mut data = vec![240; size.bytes()];
        for base in [6, 7, 8, 11, 12, 13] {
            data[base * 4] = if base < 10 { 0 } else { 100 };
        }
        filter.apply(&mut data).unwrap();
        for (i, p) in data.as_chunks::<4>().0.iter().enumerate() {
            let red = if [6, 7, 8, 11, 12, 13].contains(&i) {
                50
            } else {
                240
            };
            assert_eq!(*p, [red, 240, 240, 240]);
        }
    }
}

#[test]
fn invalid_dimensions_regions_and_incomplete_buffers_fail_without_writes() {
    for (w, h) in [(0, 100), (1, 0), (usize::MAX, 5), (32000, 32000)] {
        assert!(Size::new(w, h).is_err());
    }
    let size = Size::new(3, 4).unwrap();
    for x in [2, usize::MAX] {
        let area = Region {
            x,
            y: 0,
            width: 2,
            height: 3,
        };
        assert!(Filter::new(size, Some(area), Effect::Blur(1)).is_err());
    }
    for invalid in [Effect::Mosaic(0), Effect::Blur(0)] {
        assert!(Filter::new(size, None, invalid).is_err());
    }
    let mut short = [7; 47];
    assert!(
        Filter::new(size, None, Effect::GreenKey)
            .unwrap()
            .apply(&mut short)
            .is_err()
    );
    assert_eq!(short, [7; 47]);
}
