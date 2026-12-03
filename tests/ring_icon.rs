use copilot_meter::icon::ring_icon;

const SIZE: u32 = 32;

/// Alpha at pixel (x, y) of a SIZE x SIZE RGBA image.
fn alpha(img: &[u8], x: u32, y: u32) -> u8 {
    img[((y * SIZE + x) * 4 + 3) as usize]
}

#[test]
fn image_is_rgba_of_the_requested_size_and_pure_black_for_template_use() {
    let img = ring_icon(0.5, SIZE);
    assert_eq!(img.len(), (SIZE * SIZE * 4) as usize);
    assert!(img.chunks(4).all(|px| px[..3] == [0, 0, 0]));
}

#[test]
fn centre_and_corners_are_transparent() {
    let img = ring_icon(0.5, SIZE);
    assert_eq!(alpha(&img, 16, 16), 0);
    assert_eq!(alpha(&img, 0, 0), 0);
    assert_eq!(alpha(&img, 31, 31), 0);
}

#[test]
fn half_full_fills_the_right_half_clockwise_from_the_top() {
    let img = ring_icon(0.5, SIZE);
    assert_eq!(alpha(&img, 24, 7), 255); // 45 degrees clockwise: used
    assert_eq!(alpha(&img, 24, 24), 255); // 135 degrees: used
    assert_eq!(alpha(&img, 7, 24), 70); // 225 degrees: faint track
    assert_eq!(alpha(&img, 7, 7), 70); // 315 degrees: faint track
}

#[test]
fn empty_shows_only_the_track() {
    let img = ring_icon(0.0, SIZE);
    assert_eq!(alpha(&img, 24, 7), 70);
    assert!(img.chunks(4).all(|px| px[3] <= 70));
}

#[test]
fn full_or_more_fills_the_whole_ring() {
    for f in [1.0, 1.7] {
        let img = ring_icon(f, SIZE);
        assert_eq!(alpha(&img, 7, 24), 255);
        assert_eq!(alpha(&img, 24, 7), 255);
    }
}

#[test]
fn nonsense_fractions_are_clamped() {
    assert_eq!(ring_icon(-3.0, SIZE), ring_icon(0.0, SIZE));
    assert_eq!(ring_icon(f64::NAN, SIZE), ring_icon(0.0, SIZE));
}
