//! Procedural 2D shape sprites for particle effects.
//!
//! Shapes are rendered as scalar intensity fields and exported as PNGs.
//! By default the output is grayscale (luma only); pass `--alpha` on the CLI
//! to add an alpha channel.

pub mod blur;
pub mod export;
pub mod fade;
pub mod field;
pub mod shapes;

pub use field::Field;
pub use shapes::RenderOptions;
pub use shapes::Shape;
pub use shapes::Vec2;
pub use shapes::capsule::Capsule;
pub use shapes::ring::Ring;
pub use shapes::sphere::Sphere;
