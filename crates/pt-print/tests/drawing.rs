// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests of `--draw-svg-path`, `--draw-viewbox`, `--draw-stroke` and `--draw-fill`
//! (M12.6, FR-EXT-06). The drawing itself is tested in `pt-print-render`.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{CliRunner, Outcome};
use pt_print_render::Bitmap;

const AREA: &str = "0 0 32 24";
const LINE: &str = "M2 12H30";

fn png(extra: &[&str]) -> (Outcome, Option<Bitmap>) {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("label.png");
    let mut args = vec!["--force-tape-width", "76", "-w", out.to_str().unwrap()];
    args.extend_from_slice(extra);
    let outcome = CliRunner::new().invoke(args);
    let label = std::fs::read(&out)
        .ok()
        .map(|bytes| Bitmap::from_png(&bytes).unwrap());
    (outcome, label)
}

#[track_caller]
fn label(extra: &[&str]) -> Bitmap {
    let (outcome, label) = png(extra);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    label.unwrap()
}

#[track_caller]
fn assert_error(extra: &[&str], message: &str) {
    let (outcome, label) = png(extra);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(outcome.stderr.contains(message), "{}", outcome.stderr);
    assert!(label.is_none());
}

/// The black rows of a column in the middle of the label.
fn rows(label: &Bitmap) -> Vec<u32> {
    let x = label.width() / 2;
    (0..label.height()).filter(|y| label.get(x, *y)).collect()
}

#[test]
fn fr_ext_06_options_are_order_dependent() {
    let area = ["--draw-viewbox", AREA];
    let one = label(&[&["--multi-label"][..], &area, &["--draw-svg-path", LINE]].concat());
    assert_eq!((one.width(), rows(&one).len()), (101, 2));
    // the settings stay until the next option of the same name
    let two = label(
        &[
            &["--multi-label"][..],
            &area,
            &["--draw-svg-path", LINE, "--draw-stroke", "10px"],
            &["--draw-svg-path", LINE],
        ]
        .concat(),
    );
    // stroke of 10 px: 32 / 24 · 66 + 10
    assert_eq!(two.width(), 101 + 98);
    let black = |x: u32| (0..76).filter(|y| two.get(x, *y)).count();
    assert_eq!((black(50), black(101 + 49)), (2, 10));
    // `none`: the bounding box again, which a horizontal line does not have
    assert_error(
        &[
            &["--multi-label"][..],
            &area,
            &["--draw-viewbox", "none", "--draw-svg-path", LINE],
        ]
        .concat(),
        "SVG path has no height, use --draw-viewbox: 'M2 12H30'",
    );
}

#[test]
fn fr_ext_06_fill() {
    let square = ["--draw-svg-path", "M0 0H9V9H0Z"];
    let filled = label(&[&["--multi-label", "--draw-fill"][..], &square].concat());
    assert_eq!((filled.width(), filled.count_black()), (76, 76 * 76));
    let outline = label(
        &[
            &["--multi-label", "--draw-fill", "--no-draw-fill"][..],
            &square,
        ]
        .concat(),
    );
    assert_eq!(rows(&outline), [0, 1, 74, 75]);
}

#[test]
fn fr_ext_06_negative_numbers_are_values() {
    let label = label(&[
        "--draw-viewbox",
        "-5 -5 10 10",
        "--draw-svg-path",
        "M-5 0H5",
    ]);
    assert_eq!(rows(&label), [37, 38]);
}

#[test]
fn fr_ext_06_vmargin_invert_and_high_resolution() {
    let draw = ["--draw-viewbox", AREA, "--draw-svg-path", "M0 0H32V24H0Z"];
    // --vmargin counts from the edge of the tape, 4 px of it are not printed (Q-167)
    let margin = label(&[&["--vmargin", "14px:24px"][..], &draw].concat());
    assert_eq!(margin.height(), 76);
    assert_eq!(rows(&margin), [10, 11, 54, 55]);
    let normal = label(&draw);
    let inverted = label(&[&["--invert"][..], &draw].concat());
    assert_eq!(inverted, normal.inverted(76));
    let high = label(&[&["--high-resolution"][..], &draw].concat());
    assert!(high.width().abs_diff(2 * normal.width()) <= 1);
}

#[test]
fn fr_ext_06_errors_write_nothing() {
    let draw = |data| ["--draw-viewbox", AREA, "--draw-svg-path", data];
    assert_error(&draw(""), "SVG path draws nothing: ''");
    assert_error(
        &draw("hello"),
        "invalid SVG path data at character 2: 'hello'",
    );
    assert_error(
        &draw("M0 0H40"),
        "SVG path exceeds the area of --draw-viewbox: 'M0 0H40'",
    );
    for (option, value) in [
        ("--draw-viewbox", "0 0 24"),
        ("--draw-viewbox", "0 0 0 24"),
        ("--draw-stroke", "0"),
        ("--draw-stroke", "101px"),
        ("--draw-stroke", "11"),
    ] {
        assert_error(
            &[option, value, "--draw-svg-path", LINE],
            &format!("invalid value for {option}: '{value}'"),
        );
    }
}

#[test]
fn fr_cli_14_force_clips_with_a_warning() {
    let args = ["-f", "--draw-viewbox", AREA, "--draw-svg-path", "M0 12H40"];
    let (outcome, label) = png(&args);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    let warning = "warning: SVG path exceeds the area of --draw-viewbox: 'M0 12H40', clipped\n";
    assert!(outcome.stdout.contains(warning), "{}", outcome.stdout);
    assert_eq!(label.unwrap().width(), 101);
}

#[test]
fn v26_draw_options_between_text_and_newline() {
    for option in [
        &["--draw-viewbox", AREA][..],
        &["--draw-stroke", "3px"],
        &["--draw-fill"],
        &["--no-draw-fill"],
    ] {
        let args = [&["--multi-label", "a"][..], option, &["-n", "b"]].concat();
        let message = format!(
            "Option {} can't be used between --text and --newline",
            option[0]
        );
        assert_error(&args, &message);
    }
    // a drawing ends the text block, like an image
    label(&[
        "--multi-label",
        "a",
        "--draw-svg-path",
        "M0 0H9V9",
        "-n",
        "b",
    ]);
}
