//! A soft, procedurally shaded sphere.

use super::{Shape, ShapeMetrics, ShapeSample, Vec2, coverage, glow, radial_core};

/// Parameters for a sphere sprite.
#[derive(Clone, Copy, Debug)]
pub struct Sphere {
    /// Core radius in pixels.
    pub radius: f32,
    /// Brightness falloff exponent. Higher values tighten the hotspot.
    pub falloff: f32,
    /// Edge softness in pixels.
    pub softness: f32,
    /// Halo strength outside the core. Zero disables the halo.
    pub glow_strength: f32,
    /// Halo falloff distance in pixels.
    pub glow_radius: f32,
    /// Directional radius skew in `[-1, 1]`. Zero keeps the sphere round.
    pub asymmetry: f32,
    /// Direction of the skew, in radians.
    pub asymmetry_angle: f32,
}

impl Default for Sphere {
    fn default() -> Self {
        Self {
            radius: 64.0,
            falloff: 2.0,
            softness: 1.5,
            glow_strength: 0.0,
            glow_radius: 16.0,
            asymmetry: 0.0,
            asymmetry_angle: 0.0,
        }
    }
}

impl Shape for Sphere {
    fn sample(&self, point: Vec2) -> ShapeSample {
        let angle = point.y.atan2(point.x);
        let direction = (angle - self.asymmetry_angle).cos();
        let radius = (self.radius * (1.0 + self.asymmetry * 0.5 * direction)).max(1e-4);

        let distance = point.length();
        let signed_distance = distance - radius;
        let core =
            radial_core(distance, radius, self.falloff) * coverage(signed_distance, self.softness);
        let halo = glow(signed_distance, self.glow_radius, self.glow_strength);

        ShapeSample { core, halo }
    }

    fn metrics(&self) -> ShapeMetrics {
        ShapeMetrics {
            extent: self.radius * (1.0 + 0.5 * self.asymmetry.abs()),
            softness: self.softness,
            glow_strength: self.glow_strength,
            glow_radius: self.glow_radius,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::RenderOptions;
    use crate::shapes::render;

    fn sphere() -> Sphere {
        Sphere {
            radius: 32.0,
            falloff: 2.0,
            softness: 1.5,
            glow_strength: 0.0,
            glow_radius: 8.0,
            asymmetry: 0.0,
            asymmetry_angle: 0.0,
        }
    }

    #[test]
    fn center_is_bright_and_outside_is_dark() {
        let shape = sphere();
        assert!((shape.intensity(Vec2::new(0.0, 0.0)) - 1.0).abs() < 1e-6);
        assert_eq!(shape.intensity(Vec2::new(100.0, 0.0)), 0.0);
    }

    #[test]
    fn brightness_decreases_toward_the_edge() {
        let shape = sphere();
        let values: Vec<f32> = [0.0, 8.0, 16.0, 24.0, 31.0]
            .iter()
            .map(|&x| shape.intensity(Vec2::new(x, 0.0)))
            .collect();
        for window in values.windows(2) {
            assert!(
                window[0] >= window[1],
                "expected monotonic falloff: {values:?}"
            );
        }
    }

    #[test]
    fn glow_extends_beyond_the_core() {
        let mut shape = sphere();
        shape.glow_strength = 0.5;
        shape.glow_radius = 10.0;
        let just_outside = shape.intensity(Vec2::new(40.0, 0.0));
        assert!(just_outside > 0.0);
        assert!(just_outside < 0.5);
    }

    #[test]
    fn asymmetry_breaks_radial_symmetry() {
        let mut shape = sphere();
        shape.asymmetry = 1.0;
        shape.asymmetry_angle = 0.0;
        let left = shape.intensity(Vec2::new(-24.0, 0.0));
        let right = shape.intensity(Vec2::new(24.0, 0.0));
        assert!((left - right).abs() > 0.05, "left={left} right={right}");
    }

    #[test]
    fn metrics_cover_the_asymmetric_core() {
        let mut shape = sphere();
        shape.radius = 32.0;
        shape.asymmetry = 1.0;
        assert!((shape.metrics().extent - 48.0).abs() < 1e-6);
        assert_eq!(shape.metrics().softness, shape.softness);
    }

    #[test]
    fn rendered_field_has_a_bright_center() {
        let options = RenderOptions {
            width: 65,
            height: 65,
            supersample: 1,
        };
        let field = render(&sphere(), &options);
        assert_eq!(field.get(32, 32), 1.0);
        assert_eq!(field.get(0, 0), 0.0);
    }
}
