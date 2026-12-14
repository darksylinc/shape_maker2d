use std::fs;
use std::path::Path;
use std::process::Command;

use image::DynamicImage;

fn output_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("shape_maker2d_cli_tests");
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(args: &[&str]) {
    let output = run_captured(args);
    assert!(output.status.success(), "command failed: {args:?}");
}

fn run_captured(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_shape_maker2d"))
        .args(args)
        .output()
        .expect("failed to run shape_maker2d")
}

fn assert_borders_zero(image: &image::GrayImage) {
    let (width, height) = image.dimensions();
    for x in 0..width {
        assert_eq!(image.get_pixel(x, 0)[0], 0, "top border at x={x}");
        assert_eq!(
            image.get_pixel(x, height - 1)[0],
            0,
            "bottom border at x={x}"
        );
    }
    for y in 0..height {
        assert_eq!(image.get_pixel(0, y)[0], 0, "left border at y={y}");
        assert_eq!(image.get_pixel(width - 1, y)[0], 0, "right border at y={y}");
    }
}

fn decode(path: &Path) -> DynamicImage {
    image::open(path).unwrap()
}

#[test]
fn sphere_defaults_to_grayscale() {
    let path = output_dir().join("sphere_cli.png");
    run(&[
        "sphere",
        "--size",
        "64",
        "--radius",
        "16",
        "-o",
        path.to_str().unwrap(),
    ]);

    let image = decode(&path);
    assert_eq!((image.width(), image.height()), (64, 64));
    assert!(matches!(image, DynamicImage::ImageLuma8(_)));
    let _ = fs::remove_file(path);
}

#[test]
fn alpha_flag_adds_an_alpha_channel() {
    let path = output_dir().join("capsule_cli_alpha.png");
    run(&[
        "capsule",
        "--size",
        "64",
        "--length",
        "40",
        "--thickness",
        "8",
        "--angle",
        "-30",
        "--alpha",
        "-o",
        path.to_str().unwrap(),
    ]);

    let image = decode(&path);
    assert_eq!((image.width(), image.height()), (64, 64));
    assert!(matches!(image, DynamicImage::ImageLumaA8(_)));
    let _ = fs::remove_file(path);
}

#[test]
fn ring_renders_with_a_halo() {
    let path = output_dir().join("ring_cli.png");
    run(&[
        "ring",
        "--size",
        "64",
        "--radius",
        "20",
        "--thickness",
        "4",
        "--glow",
        "0.4",
        "-o",
        path.to_str().unwrap(),
    ]);

    let image = decode(&path).to_luma8();
    let center = image.get_pixel(32, 32)[0];
    let band = image.get_pixel(52, 32)[0];
    assert!(center < 60, "center should be dim, got {center}");
    assert!(band > 200, "band should be bright, got {band}");
    assert_borders_zero(&image);
    let _ = fs::remove_file(path);
}

#[test]
fn oversized_glow_is_warned_about_and_faded_to_zero() {
    let path = output_dir().join("oversized_glow.png");
    let output = run_captured(&[
        "sphere",
        "--size",
        "64",
        "--radius",
        "20",
        "--glow",
        "1.0",
        "--glow-radius",
        "20",
        "-o",
        path.to_str().unwrap(),
    ]);
    assert!(output.status.success());

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("too small"), "stderr was: {stderr}");
    assert!(stderr.contains("--size"), "stderr was: {stderr}");
    assert!(stderr.contains("--glow-radius"), "stderr was: {stderr}");

    let image = decode(&path).to_luma8();
    assert_borders_zero(&image);
    let _ = fs::remove_file(&path);

    // The suggested size must actually silence the warning.
    let suggested = stderr
        .split("try --size ")
        .nth(1)
        .expect("missing --size suggestion")
        .split_whitespace()
        .next()
        .expect("missing suggested size")
        .to_string();
    let retry_path = output_dir().join("oversized_glow_retry.png");
    let retry_path = retry_path.to_str().unwrap().to_string();
    let retry = run_captured(&[
        "sphere",
        "--size",
        &suggested,
        "--radius",
        "20",
        "--glow",
        "1.0",
        "--glow-radius",
        "20",
        "-o",
        &retry_path,
    ]);
    assert!(retry.status.success());
    let retry_stderr = String::from_utf8_lossy(&retry.stderr);
    assert!(
        !retry_stderr.contains("too small"),
        "suggested size {suggested} still warns: {retry_stderr}"
    );
    assert_borders_zero(&decode(Path::new(&retry_path)).to_luma8());
    let _ = fs::remove_file(retry_path);
}

#[test]
fn edge_fade_falloff_changes_the_curve_and_keeps_borders_zero() {
    let early_path = output_dir().join("falloff_early.png");
    let late_path = output_dir().join("falloff_late.png");

    let args = |path: &Path, falloff: &str| {
        vec![
            "sphere".to_string(),
            "--size".to_string(),
            "128".to_string(),
            "--radius".to_string(),
            "20".to_string(),
            "--glow".to_string(),
            "1.0".to_string(),
            "--glow-radius".to_string(),
            "20".to_string(),
            "--edge-fade".to_string(),
            "100".to_string(),
            "--edge-fade-falloff".to_string(),
            falloff.to_string(),
            "-o".to_string(),
            path.to_str().unwrap().to_string(),
        ]
    };

    let early_args = args(&early_path, "0.5");
    run(&early_args.iter().map(String::as_str).collect::<Vec<_>>());
    let late_args = args(&late_path, "2.0");
    run(&late_args.iter().map(String::as_str).collect::<Vec<_>>());

    let early = decode(&early_path).to_luma8();
    let late = decode(&late_path).to_luma8();
    assert_borders_zero(&early);
    assert_borders_zero(&late);

    let probe_x = 64 + 30;
    let low_exponent = early.get_pixel(probe_x, 64)[0];
    let high_exponent = late.get_pixel(probe_x, 64)[0];
    assert!(
        low_exponent > high_exponent,
        "higher exponent should dim sooner: low={low_exponent}, high={high_exponent}"
    );

    let invalid = args(&late_path, "0");
    let invalid_output = run_captured(&invalid.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(!invalid_output.status.success());
    assert!(
        String::from_utf8_lossy(&invalid_output.stderr).contains("--edge-fade-falloff"),
        "stderr was: {}",
        String::from_utf8_lossy(&invalid_output.stderr)
    );

    let _ = fs::remove_file(early_path);
    let _ = fs::remove_file(late_path);
}

#[test]
fn fitting_content_is_not_faded_by_default() {
    let default_path = output_dir().join("fit_default.png");
    let disabled_path = output_dir().join("fit_disabled.png");

    run(&[
        "sphere",
        "--size",
        "256",
        "--radius",
        "100",
        "-o",
        default_path.to_str().unwrap(),
    ]);
    run(&[
        "sphere",
        "--size",
        "256",
        "--radius",
        "100",
        "--edge-fade",
        "0",
        "-o",
        disabled_path.to_str().unwrap(),
    ]);

    let default_image = fs::read(&default_path).unwrap();
    let disabled_image = fs::read(&disabled_path).unwrap();
    assert_eq!(
        default_image, disabled_image,
        "fitting content should be left untouched"
    );

    let _ = fs::remove_file(default_path);
    let _ = fs::remove_file(disabled_path);
}

#[test]
fn default_fade_min_radius_is_three_quarters_of_half() {
    let default_path = output_dir().join("default_min_radius.png");
    let explicit_path = output_dir().join("explicit_min_radius_96.png");

    let args = |path: &Path| {
        vec![
            "sphere".to_string(),
            "--size".to_string(),
            "256".to_string(),
            "--radius".to_string(),
            "80".to_string(),
            "--glow".to_string(),
            "0.35".to_string(),
            "--glow-radius".to_string(),
            "24".to_string(),
            "-o".to_string(),
            path.to_str().unwrap().to_string(),
        ]
    };

    let default_args = args(&default_path);
    run(&default_args.iter().map(String::as_str).collect::<Vec<_>>());
    let explicit_args = {
        let mut args = args(&explicit_path);
        args.insert(args.len() - 2, "--edge-fade-min-radius".to_string());
        args.insert(args.len() - 2, "96".to_string());
        args
    };
    run(&explicit_args.iter().map(String::as_str).collect::<Vec<_>>());

    let default_image = fs::read(&default_path).unwrap();
    let explicit_image = fs::read(&explicit_path).unwrap();
    assert_eq!(
        default_image, explicit_image,
        "default min radius for 256 should be 96"
    );

    let _ = fs::remove_file(default_path);
    let _ = fs::remove_file(explicit_path);
}

#[test]
fn edge_fade_min_radius_sets_the_fade_start() {
    let path = output_dir().join("fade_min_radius.png");
    run(&[
        "sphere",
        "--size",
        "128",
        "--radius",
        "20",
        "--glow",
        "1.0",
        "--glow-radius",
        "20",
        "--edge-fade-min-radius",
        "40",
        "--edge-fade-falloff",
        "1.0",
        "-o",
        path.to_str().unwrap(),
    ]);

    let image = decode(&path).to_luma8();
    assert_borders_zero(&image);

    let inner = image.get_pixel(64 + 30, 64)[0];
    let outer = image.get_pixel(64 + 60, 64)[0];
    assert!(
        inner > outer,
        "inside min-radius should be brighter: inner={inner}, outer={outer}"
    );
    let _ = fs::remove_file(path);
}

#[test]
fn alpha_glow_is_also_faded_to_zero_at_borders() {
    let path = output_dir().join("alpha_glow_border.png");
    run(&[
        "capsule",
        "--size",
        "64",
        "--length",
        "50",
        "--thickness",
        "14",
        "--glow",
        "0.8",
        "--glow-radius",
        "20",
        "--alpha",
        "-o",
        path.to_str().unwrap(),
    ]);

    let image = decode(&path).to_luma_alpha8();
    let (width, height) = image.dimensions();
    for x in 0..width {
        assert_eq!(image.get_pixel(x, 0)[1], 0);
        assert_eq!(image.get_pixel(x, height - 1)[1], 0);
    }
    for y in 0..height {
        assert_eq!(image.get_pixel(0, y)[1], 0);
        assert_eq!(image.get_pixel(width - 1, y)[1], 0);
    }
    let _ = fs::remove_file(path);
}
