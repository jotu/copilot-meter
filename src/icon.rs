//! The menubar ring: a progress ring drawn as a black-and-transparent RGBA image, to be used as
//! a macOS *template* image (the system tints it for light/dark menubars).

/// Opacity of the unfilled part of the ring.
const TRACK_ALPHA: f64 = 70.0;
/// Subsamples per pixel axis, for smooth edges.
const SUPERSAMPLE: u32 = 4;

/// `size` x `size` RGBA pixels: a ring filled clockwise from 12 o'clock by `fraction` (0..=1,
/// clamped; NaN counts as 0) over a faint full-circle track.
pub fn ring_icon(fraction: f64, size: u32) -> Vec<u8> {
    let fraction = if fraction.is_nan() {
        0.0
    } else {
        fraction.clamp(0.0, 1.0)
    };
    let s = f64::from(size);
    let centre = s / 2.0;
    let outer = s * 0.44;
    let inner = outer - s * 0.16;

    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let mut alpha = 0.0;
            for sy in 0..SUPERSAMPLE {
                for sx in 0..SUPERSAMPLE {
                    let px = f64::from(x) + (f64::from(sx) + 0.5) / f64::from(SUPERSAMPLE);
                    let py = f64::from(y) + (f64::from(sy) + 0.5) / f64::from(SUPERSAMPLE);
                    let (dx, dy) = (px - centre, py - centre);
                    let r = dx.hypot(dy);
                    if r < inner || r > outer {
                        continue;
                    }
                    // 0 at 12 o'clock, increasing clockwise, in 0..1.
                    let turn = (dx.atan2(-dy) / std::f64::consts::TAU).rem_euclid(1.0);
                    alpha += if turn < fraction { 255.0 } else { TRACK_ALPHA };
                }
            }
            let alpha = alpha / f64::from(SUPERSAMPLE * SUPERSAMPLE);
            rgba.extend_from_slice(&[0, 0, 0, alpha.round() as u8]);
        }
    }
    rgba
}
