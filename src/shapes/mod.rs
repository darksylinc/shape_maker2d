//! Shape definitions and the shared renderer.

pub mod capsule;
pub mod ring;
pub mod sphere;

use crate::field::Field;

/// A 2D point in pixel coordinates relative to the canvas center.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
}

/// Output canvas configuration.
#[derive(Clone, Copy, Debug)]
pub struct RenderOptions {
    pub width: usize,
    pub height: usize,
    /// Samples per axis. Values above 1 are averaged down for anti-aliasing.
    pub supersample: u32,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            width: 256,
            height: 256,
            supersample: 1,
        }
    }
}

/// Geometry metadata used for canvas-fit checks and border fading.
#[derive(Clone, Copy, Debug)]
pub struct ShapeMetrics {
    /// Maximum distance from the sprite center to the shape's core, in pixels.
    pub extent: f32,
    /// Edge softness of the shape, in pixels.
    pub softness: f32,
    /// Halo strength (zero when disabled).
    pub glow_strength: f32,
    /// Halo falloff distance in pixels.
    pub glow_radius: f32,
}

impl ShapeMetrics {
    /// Distance at which an exponential halo rounds to zero in 8-bit output.
    pub fn glow_extent(&self) -> f32 {
        glow_extent(self.glow_strength, self.glow_radius)
    }
}

/// Distance at which the exponential halo rounds to zero in an 8-bit PNG.
///
/// Solves `strength * exp(-d / sigma) = 0.5 / 255`, the half-level rounding
/// threshold. This is intentionally stricter than `1 / 255` so a canvas that
/// "fits" also has exactly zero border pixels without a fade mask.
pub fn glow_extent(strength: f32, sigma: f32) -> f32 {
    if !(strength.is_finite() && strength > 0.0) || !(sigma.is_finite() && sigma > 0.0) {
        return 0.0;
    }
    let visible = 0.5 / 255.0;
    if strength <= visible {
        return 0.0;
    }
    sigma * (strength / visible).ln()
}

/// A sample split into its bright core and its surrounding halo.
#[derive(Clone, Copy, Debug, Default)]
pub struct ShapeSample {
    pub core: f32,
    pub halo: f32,
}

/// Anything that can report an intensity at a point.
pub trait Shape {
    /// Core and halo contributions at `point`, in centered pixel coordinates.
    fn sample(&self, point: Vec2) -> ShapeSample;

    /// Combined intensity in `[0, 1]` at `point`.
    fn intensity(&self, point: Vec2) -> f32 {
        let sample = self.sample(point);
        (sample.core + sample.halo).clamp(0.0, 1.0)
    }

    /// Geometry metadata for sizing and border-fade planning.
    fn metrics(&self) -> ShapeMetrics;
}

/// Render a shape into a field.
pub fn render<S: Shape>(shape: &S, options: &RenderOptions) -> Field {
    let (core, halo) = render_layers(shape, options);
    let mut data = core.data().to_vec();
    for (value, halo) in data.iter_mut().zip(halo.data()) {
        *value = (*value + *halo).clamp(0.0, 1.0);
    }
    let (width, height) = (options.width, options.height);
    Field::from_vec(width, height, data)
}

/// Render a shape into separate core and halo fields.
///
/// Keeping the halo separate lets the caller fade it independently of the core,
/// which produces a much softer border falloff without dimming the shape itself.
pub fn render_layers<S: Shape>(shape: &S, options: &RenderOptions) -> (Field, Field) {
    assert!(
        options.width > 0 && options.height > 0,
        "canvas dimensions must be non-zero"
    );
    let supersample = options.supersample.max(1) as usize;
    let (width, height) = (options.width, options.height);
    let (sample_width, sample_height) = (width * supersample, height * supersample);

    let mut core = vec![0.0f32; width * height];
    let mut halo = vec![0.0f32; width * height];
    let center_x = (width as f32 - 1.0) * 0.5;
    let center_y = (height as f32 - 1.0) * 0.5;
    let inv_supersample = 1.0 / supersample as f32;

    for sy in 0..sample_height {
        for sx in 0..sample_width {
            // Map subpixel samples back into output-pixel coordinates so shape
            // parameters keep the same size at every supersampling level.
            let point = Vec2::new(
                (sx as f32 + 0.5) * inv_supersample - 0.5 - center_x,
                (sy as f32 + 0.5) * inv_supersample - 0.5 - center_y,
            );
            let sample = shape.sample(point);
            let index = (sy / supersample) * width + (sx / supersample);
            core[index] += sample.core.clamp(0.0, 1.0);
            halo[index] += sample.halo.clamp(0.0, 1.0);
        }
    }

    let samples = (supersample * supersample) as f32;
    for value in &mut core {
        *value /= samples;
    }
    for value in &mut halo {
        *value /= samples;
    }

    (
        Field::from_vec(width, height, core),
        Field::from_vec(width, height, halo),
    )
}

#[inline]
pub(crate) fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < f32::EPSILON {
        return if x < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Anti-aliased coverage from a signed distance.
///
/// Negative distances are inside the shape. `softness` widens the transition;
/// values below half a pixel are raised so edges always receive some filtering.
#[inline]
pub(crate) fn coverage(signed_distance: f32, softness: f32) -> f32 {
    let softness = softness.max(0.5);
    let half = softness * 0.5;
    1.0 - smoothstep(-half, half, signed_distance)
}

/// Radial core profile: bright at the center, falling off toward the edge.
#[inline]
pub(crate) fn radial_core(radial_distance: f32, local_radius: f32, falloff: f32) -> f32 {
    let radius = local_radius.max(1e-4);
    let t = (radial_distance / radius).clamp(0.0, 1.0);
    (1.0 - t).powf(falloff.max(0.0))
}

/// Exponential halo outside a shape.
#[inline]
pub(crate) fn glow(signed_distance: f32, sigma: f32, strength: f32) -> f32 {
    if strength <= 0.0 || sigma <= 0.0 {
        return 0.0;
    }
    strength * (-(signed_distance.max(0.0) / sigma)).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothstep_endpoints_and_midpoint() {
        assert_eq!(smoothstep(0.0, 1.0, -1.0), 0.0);
        assert_eq!(smoothstep(0.0, 1.0, 0.0), 0.0);
        assert!((smoothstep(0.0, 1.0, 0.5) - 0.5).abs() < 1e-6);
        assert_eq!(smoothstep(0.0, 1.0, 1.0), 1.0);
        assert_eq!(smoothstep(0.0, 1.0, 2.0), 1.0);
    }

    #[test]
    fn coverage_is_full_inside_and_zero_far_outside() {
        assert_eq!(coverage(-10.0, 1.0), 1.0);
        assert_eq!(coverage(10.0, 1.0), 0.0);
        assert!((coverage(0.0, 2.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn radial_core_spans_full_range() {
        assert!((radial_core(0.0, 10.0, 2.0) - 1.0).abs() < 1e-6);
        assert_eq!(radial_core(10.0, 10.0, 2.0), 0.0);
        assert!(radial_core(5.0, 10.0, 2.0) < radial_core(4.0, 10.0, 2.0));
    }

    #[test]
    fn glow_extent_is_where_the_halo_rounds_to_zero() {
        let extent = glow_extent(1.0, 10.0);
        let level = 255.0 * (-extent / 10.0).exp();
        assert!((level - 0.5).abs() < 1e-4);
        assert_eq!(glow_extent(0.0, 10.0), 0.0);
        assert_eq!(glow_extent(1.0, 0.0), 0.0);
    }

    #[test]
    fn supersampling_preserves_shape_scale() {
        struct Disk;

        impl Shape for Disk {
            fn sample(&self, point: Vec2) -> ShapeSample {
                ShapeSample {
                    core: if point.length() <= 4.0 { 1.0 } else { 0.0 },
                    halo: 0.0,
                }
            }

            fn metrics(&self) -> ShapeMetrics {
                ShapeMetrics {
                    extent: 4.0,
                    softness: 0.5,
                    glow_strength: 0.0,
                    glow_radius: 0.0,
                }
            }
        }

        for supersample in [1, 2, 3] {
            let field = render(
                &Disk,
                &RenderOptions {
                    width: 32,
                    height: 32,
                    supersample,
                },
            );
            assert_eq!(field.get(16, 16), 1.0, "supersample {supersample}");
            assert_eq!(field.get(19, 16), 1.0, "supersample {supersample}");
            assert_eq!(field.get(22, 16), 0.0, "supersample {supersample}");
        }
    }

    #[test]
    fn render_respects_dimensions_and_supersampling() {
        struct Flat;
        impl Shape for Flat {
            fn sample(&self, _: Vec2) -> ShapeSample {
                ShapeSample {
                    core: 1.0,
                    halo: 0.0,
                }
            }

            fn metrics(&self) -> ShapeMetrics {
                ShapeMetrics {
                    extent: 0.0,
                    softness: 0.0,
                    glow_strength: 0.0,
                    glow_radius: 0.0,
                }
            }
        }

        let options = RenderOptions {
            width: 7,
            height: 5,
            supersample: 3,
        };
        let field = render(&Flat, &options);
        assert_eq!(field.width(), 7);
        assert_eq!(field.height(), 5);
        for &value in field.data() {
            assert!((value - 1.0).abs() < 1e-6);
        }
    }
}
