# shape_maker2d

Procedurally renders 2D shape sprites for particle effects to PNG.

Shapes are evaluated as signed distance fields with analytic gradients and
anti-aliased edges, so they stay smooth at any `--size`. No input images are
needed and output is deterministic.

## Shapes

- **sphere** — radial gradient core with optional halo, asymmetry, and edge softness
- **capsule** — tapered capsule for sparks and streaks, with optional halo and hot end caps
- **ring** — soft annulus with optional halo

## Output format

- Default: **8-bit grayscale PNG** (luma only, black background). Great for additive
  particle blending / tinting in a shader.
- `--alpha`: **8-bit luma-alpha PNG**. The alpha channel mirrors the intensity,
  so black pixels are fully transparent (premultiplied-grey style:
  `luma = intensity`, `alpha = intensity`).
- **Borders are guaranteed to be zero by default.** A smooth radial border fade is
  applied after rendering and blur, so textures never show a hard or square edge
  when the glow is larger than the canvas.

## Canvas fit and edge fade

The final image is multiplied by a **radial** mask after rendering and blur:

```text
r    = sqrt((x - cx)^2 + (y - cy)^2)
d    = max(r, min_radius) - min_radius
fade = clamp((edge - d) / edge, 0, 1)
mask = fade^exponent
```

`min_radius` is the pixel radius where the fade starts. `edge` is the remaining
distance to the canvas edge, so the mask reaches zero exactly at the inscribed
circle and every border pixel is zero. The contour is round, not a square
vignette.

- `--edge-fade-min-radius <PX>` sets `min_radius`. It defaults to 3/4 of half
  the texture size, so a 256 px texture starts at `96` px.
- `--edge-fade-falloff <F>` (alias `--edge-fade-exponent`) sets `exponent`.
  `1.0` is linear; higher values dim sooner, lower values hold brightness longer.
- `--edge-fade <PX>` is the older width-based form: it sets
  `min_radius = half_size - PX`. `--edge-fade-min-radius` takes precedence.
- `--edge-fade 0` disables the mask.

The fade is only applied automatically when the content does not fit inside the
canvas. If it fits, the image is left unfaded. Passing either start option
explicitly still forces the fade.

```bash
--edge-fade-min-radius 64 --edge-fade-falloff 1.0   # linear fade from radius 64
--edge-fade-min-radius 64 --edge-fade-falloff 2.0   # dims sooner
--edge-fade-min-radius 64 --edge-fade-falloff 0.5   # holds brightness longer
```

When content cannot finish inside the canvas, a warning is printed with the
minimum `--size` that would fit (plus the next power of two) and, when possible,
a smaller `--glow-radius` that fits the current canvas. The image is still
written; the radial fade handles the clipped edge.

## Usage

```bash
# Sphere with a halo and one side pushed outward
cargo run --release -- sphere \
  --size 256 --radius 80 --falloff 2 --glow 0.35 --glow-radius 24 \
  --asym 0.35 --asym-angle 315 -o out/sphere.png

# Tapered spark at -30 degrees
cargo run --release -- capsule \
  --size 256 --length 180 --thickness 26 --taper 0.75 --angle -30 \
  --glow 0.3 --glow-radius 18 --hot-ends 0.4 -o out/capsule.png

# Glowing ring
cargo run --release -- ring \
  --size 256 --radius 82 --thickness 14 --falloff 2.5 \
  --glow 0.3 --glow-radius 20 -o out/ring.png

# Same sphere but with an alpha channel
cargo run --release -- sphere --radius 80 --glow 0.4 --alpha -o out/sphere_alpha.png
```

Run `shape_maker2d <shape> --help` for the full parameter list.

> The 256 px examples above use halos that extend beyond the canvas, so they
> print a fit warning and rely on the automatic border fade. Use `--size 512`
> if you want the full natural halo.

### Common options

| Option | Default | Description |
|---|---|---|
| `-o, --output <PATH>` | required | Output PNG path (parent directories are created) |
| `--size <PX>` | `256` | Square canvas size in pixels |
| `--ssaa <N>` | `1` | Supersampling factor per axis (`1..=8`) |
| `--alpha` | off | Output luma-alpha instead of luma |
| `--blur <SIGMA>` | `0` | Gaussian blur sigma in pixels applied to the final image |
| `--edge-fade <PX>` | auto | Width-based fade start; `0` disables the fade |
| `--edge-fade-min-radius <PX>` | 3/4 of half size | Radius where the fade begins, when content does not fit |
| `--edge-fade-falloff <F>` | `1.0` | Fade exponent; higher dims sooner, lower holds brightness longer |

### Sphere

| Option | Default | Description |
|---|---|---|
| `--radius <PX>` | `64` | Core radius |
| `--falloff <EXP>` | `2` | Brightness falloff exponent; higher = tighter hotspot |
| `--softness <PX>` | `1.5` | Edge softness |
| `--glow <STRENGTH>` | `0` | Halo strength; `0` disables the halo |
| `--glow-radius <PX>` | `16` | Halo falloff distance |
| `--asym <[-1,1]>` | `0` | Directional radius skew; `0` keeps the sphere round |
| `--asym-angle <DEG>` | `0` | Direction of the asymmetry |

### Capsule

| Option | Default | Description |
|---|---|---|
| `--length <PX>` | `160` | Distance between the two end caps' centers |
| `--thickness <PX>` | `28` | Diameter of the wide end |
| `--taper <[0,1]>` | `0.5` | Shrinks the far end; `0` = uniform capsule, `1` = pointed tip |
| `--angle <DEG>` | `0` | Orientation from the positive X axis |
| `--falloff <EXP>` | `2` | Falloff exponent from the medial axis |
| `--softness <PX>` | `1.5` | Edge softness |
| `--glow <STRENGTH>` | `0` | Halo strength |
| `--glow-radius <PX>` | `16` | Halo falloff distance |
| `--hot-ends <STRENGTH>` | `0` | Extra brightness at the end caps |

### Ring

| Option | Default | Description |
|---|---|---|
| `--radius <PX>` | `80` | Radius of the ring centerline |
| `--thickness <PX>` | `16` | Thickness of the ring band |
| `--falloff <EXP>` | `2` | Falloff exponent across the band |
| `--softness <PX>` | `1.5` | Edge softness |
| `--glow <STRENGTH>` | `0` | Halo strength around the band |
| `--glow-radius <PX>` | `16` | Halo falloff distance |

## Library use

```rust
use shape_maker2d::{Sphere, RenderOptions, blur, export, fade};
use shape_maker2d::shapes::render;
use std::path::Path;

let sphere = Sphere {
    radius: 48.0,
    glow_strength: 0.4,
    glow_radius: 20.0,
    ..Sphere::default()
};
let mut field = render(&sphere, &RenderOptions { width: 128, height: 128, supersample: 2 });
blur::gaussian_blur(&mut field, 0.4);
fade::radial_fade(&mut field, 40.0, 23.5, 1.0); // fade from r=40 to the border
export::save_png(&field, Path::new("out/sphere.png"), false)?;
```

## Development

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```


## License

GPL v3
