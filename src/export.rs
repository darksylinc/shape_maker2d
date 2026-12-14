//! PNG export.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, anyhow};
use image::{ImageBuffer, Luma, LumaA};

use crate::field::Field;

#[inline]
fn to_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Save a field as a PNG.
///
/// By default the image is 8-bit grayscale (luma only). When `with_alpha` is
/// set, the output is 8-bit luma-alpha with the alpha channel mirroring the
/// intensity, so black pixels become fully transparent.
pub fn save_png(field: &Field, path: &Path, with_alpha: bool) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create output directory {}", parent.display()))?;
    }

    let (width, height) = (field.width() as u32, field.height() as u32);
    let rgba_len = (width as usize) * (height as usize);

    let buffer: Vec<u8> = if with_alpha {
        let mut buffer = Vec::with_capacity(rgba_len * 2);
        for &value in field.data() {
            let byte = to_u8(value);
            buffer.push(byte);
            buffer.push(byte);
        }
        buffer
    } else {
        field.data().iter().copied().map(to_u8).collect()
    };

    if with_alpha {
        let image: ImageBuffer<LumaA<u8>, Vec<u8>> =
            ImageBuffer::from_raw(width, height, buffer)
                .ok_or_else(|| anyhow!("failed to build luma-alpha image buffer"))?;
        image
            .save(path)
            .with_context(|| format!("failed to save PNG to {}", path.display()))?;
    } else {
        let image: ImageBuffer<Luma<u8>, Vec<u8>> = ImageBuffer::from_raw(width, height, buffer)
            .ok_or_else(|| anyhow!("failed to build luma image buffer"))?;
        image
            .save(path)
            .with_context(|| format!("failed to save PNG to {}", path.display()))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_grayscale_png_with_expected_dimensions() {
        let dir = std::env::temp_dir().join("shape_maker2d_tests");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("grayscale.png");

        let field = Field::from_vec(
            4,
            3,
            vec![0.0, 0.5, 1.0, 0.25, 0.75, 0.1, 0.9, 0.2, 0.4, 0.6, 0.8, 0.3],
        );
        save_png(&field, &path, false).unwrap();

        let image = image::open(&path).unwrap();
        assert_eq!(image.width(), 4);
        assert_eq!(image.height(), 3);
        assert_eq!(image.to_luma8().get_pixel(1, 0)[0], 128);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn writes_alpha_png_with_mirrored_alpha() {
        let dir = std::env::temp_dir().join("shape_maker2d_tests");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("alpha.png");

        let field = Field::from_vec(2, 1, vec![0.0, 1.0]);
        save_png(&field, &path, true).unwrap();

        let image = image::open(&path).unwrap().to_luma_alpha8();
        assert_eq!(image.get_pixel(0, 0)[0], 0);
        assert_eq!(image.get_pixel(0, 0)[1], 0);
        assert_eq!(image.get_pixel(1, 0)[0], 255);
        assert_eq!(image.get_pixel(1, 0)[1], 255);
        let _ = fs::remove_file(path);
    }
}
