// SPDX-License-Identifier: GPL-3.0-only
//! `--image-threshold`, `--dither` and their configuration keys (FR-EXT-11, Q-227, Q-234).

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

/// The image in Markdown, where `\\` in a path of Windows would escape the next character.
fn markdown(path: &str) -> String {
    format!("![](<{}>)", path.replace('\\', "/"))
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
    let markdown = markdown(&ramp);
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

/// The 256 columns from `start`.
fn columns(label: &Bitmap, start: u32) -> Bitmap {
    let mut part = Bitmap::new(256, label.height());
    for y in 0..label.height() {
        for x in 0..256 {
            part.set(x, y, label.get(start + x, y));
        }
    }
    part
}

#[test]
fn fr_ext_11_dither() {
    let dir = tempfile::tempdir().unwrap();
    let ramp = ramp(dir.path());
    let runner = CliRunner::new();
    let label = |args: &[&str]| {
        let (outcome, label) = write(&runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
        label.unwrap()
    };
    let plain = label(&["-i", &ramp]);
    let dithered = label(&["-i", &ramp, "--dither"]);
    assert_ne!(dithered, plain);
    assert_eq!(
        label(&["--multi-label", "--dither", "--no-dither", "-i", &ramp]),
        plain
    );
    // darker with a larger threshold
    let count =
        |percent| label(&["--dither", "--image-threshold", percent, "-i", &ramp]).count_black();
    assert!(count("25") < count("50") && count("50") < count("75"));
    // for the following images
    let several = label(&["--multi-label", "-i", &ramp, "--dither", "-i", &ramp]);
    assert_eq!(columns(&several, 0), plain);
    assert_eq!(columns(&several, 256), dithered);
    // pairs of dots (Q-227 (3))
    assert_eq!(
        label(&["-H", "--dither", "-i", &ramp]),
        dithered.stretch_along(2)
    );
    // Markdown images
    let markdown = markdown(&ramp);
    assert_ne!(
        label(&["-m", &markdown]),
        label(&["-m", &markdown, "--dither"])
    );
    // V26
    for option in ["--dither", "--no-dither"] {
        CliRunner::new()
            .multi_label()
            .invoke(["-t", "a", option, "-n", "b"])
            .assert_einval(&format!(
                "Option {option} can't be used between --text and --newline"
            ));
    }
}

/// The pattern of `--high-resolution` (Q-234).
#[test]
fn fr_ext_11_dither_pattern() {
    let dir = tempfile::tempdir().unwrap();
    let ramp = ramp(dir.path());
    let runner = CliRunner::new();
    let label = |args: &[&str]| {
        let (outcome, label) = write(&runner, dir.path(), args);
        assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
        label.unwrap()
    };
    let markdown = markdown(&ramp);
    for image in [["-i", &ramp], ["-I", &ramp], ["-m", &markdown]] {
        let with = |args: &[&str]| label(&[args, &image[..]].concat());
        let pairs = with(&["-H", "--dither"]);
        assert_eq!(with(&["-H", "--dither=pairs"]), pairs);
        let fine = with(&["-H", "--dither=fine"]);
        assert_ne!(fine, pairs);
        assert_eq!(
            (fine.width(), fine.height()),
            (pairs.width(), pairs.height())
        );
        assert_eq!(with(&["-H", "--dither=f"]), fine);
        // without --high-resolution the same
        assert_eq!(with(&["--dither=fine"]), with(&["--dither"]));
    }
    // Markdown images in rotated blocks keep pairs of dots
    let square = dir.path().join("square.png");
    write_gray_ramp(&square, 256);
    let square = self::markdown(square.to_str().unwrap());
    let rotated = |dither| label(&["-H", "-r", dither, "-m", &square]);
    assert_eq!(rotated("--dither=fine"), rotated("--dither"));
    // the value only with `=`: the next word is an image
    assert_eq!(
        label(&["--dither", &ramp]),
        label(&["--dither", "-I", &ramp])
    );
    for value in ["", "Fine", "true", "x"] {
        let outcome = runner.invoke([&format!("--dither={value}"), "-i", "a.png"]);
        assert_eq!(
            (outcome.code, outcome.stderr),
            (
                1,
                format!("pt-print: invalid value for --dither: '{value}'\n")
            )
        );
    }
}

#[test]
fn fr_cfg_02_dither_key() {
    let dir = tempfile::tempdir().unwrap();
    let ramp = ramp(dir.path());
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "dither = true\n").unwrap();
    let plain = CliRunner::new();
    let runner = CliRunner::new().config_path(&config);
    let label = |runner: &CliRunner, args: &[&str]| write(runner, dir.path(), args).1.unwrap();
    assert_eq!(
        label(&runner, &["-i", &ramp]),
        label(&plain, &["--dither", "-i", &ramp])
    );
    assert_eq!(
        label(&runner, &["--no-dither", "-i", &ramp]),
        label(&plain, &["-i", &ramp])
    );
    for (value, option) in [
        ("\"pairs\"", "--dither"),
        ("\"fine\"", "--dither=fine"),
        ("false", "--no-dither"),
    ] {
        std::fs::write(&config, format!("dither = {value}\n")).unwrap();
        assert_eq!(
            label(&runner, &["-H", "-i", &ramp]),
            label(&plain, &["-H", option, "-i", &ramp]),
            "{value}"
        );
    }
    for value in ["1", "\"true\"", "\"off\""] {
        std::fs::write(&config, format!("dither = {value}\n")).unwrap();
        let (outcome, _) = write(&runner, dir.path(), &["-i", &ramp]);
        assert_eq!(outcome.code, 1);
        assert!(
            outcome.stderr.ends_with(": invalid value for 'dither'\n"),
            "{outcome:?}"
        );
    }
}
