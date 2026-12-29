// SPDX-License-Identifier: GPL-3.0-only
//! Golden-image helper for rendering tests (NFR-14, feature `testing`).
//!
//! Goldens are PNG files under `tests/golden/render/<name>.png` in the workspace. On a mismatch
//! the helper writes the actual image and a difference image to `target/golden-diff/` and
//! panics with both images as ASCII rasters, so the difference is readable in the CI log.
//! `UPDATE_GOLDEN=1` writes the actual image as the new golden instead.
//!
//! This module is test support: it panics, prints and reads `UPDATE_GOLDEN` on purpose.
#![allow(clippy::panic, clippy::print_stderr)]

use std::path::{Path, PathBuf};

use crate::Bitmap;

/// Root of the workspace (two levels above this crate).
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Path of the golden image `name`.
pub fn golden_path(name: &str) -> PathBuf {
    workspace_root()
        .join("tests/golden/render")
        .join(format!("{name}.png"))
}

/// Compares `actual` pixel by pixel with the golden image `name` (e.g. `fr-mrk-01-cutmark`).
///
/// # Panics
/// If the golden is missing or differs (unless `UPDATE_GOLDEN=1`).
pub fn assert_golden(name: &str, actual: &Bitmap) {
    let path = golden_path(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some_and(|value| value == "1") {
        write_png(&path, actual);
        eprintln!("updated golden {}", path.display());
        return;
    }
    let expected = match std::fs::read(&path) {
        Ok(bytes) => Bitmap::from_png(&bytes)
            .unwrap_or_else(|error| panic!("golden {} unreadable: {error}", path.display())),
        Err(error) => panic!(
            "golden {} missing ({error}); run with UPDATE_GOLDEN=1 to create it\nactual:\n{}",
            path.display(),
            actual.to_ascii()
        ),
    };
    if &expected == actual {
        return;
    }
    let diff_dir = workspace_root().join("target/golden-diff");
    let actual_path = diff_dir.join(format!("{name}.actual.png"));
    let diff_path = diff_dir.join(format!("{name}.diff.png"));
    write_png(&actual_path, actual);
    write_png(&diff_path, &difference(&expected, actual));
    panic!(
        "golden {name} differs (expected {}x{}, actual {}x{}); actual: {}, diff: {}\n\
         expected:\n{}\nactual:\n{}",
        expected.width(),
        expected.height(),
        actual.width(),
        actual.height(),
        actual_path.display(),
        diff_path.display(),
        expected.to_ascii(),
        actual.to_ascii()
    );
}

/// Largest difference of a color value to the golden: the edges of the small texts are smoothed and
/// may be rounded differently on another platform.
const COLOR_TOLERANCE: u8 = 2;

/// Compares the color image `png` with `tests/golden/preview/<name>.png` (FR-PRV-01).
///
/// # Panics
/// If the golden is missing or differs (unless `UPDATE_GOLDEN=1`).
pub fn assert_golden_color(name: &str, png: &[u8]) {
    let path = workspace_root()
        .join("tests/golden/preview")
        .join(format!("{name}.png"));
    if std::env::var_os("UPDATE_GOLDEN").is_some_and(|value| value == "1") {
        write_file(&path, png);
        eprintln!("updated golden {}", path.display());
        return;
    }
    let expected = std::fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "golden {} missing ({error}); run with UPDATE_GOLDEN=1 to create it",
            path.display()
        )
    });
    let (expected, actual) = (rgb(&expected), rgb(png));
    let same = expected.dimensions() == actual.dimensions()
        && expected
            .as_raw()
            .iter()
            .zip(actual.as_raw())
            .all(|(a, b)| a.abs_diff(*b) <= COLOR_TOLERANCE);
    if !same {
        let file = workspace_root()
            .join("target/golden-diff")
            .join(format!("{name}.actual.png"));
        write_file(&file, png);
        panic!(
            "golden {name} differs (expected {:?}, actual {:?}); actual: {}",
            expected.dimensions(),
            actual.dimensions(),
            file.display()
        );
    }
}

/// The colors of a PNG.
///
/// # Panics
/// If it is not a readable PNG.
pub fn rgb(png: &[u8]) -> image::RgbImage {
    image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .unwrap_or_else(|error| panic!("PNG unreadable: {error}"))
        .to_rgb8()
}

/// Black where the two images differ; the size covers both.
pub fn difference(a: &Bitmap, b: &Bitmap) -> Bitmap {
    let width = a.width().max(b.width());
    let height = a.height().max(b.height());
    let mut diff = Bitmap::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let inside_both = x < a.width().min(b.width()) && y < a.height().min(b.height());
            diff.set(x, y, !inside_both || a.get(x, y) != b.get(x, y));
        }
    }
    diff
}

fn write_png(path: &Path, bitmap: &Bitmap) {
    let png = bitmap
        .to_png()
        .unwrap_or_else(|error| panic!("cannot encode PNG: {error}"));
    write_file(path, &png);
}

fn write_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", parent.display()));
    }
    std::fs::write(path, bytes)
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
}

/// Writes a PNG of all 256 gray values from black (left) to white, one per column (FR-EXT-11).
///
/// # Panics
/// If the file cannot be written.
#[allow(clippy::unwrap_used)]
pub fn write_gray_ramp(file: &Path, height: u32) {
    let gray = |x: u32, _| image::Luma([u8::try_from(x).unwrap()]);
    image::GrayImage::from_fn(256, height, gray)
        .save(file)
        .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difference_marks_changed_and_extra_pixels() {
        let mut a = Bitmap::new(2, 1);
        let b = Bitmap::new(3, 1);
        a.set(0, 0, true);
        assert_eq!(difference(&a, &b).to_ascii(), "#.#\n");
    }

    #[test]
    fn nfr_14_golden_helper_self_test() {
        // The golden of a 3x2 checker pattern is part of the repository.
        let mut bitmap = Bitmap::new(3, 2);
        bitmap.set(0, 0, true);
        bitmap.set(2, 0, true);
        bitmap.set(1, 1, true);
        assert_golden("nfr-14-golden-helper", &bitmap);
    }
}
