//! Radial border fade: guarantees that texture edges are fully transparent
//! without imposing a square vignette.

use crate::field::Field;

/// Fade the field to zero using a radial mask.
///
/// `min_radius` is the pixel radius where the fade begins. `edge` is the
/// remaining fade width in pixels, so the mask reaches zero at
/// `min_radius + edge`. `exponent` shapes the linear ramp: `1.0` is linear,
/// larger values dim sooner, and smaller values hold brightness longer.
///
/// ```text
/// r    = sqrt((x - cx)^2 + (y - cy)^2)
/// d    = max(r, min_radius) - min_radius
/// fade = clamp((edge - d) / edge, 0, 1)
/// mask = fade^exponent
/// ```
///
/// For zero borders, use `edge <= half_size - min_radius`.
pub fn radial_fade(field: &mut Field, min_radius: f32, edge: f32, exponent: f32) {
    // A one-pixel-wide field is entirely border; nothing can survive the fade.
    if field.width() < 2 || field.height() < 2 {
        field.data_mut().fill(0.0);
        return;
    }

    let min_radius = if min_radius.is_finite() {
        min_radius.max(0.0)
    } else {
        0.0
    };
    let edge = if edge.is_finite() { edge } else { 0.0 };
    let exponent = if exponent.is_finite() && exponent > 0.0 {
        exponent
    } else {
        1.0
    };

    let w = field.width();
    let h = field.height();
    let cx = (w as f32 - 1.0) * 0.5;
    let cy = (h as f32 - 1.0) * 0.5;
    let data = field.data_mut();

    for y in 0..h {
        let dy = y as f32 - cy;
        for x in 0..w {
            let dx = x as f32 - cx;
            let radius = (dx * dx + dy * dy).sqrt();
            let d = (radius - min_radius).max(0.0);
            let fade = if edge > 0.0 {
                ((edge - d) / edge).clamp(0.0, 1.0)
            } else if d > 0.0 {
                0.0
            } else {
                1.0
            };
            data[y * w + x] *= fade.powf(exponent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borders_are_exactly_zero() {
        let mut field = Field::from_vec(16, 9, vec![1.0; 16 * 9]);
        radial_fade(&mut field, 2.0, 2.0, 1.0);

        for y in 0..field.height() {
            for x in 0..field.width() {
                if x == 0 || y == 0 || x == field.width() - 1 || y == field.height() - 1 {
                    assert_eq!(field.get(x, y), 0.0, "border pixel ({x}, {y})");
                }
            }
        }
        assert_eq!(field.get(8, 4), 1.0);
    }

    #[test]
    fn linear_fade_follows_the_formula() {
        let mut field = Field::from_vec(21, 21, vec![1.0; 21 * 21]);
        radial_fade(&mut field, 2.0, 4.0, 1.0);

        // Center at (10, 10): radii 2, 4, and 6 give fade 1.0, 0.5, and 0.0.
        assert_eq!(field.get(12, 10), 1.0);
        assert!((field.get(14, 10) - 0.5).abs() < 1e-6);
        assert_eq!(field.get(16, 10), 0.0);
    }

    #[test]
    fn exponent_shapes_the_ramp() {
        let mut low = Field::from_vec(21, 21, vec![1.0; 21 * 21]);
        let mut high = Field::from_vec(21, 21, vec![1.0; 21 * 21]);
        radial_fade(&mut low, 2.0, 4.0, 0.5);
        radial_fade(&mut high, 2.0, 4.0, 2.0);

        // At the halfway point the linear fade is 0.5: 0.5^0.5 > 0.5^2.
        assert!(low.get(14, 10) > high.get(14, 10));
    }

    #[test]
    fn min_radius_keeps_the_inner_region_flat() {
        let mut field = Field::from_vec(21, 21, vec![1.0; 21 * 21]);
        radial_fade(&mut field, 5.0, 5.0, 1.0);

        for x in 10..=15 {
            assert_eq!(field.get(x, 10), 1.0, "pixel ({x}, 10)");
        }
    }

    #[test]
    fn fade_is_isotropic() {
        let mut field = Field::from_vec(33, 33, vec![1.0; 33 * 33]);
        radial_fade(&mut field, 3.0, 13.0, 1.0);

        let center = 16;
        let left = field.get(center - 8, center);
        let right = field.get(center + 8, center);
        let up = field.get(center, center - 8);
        let down = field.get(center, center + 8);
        assert!((left - right).abs() < 1e-6);
        assert!((up - down).abs() < 1e-6);
        assert!((left - up).abs() < 1e-6);
    }

    #[test]
    fn mask_decreases_with_radius() {
        let mut field = Field::from_vec(33, 33, vec![1.0; 33 * 33]);
        radial_fade(&mut field, 3.0, 13.0, 1.0);

        let row: Vec<f32> = (0..17).map(|x| field.get(x, 16)).collect();
        for window in row.windows(2) {
            assert!(window[0] <= window[1], "expected monotonic fade: {row:?}");
        }
    }
}
