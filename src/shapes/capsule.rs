//! A tapered capsule, useful for sparks and streaks.

use super::{Shape, ShapeMetrics, ShapeSample, Vec2, coverage, glow, radial_core};

/// Parameters for a capsule sprite.
#[derive(Clone, Copy, Debug)]
pub struct Capsule {
    /// Distance between the two end caps' centers, in pixels.
    pub length: f32,
    /// Diameter of the wide end, in pixels.
    pub thickness: f32,
    /// Shrink factor for the far end, in `[0, 1)`. Zero leaves both ends equal.
    pub taper: f32,
    /// Orientation in radians, measured from the positive X axis.
    pub angle: f32,
    /// Brightness falloff exponent from the medial axis.
    pub falloff: f32,
    /// Edge softness in pixels.
    pub softness: f32,
    /// Halo strength outside the capsule.
    pub glow_strength: f32,
    /// Halo falloff distance in pixels.
    pub glow_radius: f32,
    /// Extra brightness at the end caps.
    pub hot_ends: f32,
}

impl Default for Capsule {
    fn default() -> Self {
        Self {
            length: 160.0,
            thickness: 28.0,
            taper: 0.5,
            angle: 0.0,
            falloff: 2.0,
            softness: 1.5,
            glow_strength: 0.0,
            glow_radius: 16.0,
            hot_ends: 0.0,
        }
    }
}

impl Shape for Capsule {
    fn sample(&self, point: Vec2) -> ShapeSample {
        let (sin, cos) = self.angle.sin_cos();
        // Rotate into a local frame where the capsule lies along X.
        let x = point.x * cos + point.y * sin;
        let y = -point.x * sin + point.y * cos;

        let half = self.length * 0.5;
        let wide_radius = self.thickness * 0.5;
        let narrow_radius = (wide_radius * (1.0 - self.taper)).max(1e-4);

        let a = Vec2::new(-half, 0.0);
        let b = Vec2::new(half, 0.0);
        let p = Vec2::new(x, y);
        let signed_distance = sd_round_cone(p, a, b, wide_radius, narrow_radius);

        // Radius of the capsule at the nearest point on the medial axis.
        let projected = x.clamp(-half, half);
        let axis_t = (projected + half) / self.length.max(1e-6);
        let local_radius = wide_radius + (narrow_radius - wide_radius) * axis_t;
        let radial = (x - projected).hypot(y);

        let core = radial_core(radial, local_radius, self.falloff)
            * coverage(signed_distance, self.softness);
        let halo = glow(signed_distance, self.glow_radius, self.glow_strength);

        let mut hot = 0.0;
        if self.hot_ends > 0.0 {
            let d1 = (x + half).hypot(y);
            let d2 = (x - half).hypot(y);
            let sigma1 = wide_radius.max(1.0);
            let sigma2 = narrow_radius.max(1.0);
            hot = self.hot_ends * ((-d1 / sigma1).exp() + (-d2 / sigma2).exp());
        }

        ShapeSample {
            core: core + hot,
            halo,
        }
    }

    fn metrics(&self) -> ShapeMetrics {
        ShapeMetrics {
            extent: 0.5 * (self.length.abs() + self.thickness.abs()),
            softness: self.softness,
            glow_strength: self.glow_strength,
            glow_radius: self.glow_radius,
        }
    }
}

/// Signed distance to a rounded cone (a capsule with different end radii).
///
/// Port of Inigo Quilez's `sdRoundCone`.
fn sd_round_cone(p: Vec2, a: Vec2, b: Vec2, r1: f32, r2: f32) -> f32 {
    let ba = Vec2::new(b.x - a.x, b.y - a.y);
    let length_sq = ba.dot(ba);
    if length_sq < 1e-8 {
        return (p.x - a.x).hypot(p.y - a.y) - r1.max(r2);
    }

    let radius_diff = r1 - r2;
    let length = length_sq.sqrt();

    // If one sphere contains the other, the shape is simply the larger sphere.
    if radius_diff.abs() > length {
        return if radius_diff > 0.0 {
            (p.x - a.x).hypot(p.y - a.y) - r1
        } else {
            (p.x - b.x).hypot(p.y - b.y) - r2
        };
    }

    let a2 = length_sq - radius_diff * radius_diff;
    let inverse_length_sq = 1.0 / length_sq;

    let pa = Vec2::new(p.x - a.x, p.y - a.y);
    let y = pa.dot(ba);
    let z = y - length_sq;
    let x = Vec2::new(pa.x * length_sq - ba.x * y, pa.y * length_sq - ba.y * y);
    let x2 = x.dot(x);
    let y2 = y * y * length_sq;
    let z2 = z * z * length_sq;

    let k = sign(radius_diff) * radius_diff * radius_diff * x2;

    if sign(z) * a2 * z2 > k {
        return (x2 + z2).sqrt() * inverse_length_sq - r2;
    }
    if sign(y) * a2 * y2 < k {
        return (x2 + y2).sqrt() * inverse_length_sq - r1;
    }

    ((x2 * a2 * inverse_length_sq).sqrt() + y * radius_diff) * inverse_length_sq - r1
}

#[inline]
fn sign(value: f32) -> f32 {
    if value > 0.0 {
        1.0
    } else if value < 0.0 {
        -1.0
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::RenderOptions;
    use crate::shapes::render;

    fn capsule() -> Capsule {
        Capsule {
            length: 100.0,
            thickness: 20.0,
            taper: 0.0,
            angle: 0.0,
            falloff: 2.0,
            softness: 1.5,
            glow_strength: 0.0,
            glow_radius: 8.0,
            hot_ends: 0.0,
        }
    }

    #[test]
    fn center_is_bright_and_far_away_is_dark() {
        let shape = capsule();
        assert!((shape.intensity(Vec2::new(0.0, 0.0)) - 1.0).abs() < 1e-6);
        assert_eq!(shape.intensity(Vec2::new(0.0, 200.0)), 0.0);
    }

    #[test]
    fn intensity_falls_off_toward_the_edge() {
        let shape = capsule();
        let values: Vec<f32> = [0.0f32, 4.0, 8.0, 10.0]
            .iter()
            .map(|&y| shape.intensity(Vec2::new(0.0, y)))
            .collect();
        for window in values.windows(2) {
            assert!(
                window[0] >= window[1],
                "expected monotonic falloff: {values:?}"
            );
        }
        assert!(values[0] > 0.9);
        assert_eq!(values[3], 0.0);
    }

    #[test]
    fn taper_narrows_the_far_end() {
        let mut shape = capsule();
        shape.taper = 0.8;
        let left = shape.intensity(Vec2::new(-45.0, 4.0));
        let right = shape.intensity(Vec2::new(45.0, 4.0));
        assert!(left > right, "left={left} right={right}");
    }

    #[test]
    fn rotation_turns_the_capsule() {
        let mut shape = capsule();
        shape.angle = std::f32::consts::FRAC_PI_2;
        let along_y = shape.intensity(Vec2::new(0.0, 40.0));
        let along_x = shape.intensity(Vec2::new(40.0, 0.0));
        assert!(along_y > 0.5);
        assert!(along_x < 0.01);
    }

    #[test]
    fn hot_ends_brighten_the_tips() {
        let plain = capsule();
        let mut hot = capsule();
        hot.hot_ends = 0.5;
        let tip = Vec2::new(55.0, 0.0);
        assert!(hot.intensity(tip) > plain.intensity(tip));
    }

    #[test]
    fn extreme_taper_stays_finite_and_visible() {
        let shape = Capsule {
            length: 10.0,
            thickness: 100.0,
            taper: 1.0,
            ..capsule()
        };
        let center = shape.intensity(Vec2::new(0.0, 0.0));
        assert!(center.is_finite() && center > 0.9, "center={center}");
        assert_eq!(shape.intensity(Vec2::new(200.0, 0.0)), 0.0);
    }

    #[test]
    fn metrics_cover_the_wide_end() {
        let shape = capsule();
        // length 100, thickness 20 -> 50 + 10
        assert!((shape.metrics().extent - 60.0).abs() < 1e-6);
    }

    #[test]
    fn rendered_field_is_centered_and_bright() {
        let options = RenderOptions {
            width: 129,
            height: 33,
            supersample: 1,
        };
        let field = render(&capsule(), &options);
        assert_eq!(field.get(64, 16), 1.0);
    }
}
