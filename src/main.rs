use std::path::PathBuf;

use anyhow::{Result, ensure};
use clap::{Args, Parser, Subcommand};
use shape_maker2d::shapes::{ShapeMetrics, render};
use shape_maker2d::{Capsule, RenderOptions, Ring, Shape, Sphere, blur, export, fade};

#[derive(Parser)]
#[command(
    name = "shape_maker2d",
    version,
    about = "Procedurally render particle-FX shape sprites to grayscale PNG"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Soft, shaded sphere with optional glow and asymmetry
    Sphere(SphereArgs),
    /// Tapered capsule for sparks and streaks
    Capsule(CapsuleArgs),
    /// Soft ring / annulus
    Ring(RingArgs),
}

#[derive(Args, Clone, Debug)]
struct CommonArgs {
    /// Output PNG path
    #[arg(short, long, value_name = "PATH")]
    output: PathBuf,

    /// Square canvas size in pixels
    #[arg(long, default_value_t = 256, value_name = "PX")]
    size: u32,

    /// Supersampling factor per axis (1 = off)
    #[arg(
        long,
        default_value_t = 1,
        value_parser = clap::value_parser!(u32).range(1..=8),
        value_name = "N"
    )]
    ssaa: u32,

    /// Add an alpha channel (luma-alpha PNG; alpha mirrors intensity)
    #[arg(long)]
    alpha: bool,

    /// Gaussian blur sigma in pixels applied to the final image
    #[arg(long, default_value_t = 0.0, value_name = "SIGMA")]
    blur: f32,

    /// Fade band width in pixels (default: automatic; 0 disables)
    #[arg(long, value_name = "PX")]
    edge_fade: Option<f32>,

    /// Radius in pixels where the border fade starts (default: 3/4 of half size)
    #[arg(long, value_name = "PX")]
    edge_fade_min_radius: Option<f32>,

    /// Fade exponent (1 = linear; higher dims sooner, lower holds brightness longer)
    #[arg(
        long,
        visible_alias = "edge-fade-exponent",
        default_value_t = 1.0,
        value_name = "F"
    )]
    edge_fade_falloff: f32,
}

#[derive(Args, Debug)]
struct SphereArgs {
    #[command(flatten)]
    common: CommonArgs,

    /// Core radius in pixels
    #[arg(long, default_value_t = 64.0)]
    radius: f32,

    /// Brightness falloff exponent (higher = tighter hotspot)
    #[arg(long, default_value_t = 2.0)]
    falloff: f32,

    /// Edge softness in pixels
    #[arg(long, default_value_t = 1.5)]
    softness: f32,

    /// Halo strength (0 disables the glow)
    #[arg(long, default_value_t = 0.0)]
    glow: f32,

    /// Halo falloff distance in pixels
    #[arg(long, default_value_t = 16.0)]
    glow_radius: f32,

    /// Directional radius skew in [-1, 1] (0 = round)
    #[arg(long, allow_hyphen_values = true, default_value_t = 0.0)]
    asym: f32,

    /// Direction of the asymmetry in degrees
    #[arg(long, allow_hyphen_values = true, default_value_t = 0.0)]
    asym_angle: f32,
}

#[derive(Args, Debug)]
struct CapsuleArgs {
    #[command(flatten)]
    common: CommonArgs,

    /// Distance between the two end caps' centers, in pixels
    #[arg(long, default_value_t = 160.0)]
    length: f32,

    /// Diameter of the wide end, in pixels
    #[arg(long, default_value_t = 28.0)]
    thickness: f32,

    /// Shrink factor for the far end in [0, 1] (0 = uniform capsule)
    #[arg(long, default_value_t = 0.5)]
    taper: f32,

    /// Orientation in degrees, measured from the positive X axis
    #[arg(long, allow_hyphen_values = true, default_value_t = 0.0)]
    angle: f32,

    /// Brightness falloff exponent from the medial axis
    #[arg(long, default_value_t = 2.0)]
    falloff: f32,

    /// Edge softness in pixels
    #[arg(long, default_value_t = 1.5)]
    softness: f32,

    /// Halo strength (0 disables the glow)
    #[arg(long, default_value_t = 0.0)]
    glow: f32,

    /// Halo falloff distance in pixels
    #[arg(long, default_value_t = 16.0)]
    glow_radius: f32,

    /// Extra brightness at the end caps
    #[arg(long, default_value_t = 0.0)]
    hot_ends: f32,
}

#[derive(Args, Debug)]
struct RingArgs {
    #[command(flatten)]
    common: CommonArgs,

    /// Radius of the ring centerline in pixels
    #[arg(long, default_value_t = 80.0)]
    radius: f32,

    /// Thickness of the ring band in pixels
    #[arg(long, default_value_t = 16.0)]
    thickness: f32,

    /// Brightness falloff exponent across the band
    #[arg(long, default_value_t = 2.0)]
    falloff: f32,

    /// Edge softness in pixels
    #[arg(long, default_value_t = 1.5)]
    softness: f32,

    /// Halo strength around the band (0 disables the glow)
    #[arg(long, default_value_t = 0.0)]
    glow: f32,

    /// Halo falloff distance in pixels
    #[arg(long, default_value_t = 16.0)]
    glow_radius: f32,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Sphere(args) => run_sphere(args),
        Command::Capsule(args) => run_capsule(args),
        Command::Ring(args) => run_ring(args),
    }
}

fn run_sphere(args: SphereArgs) -> Result<()> {
    validate_common(&args.common)?;
    validate_positive("radius", args.radius)?;
    validate_falloff_softness(args.falloff, args.softness)?;
    validate_glow(args.glow, args.glow_radius)?;
    ensure!(
        args.asym.is_finite() && (-1.0..=1.0).contains(&args.asym),
        "--asym must be between -1 and 1"
    );
    ensure!(args.asym_angle.is_finite(), "--asym-angle must be finite");

    let sphere = Sphere {
        radius: args.radius,
        falloff: args.falloff,
        softness: args.softness,
        glow_strength: args.glow,
        glow_radius: args.glow_radius,
        asymmetry: args.asym,
        asymmetry_angle: args.asym_angle.to_radians(),
    };

    render_and_save(&sphere, &args.common)
}

fn run_capsule(args: CapsuleArgs) -> Result<()> {
    validate_common(&args.common)?;
    validate_positive("length", args.length)?;
    validate_positive("thickness", args.thickness)?;
    ensure!(
        args.taper.is_finite() && (0.0..=1.0).contains(&args.taper),
        "--taper must be between 0 and 1"
    );
    ensure!(args.angle.is_finite(), "--angle must be finite");
    validate_falloff_softness(args.falloff, args.softness)?;
    validate_glow(args.glow, args.glow_radius)?;
    ensure!(
        args.hot_ends.is_finite() && args.hot_ends >= 0.0,
        "--hot-ends must be non-negative"
    );

    let capsule = Capsule {
        length: args.length,
        thickness: args.thickness,
        taper: args.taper,
        angle: args.angle.to_radians(),
        falloff: args.falloff,
        softness: args.softness,
        glow_strength: args.glow,
        glow_radius: args.glow_radius,
        hot_ends: args.hot_ends,
    };

    render_and_save(&capsule, &args.common)
}

fn run_ring(args: RingArgs) -> Result<()> {
    validate_common(&args.common)?;
    validate_positive("radius", args.radius)?;
    validate_positive("thickness", args.thickness)?;
    validate_falloff_softness(args.falloff, args.softness)?;
    validate_glow(args.glow, args.glow_radius)?;

    let ring = Ring {
        radius: args.radius,
        thickness: args.thickness,
        falloff: args.falloff,
        softness: args.softness,
        glow_strength: args.glow,
        glow_radius: args.glow_radius,
    };

    render_and_save(&ring, &args.common)
}

fn render_and_save<S: Shape>(shape: &S, common: &CommonArgs) -> Result<()> {
    let size = common.size as usize;
    let options = RenderOptions {
        width: size,
        height: size,
        supersample: common.ssaa,
    };

    let mut field = render(shape, &options);
    blur::gaussian_blur(&mut field, common.blur);

    let metrics = shape.metrics();
    warn_if_clipped(&metrics, common);

    if let Some((min_radius, edge)) = resolve_fade(&metrics, common) {
        fade::radial_fade(&mut field, min_radius, edge, common.edge_fade_falloff);
    }

    export::save_png(&field, &common.output, common.alpha)?;

    let mode = if common.alpha { "luma+alpha" } else { "luma" };
    println!(
        "Wrote {} ({}x{}, {}, ssaa {})",
        common.output.display(),
        size,
        size,
        mode,
        common.ssaa
    );
    Ok(())
}

/// Support radius of the Gaussian blur kernel, in pixels.
fn blur_support(sigma: f32) -> f32 {
    if sigma > 0.0 {
        (sigma * 3.0).ceil()
    } else {
        0.0
    }
}

/// Resolve the radial fade start and width, in pixels.
///
/// The mask starts at `min_radius` and reaches zero at `min_radius + edge`.
/// The edge is always placed at the canvas half-size, so every border pixel is
/// exactly zero. `--edge-fade-min-radius` takes precedence over `--edge-fade`,
/// which is kept as a width-based alternative.
fn resolve_fade(metrics: &ShapeMetrics, common: &CommonArgs) -> Option<(f32, f32)> {
    if common.edge_fade == Some(0.0) {
        return None;
    }

    let half = (common.size as f32 - 1.0) * 0.5;
    if half <= 0.0 {
        return Some((0.0, 0.0));
    }

    let explicit = common.edge_fade.is_some() || common.edge_fade_min_radius.is_some();
    if content_fits(metrics, common) && !explicit {
        return None;
    }

    let min_radius = if let Some(radius) = common.edge_fade_min_radius {
        radius
    } else if let Some(width) = common.edge_fade {
        half - width
    } else {
        // Default to 3/4 of half the texture size: 96 px for a 256 px texture.
        (common.size as f32 * 0.5) * 0.75
    };

    let min_radius = min_radius.clamp(0.0, (half - 0.5).max(0.0));
    Some((min_radius, (half - min_radius).max(0.0)))
}

/// Minimum canvas size that lets the core and visible halo finish naturally.
fn required_size(metrics: &ShapeMetrics, common: &CommonArgs) -> u32 {
    let protected = metrics.extent + metrics.softness + blur_support(common.blur);
    let required_half = protected + metrics.glow_extent() + 1.0;
    ((required_half * 2.0).ceil() as u32).saturating_add(1)
}

fn content_fits(metrics: &ShapeMetrics, common: &CommonArgs) -> bool {
    required_size(metrics, common) <= common.size
}

/// Emit an actionable warning when the glow cannot finish inside the canvas.
fn warn_if_clipped(metrics: &ShapeMetrics, common: &CommonArgs) {
    let size = common.size as f32;
    let half = (size - 1.0) * 0.5;
    let protected = metrics.extent + metrics.softness + blur_support(common.blur);
    let required_size = required_size(metrics, common);

    if required_size <= common.size {
        return;
    }

    let mut message = format!(
        "warning: {}x{} is too small for this sprite; it needs about {}x{} to fit without clipping.",
        common.size, common.size, required_size, required_size
    );

    match required_size.checked_next_power_of_two() {
        Some(next) if next != required_size => {
            message.push_str(&format!(
                "\n         try --size {required_size} (or {next})"
            ));
        }
        _ => message.push_str(&format!("\n         try --size {required_size}")),
    }

    // Suggest a smaller halo that would fit at the current canvas size.
    let available = half - protected - 1.0;
    if available > 0.0 && metrics.glow_strength > 1.0 / 255.0 {
        let factor = (255.0 * metrics.glow_strength).ln();
        if factor > 0.0 {
            let max_glow_radius = available / factor;
            if max_glow_radius < metrics.glow_radius {
                message.push_str(&format!(
                    ", or reduce --glow-radius from {:.1} to {:.1}",
                    metrics.glow_radius, max_glow_radius
                ));
            }
        }
    }

    message.push('.');
    eprintln!("{message}");
}

fn validate_common(common: &CommonArgs) -> Result<()> {
    ensure!(common.size > 0, "--size must be greater than 0");
    ensure!(
        common.blur.is_finite() && common.blur >= 0.0,
        "--blur must be a non-negative number"
    );
    ensure!(
        common
            .edge_fade
            .is_none_or(|width| width.is_finite() && width >= 0.0),
        "--edge-fade must be a non-negative number"
    );
    ensure!(
        common
            .edge_fade_min_radius
            .is_none_or(|radius| radius.is_finite() && radius >= 0.0),
        "--edge-fade-min-radius must be a non-negative number"
    );
    ensure!(
        common.edge_fade_falloff.is_finite() && common.edge_fade_falloff > 0.0,
        "--edge-fade-falloff must be a positive number"
    );
    Ok(())
}

fn validate_positive(name: &str, value: f32) -> Result<()> {
    ensure!(
        value.is_finite() && value > 0.0,
        "--{name} must be a positive number"
    );
    Ok(())
}

fn validate_falloff_softness(falloff: f32, softness: f32) -> Result<()> {
    ensure!(
        falloff.is_finite() && falloff > 0.0,
        "--falloff must be a positive number"
    );
    ensure!(
        softness.is_finite() && softness >= 0.0,
        "--softness must be a non-negative number"
    );
    Ok(())
}

fn validate_glow(glow: f32, glow_radius: f32) -> Result<()> {
    ensure!(
        glow.is_finite() && glow >= 0.0,
        "--glow must be a non-negative number"
    );
    ensure!(
        glow_radius.is_finite() && glow_radius > 0.0,
        "--glow-radius must be a positive number"
    );
    Ok(())
}
