//! Separable Gaussian blur for scalar intensity fields.

use crate::field::Field;

/// Build a normalized 1D Gaussian kernel with the given sigma.
pub fn gaussian_kernel(sigma: f32) -> Vec<f32> {
    if sigma <= 0.0 {
        return vec![1.0];
    }

    let radius = (sigma * 3.0).ceil() as usize;
    if radius == 0 {
        return vec![1.0];
    }

    let two_sigma_sq = 2.0 * sigma * sigma;
    let radius_i = radius as isize;
    let mut kernel = Vec::with_capacity(radius * 2 + 1);
    let mut sum = 0.0;

    for i in -radius_i..=radius_i {
        let x = i as f32;
        let value = (-x * x / two_sigma_sq).exp();
        sum += value;
        kernel.push(value);
    }

    for value in &mut kernel {
        *value /= sum;
    }

    kernel
}

/// Apply a separable Gaussian blur in place.
///
/// Edges are clamped to the nearest border pixel.
pub fn gaussian_blur(field: &mut Field, sigma: f32) {
    if sigma <= 0.0 {
        return;
    }

    let kernel = gaussian_kernel(sigma);
    let radius = (kernel.len() / 2) as isize;
    let (width, height) = (field.width(), field.height());
    let len = width * height;

    let src = field.data().to_vec();
    let mut tmp = vec![0.0f32; len];

    // Horizontal pass.
    for y in 0..height {
        for x in 0..width {
            let mut sum = 0.0;
            for (k, &weight) in kernel.iter().enumerate() {
                let offset = k as isize - radius;
                let nx = (x as isize + offset).clamp(0, width as isize - 1) as usize;
                sum += src[y * width + nx] * weight;
            }
            tmp[y * width + x] = sum;
        }
    }

    // Vertical pass, writing back into the field.
    let out = field.data_mut();
    for y in 0..height {
        for x in 0..width {
            let mut sum = 0.0;
            for (k, &weight) in kernel.iter().enumerate() {
                let offset = k as isize - radius;
                let ny = (y as isize + offset).clamp(0, height as isize - 1) as usize;
                sum += tmp[ny * width + x] * weight;
            }
            out[y * width + x] = sum;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_is_normalized_and_symmetric() {
        let kernel = gaussian_kernel(2.0);
        let sum: f32 = kernel.iter().sum();
        assert!((sum - 1.0).abs() < 1e-5);
        for i in 0..kernel.len() / 2 {
            let j = kernel.len() - 1 - i;
            assert!((kernel[i] - kernel[j]).abs() < 1e-6);
        }
    }

    #[test]
    fn blur_preserves_constant_field() {
        let mut field = Field::from_vec(8, 8, vec![0.5; 64]);
        gaussian_blur(&mut field, 2.0);
        for &value in field.data() {
            assert!((value - 0.5).abs() < 1e-5);
        }
    }

    #[test]
    fn blur_spreads_a_single_bright_pixel() {
        let mut field = Field::new(9, 9);
        field.set(4, 4, 1.0);
        gaussian_blur(&mut field, 1.0);

        assert!(field.get(4, 4) < 1.0);
        assert!(field.get(3, 4) > 0.0);
        assert!(field.get(4, 3) > 0.0);
        assert!((field.get(3, 4) - field.get(4, 3)).abs() < 1e-6);
    }

    #[test]
    fn zero_sigma_is_a_no_op() {
        let data = vec![0.1, 0.2, 0.3, 0.4];
        let mut field = Field::from_vec(2, 2, data.clone());
        gaussian_blur(&mut field, 0.0);
        assert_eq!(field.data(), data.as_slice());
    }
}
