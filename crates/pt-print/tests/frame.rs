// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests of `--frame`, `--no-frame` and `--frame-stroke` (M12.7, FR-OUT-09). The
//! lines themselves are tested in `pt-print-render`.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{CliRunner, Outcome};
use pt_print_render::Bitmap;
use pt_print_render::testing::assert_golden;

const HEART: &str = "M12 21C5 15 2 12 2 8A5 5 0 0 1 12 6A5 5 0 0 1 22 8C22 12 19 15 12 21Z";

fn png_with(runner: &CliRunner, width: &str, extra: &[&str]) -> (Outcome, Option<Bitmap>) {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("label.png");
    let mut args = vec!["--force-tape-width", width, "-w", out.to_str().unwrap()];
    args.extend_from_slice(extra);
    let outcome = runner.invoke(args);
    let label = std::fs::read(&out)
        .ok()
        .map(|bytes| Bitmap::from_png(&bytes).unwrap());
    (outcome, label)
}

#[track_caller]
fn label(extra: &[&str]) -> Bitmap {
    let (outcome, label) = png_with(&CliRunner::new(), "76", extra);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    label.unwrap()
}

#[track_caller]
fn assert_error(width: &str, extra: &[&str], message: &str) {
    let (outcome, label) = png_with(&CliRunner::new(), width, extra);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(outcome.stderr.contains(message), "{}", outcome.stderr);
    assert!(label.is_none());
}

/// Row `y` as `#` and `.`.
fn row(label: &Bitmap, y: u32) -> String {
    (0..label.width())
        .map(|x| if label.get(x, y) { '#' } else { '.' })
        .collect()
}

/// The rows of column `x` that are black.
fn rows(label: &Bitmap, x: u32) -> Vec<u32> {
    (0..label.height()).filter(|&y| label.get(x, y)).collect()
}

#[test]
fn fr_out_09_golden_images() {
    for style in [
        "square",
        "round",
        "double",
        "dashed",
        "lines",
        "thick-thin",
        "thin-thick",
        "thick-thin-round",
        "thin-thick-round",
    ] {
        let option = format!("--frame={style}");
        assert_golden(
            &format!("fr-out-09-{style}"),
            &label(&["--multi-label", &option, "Keller 3"]),
        );
    }
    assert_golden(
        "fr-out-09-symbols",
        &label(&[
            "--multi-label",
            "--draw-fill",
            "--draw-svg-path",
            HEART,
            "--frame=lines",
            "-p",
            "1",
            "Keller",
            "-p",
            "1",
            "--no-frame",
            "--draw-svg-path",
            HEART,
        ]),
    );
    assert_golden(
        "fr-out-09-invert",
        &label(&[
            "--multi-label",
            "--invert",
            "--frame=round",
            "Keller",
            "-Q",
            "pt-print",
        ]),
    );
    assert_golden(
        "fr-out-09-flag",
        &label(&[
            "--multi-label",
            "-F",
            "--fixed-length",
            "60",
            "--frame=round",
            "Port 1",
        ]),
    );
    assert_golden(
        "fr-out-09-round-high",
        &label(&["--multi-label", "-H", "--frame=round", "Keller 3"]),
    );
}

#[test]
fn fr_out_09_one_frame_up_to_no_frame() {
    // the frame adds 2 px and 4 px at both ends; without a value it is square
    let one = label(&["--multi-label", "--frame", "-p", "10px", "-p", "5px"]);
    assert_eq!(row(&one, 38), format!("##{}##", ".".repeat(23)));
    assert_eq!(rows(&one, 13), [0, 1, 74, 75]);
    assert_eq!(
        one,
        label(&["--multi-label", "--frame=square", "-p", "15px"])
    );
    // the next --frame starts a new one
    let two = label(&[
        "--multi-label",
        "--frame",
        "-p",
        "5px",
        "--frame",
        "-p",
        "5px",
    ]);
    let single = format!("##{}##", ".".repeat(13));
    assert_eq!(row(&two, 38), single.repeat(2));
    let part = label(&[
        "--multi-label",
        "-p",
        "3px",
        "--frame",
        "-p",
        "5px",
        "--no-frame",
        "-p",
        "4px",
    ]);
    assert_eq!(row(&part, 38), format!("...{single}...."));
    // the value only with `=`
    assert_eq!(
        label(&["--multi-label", "--frame", "round"]),
        label(&["--multi-label", "--frame", "-t", "round"])
    );
    // nothing to surround
    assert_eq!(
        label(&["--multi-label", "-p", "9px", "--frame"]),
        label(&["--multi-label", "-p", "9px"])
    );
}

#[test]
fn fr_out_09_configuration_and_sections() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "frame = \"double\"\n").unwrap();
    let configured = CliRunner::new().multi_label().config_path(&config);
    let image = |args: &[&str]| png_with(&configured, "76", args).1.unwrap();
    assert_eq!(
        image(&["A"]),
        label(&["--multi-label", "--frame=double", "A"])
    );
    assert_eq!(image(&["--no-frame", "A"]), label(&["--multi-label", "A"]));
    std::fs::write(&config, "frame = \"thin-thick-round\"\n").unwrap();
    assert_eq!(
        image(&["A"]),
        label(&["--multi-label", "--frame=thin-thick-round", "A"])
    );
    // every section of -C has a frame of its own
    let out = dir.path().join("out.png");
    let args = ["--force-tape-width", "76", "-w", out.to_str().unwrap()];
    let args = args.into_iter().chain(["--frame", "A", "-C", "B"]);
    assert_eq!(CliRunner::new().multi_label().invoke(args).code, 0);
    for (name, text) in [("out-1.png", "A"), ("out-2.png", "B")] {
        let section = std::fs::read(dir.path().join(name)).unwrap();
        assert_eq!(
            Bitmap::from_png(&section).unwrap(),
            label(&["--multi-label", "--frame", text])
        );
    }
    // `true` is `--frame`, `false` `--no-frame` (FR-CFG-05)
    std::fs::write(&config, "frame = true\n").unwrap();
    assert_eq!(image(&["A"]), label(&["--multi-label", "--frame", "A"]));
    std::fs::write(&config, "frame = false\n").unwrap();
    assert_eq!(image(&["A"]), label(&["--multi-label", "A"]));
    std::fs::write(&config, "frame = 1\n").unwrap();
    let (outcome, _) = png_with(&configured, "76", &["A"]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(outcome.stderr.contains("invalid value for 'frame'"));
}

/// `--show-config` shows `--no-frame` as `frame = false`, not the style of the file (FR-CFG-05).
#[test]
fn fr_cfg_05_show_config_no_frame() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "frame = \"double\"\n").unwrap();
    let outcome =
        CliRunner::new()
            .config_path(&config)
            .invoke(["--show-config", "--no-frame", "A"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome
            .stdout
            .ends_with("\nframe = false  # command line\n"),
        "{outcome:?}"
    );
    // after the first print command it does not count
    let outcome = CliRunner::new().config_path(&config).multi_label().invoke([
        "--show-config",
        "A",
        "--no-frame",
        "B",
    ]);
    assert!(
        outcome
            .stdout
            .contains("\nframe = \"double\"  # config file\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_out_09_stroke_and_vmargin() {
    // the values at the first print command of the frame count
    let frame = label(&[
        "--multi-label",
        "--frame",
        "--frame-stroke",
        "3px",
        "--vmargin",
        "14px:9px",
        "-p",
        "5px",
    ]);
    // 4 rows of each margin lie outside the printable area (Q-167)
    assert_eq!(rows(&frame, 0), (10..71).collect::<Vec<_>>());
    assert_eq!(rows(&frame, 9), [10, 11, 12, 68, 69, 70]);
    // the content ends 4 px before the lines, a larger margin wins
    let bar = |args: &[&str]| {
        let label = label(args);
        rows(&label, 6)
    };
    let expected = |first, last| {
        let mut rows = vec![0, 1];
        rows.extend(first..=last);
        rows.extend([74, 75]);
        rows
    };
    assert_eq!(bar(&["--frame", "--vline"]), expected(6, 69));
    // `-p` opens the frame before the margin
    let inner = label(&[
        "--multi-label",
        "--frame",
        "-p",
        "1px",
        "--vmargin",
        "24px",
        "--vline",
    ]);
    assert_eq!(rows(&inner, 7), expected(20, 55));
}

#[test]
fn fr_out_09_invert_is_white_on_black() {
    let inverted = label(&["--invert", "--frame", "-p", "9px"]);
    assert_eq!(inverted, label(&["--frame", "-p", "9px"]).inverted(76));
}

#[test]
fn fr_out_09_qr_code_keeps_its_quiet_zone() {
    // 21 modules of 3 px in 64 px, as the 4 px to the lines count for the quiet zone (Q-181);
    // 4 modules to the lines at the sides, with -p one
    let code = label(&["--frame", "-Q", "a"]);
    assert_eq!(code.width(), 2 * 6 + (21 + 8) * 3);
    let padded = label(&["--frame", "-p", "1px", "-Q", "a", "-p", "1px"]);
    assert_eq!(padded.width(), 2 * 6 + 2 + (21 + 2) * 3);
    // no lines before and after it
    assert_eq!(label(&["--frame=lines", "-Q", "a"]).width(), (21 + 2) * 3);
}

#[test]
fn fr_out_09_flag_label_has_two_frames() {
    let flag = ["-F", "--fixed-length", "300px", "--no-fold-marks", "Port"];
    let framed = label(&[&["--frame"][..], &flag].concat());
    // halves of 135 px, wrap area of 30 px
    assert_eq!(framed.width(), 300);
    assert_eq!(rows(&framed, 150), Vec::<u32>::new());
    for x in [0, 134, 165, 299] {
        assert_eq!(rows(&framed, x).len(), 76, "{x}");
    }
    // a flag is no part of the frame around the other jobs
    let mixed = label(&[&["--frame", "-p", "5px"][..], &flag].concat());
    assert_eq!(mixed.width(), 17 + 300);
}

#[test]
fn fr_out_09_errors() {
    assert_error(
        "76",
        &["--frame=Round", "A"],
        "invalid value for --frame: 'Round'",
    );
    assert_error("76", &["--frame=", "A"], "invalid value for --frame: ''");
    for stroke in ["0", "0px", "101px", "11", "x"] {
        let message = format!("invalid value for --frame-stroke: '{stroke}'");
        assert_error("76", &["--frame-stroke", stroke, "--frame", "A"], &message);
    }
    // a thick and a thin line take 8 px with the default thickness (Q-183)
    let message = "--frame-stroke of 2 px leaves no dot inside a frame of 24 px";
    assert_error("24", &["--frame=thick-thin", "A"], message);
    let message = "--frame-stroke of 8 px leaves no dot inside a frame of 24 px";
    assert_error("24", &["--frame-stroke", "8px", "--frame", "A"], message);
    assert_error(
        "24",
        &["-f", "--frame-stroke", "8px", "--frame", "A"],
        message,
    );
}
