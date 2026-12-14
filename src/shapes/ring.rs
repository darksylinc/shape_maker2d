//! A soft ring / annulus.

use super::{Shape, ShapeMetrics, ShapeSample, Vec2, coverage, glow, radial_core};

/// Parameters for a ring sprite.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    /// Radius of the ring centerline in pixels.
    pub radius: f32,
    /// Thickness of the ring band in pixels.
    pub thickness: f32,
    /// Brightness falloff exponent across the band. Higher values tighten it.
    pub falloff: f32,
    /// Edge softness in pixels.
    pub softness: f32,
    /// Halo strength around the band.
    pub glow_strength: f32,
    /// Halo falloff distance in pixels.
    pub glow_radius: f32,
}

impl Default for Ring {
    fn default() -> Self {
        Self {
            radius: 80.0,
            thickness: 16.0,
            falloff: 2.0,
            softness: 1.5,
            glow_strength: 0.0,
            glow_radius: 16.0,
        }
    }
}

impl Shape for Ring {
    fn sample(&self, point: Vec2) -> ShapeSample {
        let distance = point.length();
        let centerline_distance = (distance - self.radius).abs();
        let half_thickness = (self.thickness * 0.5).max(1e-4);
        let signed_distance = centerline_distance - half_thickness;

        let core = radial_core(centerline_distance, half_thickness, self.falloff)
            * coverage(signed_distance, self.softness);
        let halo = glow(signed_distance, self.glow_radius, self.glow_strength);

        ShapeSample { core, halo }
    }

    fn metrics(&self) -> ShapeMetrics {
        ShapeMetrics {
            extent: self.radius.abs() + 0.5 * self.thickness.abs(),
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

    fn ring() -> Ring {
        Ring {
            radius: 40.0,
            thickness: 10.0,
            falloff: 2.0,
            softness: 1.5,
            glow_strength: 0.0,
            glow_radius: 8.0,
        }
    }

    #[test]
    fn center_is_hollow_and_band_is_bright() {
        let shape = ring();
        assert_eq!(shape.intensity(Vec2::new(0.0, 0.0)), 0.0);
        assert!((shape.intensity(Vec2::new(40.0, 0.0)) - 1.0).abs() < 1e-6);
        assert_eq!(shape.intensity(Vec2::new(100.0, 0.0)), 0.0);
    }

    #[test]
    fn band_fades_symmetrically_to_both_sides() {
        let shape = ring();
        let inner = shape.intensity(Vec2::new(38.0, 0.0));
        let outer = shape.intensity(Vec2::new(42.0, 0.0));
        assert!((inner - outer).abs() < 1e-6);
        assert!(inner < 1.0);
    }

    #[test]
    fn glow_extends_beyond_the_band() {
        let mut shape = ring();
        shape.glow_strength = 0.5;
        shape.glow_radius = 10.0;
        let outside = shape.intensity(Vec2::new(52.0, 0.0));
        let inside = shape.intensity(Vec2::new(28.0, 0.0));
        assert!(outside > 0.0 && outside < 0.5);
        assert!(inside > 0.0 && inside < 0.5);
    }

    #[test]
    fn ring_is_rotationally_symmetric() {
        let shape = ring();
        let samples: Vec<f32> = [0.0f32, 0.7, 1.9, 3.3]
            .iter()
            .map(|&a| shape.intensity(Vec2::new(40.0 * a.cos(), 40.0 * a.sin())))
            .collect();
        for value in samples {
            assert!((value - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn metrics_cover_the_outer_band() {
        let shape = ring();
        // radius 40, thickness 10 -> 40 + 5
        assert!((shape.metrics().extent - 45.0).abs() < 1e-6);
    }

    #[test]
    fn rendered_field_is_hollow_in_the_middle() {
        let options = RenderOptions {
            width: 101,
            height: 101,
            supersample: 1,
        };
        let field = render(&ring(), &options);
        assert_eq!(field.get(50, 50), 0.0);
        assert_eq!(field.get(90, 50), 1.0);
    }
}
