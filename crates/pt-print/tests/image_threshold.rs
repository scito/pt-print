// SPDX-License-Identifier: GPL-3.0-only
//! `--image-threshold` and the configuration key `image-threshold` (FR-EXT-11, Q-227).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::Path;

use common::{CliRunner, Outcome};
use pt_print_render::{Bitmap, testing::write_gray_ramp};

/// A ramp of all gray values from black to white, 20 dots high.
fn ramp(dir: &Path) -> String {
    let file = dir.join("ramp.png");
    write_gray_ramp(&file, 20);
    file.to_str().unwrap().to_owned()
}

fn write(runner: &CliRunner, dir: &Path, args: &[&str]) -> (Outcome, Option<Bitmap>) {
    let file = dir.join("label.png");
    let _ = std::fs::remove_file(&file);
    let output = ["--tape-width", "12", "-w", file.to_str().unwrap()];
    let outcome = runner.invoke([&output[..], args].concat());
    let png = std::fs::read(&file).ok();
    (outcome, png.map(|png| Bitmap::from_png(&png).unwrap()))
}

/// The number of black columns of each 256 px of the label.
fn black(runner: &CliRunner, dir: &Path, args: &[&str]) -> Vec<usize> {
    let (outcome, label) = write(runner, dir, args);
    assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    let label = label.unwrap();
    let column = |x: u32| (0..label.height()).any(|y| label.get(x, y));
    (0..label.width() / 256)
        .map(|part| (0..256).filter(|x| column(part * 256 + x)).count())
        .collect()
}

#[test]
fn fr_ext_11_image_threshold() {
    let dir = tempfile::tempdir().unwrap();
    let ramp = ramp(dir.path());
    let runner = CliRunner::new();
    let black = |args: &[&str]| black(&runner, dir.path(), args);
    assert_eq!(black(&["-i", &ramp]), [128]);
    assert_eq!(
        write(&runner, dir.path(), &["-i", &ramp]).1,
        write(
            &runner,
            dir.path(),
            &["-i", &ramp, "--image-threshold", "50"]
        )
        .1
    );
    // for the whole label, wherever it stands
    assert_eq!(
        black(&["-i", &ramp, "-I", &ramp, "--image-threshold", "25"]),
        [64, 64]
    );
    assert_eq!(black(&["--image-threshold=100", &ramp]), [255]);
    // for the following images
    let several = [
        "--multi-label",
        "-i",
        &ramp,
        "--image-threshold",
        "75",
        "-i",
        &ramp,
    ];
    assert_eq!(black(&several), [128, 192]);
    // Markdown images, which are scaled to the height of the line
    let markdown = format!("![]({ramp})");
    let count = |percent| {
        let args = ["-m", &markdown, "--image-threshold", percent];
        write(&runner, dir.path(), &args).1.unwrap().count_black()
    };
    assert!(count("25") < count("50") && count("50") < count("75"));
    // texts and QR codes do not change
    let text = ["Port", "-Q", "x"];
    assert_eq!(
        write(&runner, dir.path(), &text).1,
        write(
            &runner,
            dir.path(),
            &[&text[..], &["--image-threshold", "90"]].concat()
        )
        .1
    );
}

#[test]
fn fr_ext_11_invalid_image_threshold() {
    for value in ["0", "101", "256", "-1", "+5", "5.5", "", "auto", "50%"] {
        let outcome = CliRunner::new().invoke(["--image-threshold", value, "-i", "a.png"]);
        assert_eq!(
            (outcome.code, outcome.stderr),
            (
                1,
                format!("pt-print: invalid value for --image-threshold: '{value}'\n")
            )
        );
    }
    // V26
    CliRunner::new()
        .multi_label()
        .invoke(["-t", "a", "--image-threshold", "5", "-n", "b"])
        .assert_einval("Option --image-threshold can't be used between --text and --newline");
}

#[test]
fn fr_cfg_02_image_threshold_key() {
    let dir = tempfile::tempdir().unwrap();
    let ramp = ramp(dir.path());
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "image-threshold = 75\n").unwrap();
    let runner = CliRunner::new().config_path(&config);
    assert_eq!(black(&runner, dir.path(), &["-i", &ramp]), [192]);
    let args = ["--image-threshold", "25", "-i", &ramp];
    assert_eq!(black(&runner, dir.path(), &args), [64]);
    for value in ["0", "101", "\"auto\"", "5.5"] {
        std::fs::write(&config, format!("image-threshold = {value}\n")).unwrap();
        let (outcome, _) = write(&runner, dir.path(), &["-i", &ramp]);
        assert_eq!(outcome.code, 1, "{value}");
        assert!(
            outcome
                .stderr
                .ends_with(": invalid value for 'image-threshold'\n"),
            "{outcome:?}"
        );
    }
}
