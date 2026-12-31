// SPDX-License-Identifier: GPL-3.0-only
//! `--below`, `--row-gap`: elements below each other (FR-OUT-11, M17.2, Q-257, Q-258, Q-260).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::unwrap_used)]

mod common;

use std::io::Write;

use common::CliRunner;
use pt_print_render::Bitmap;
use pt_print_render::testing::assert_golden;

const ICON: &str = "M0 0H60V40H0Z M10 10H50V30H10Z";

/// Writes a label for 12 mm tape (76 rows) and returns the outcome and the file, if any.
fn write(runner: &CliRunner, args: &[&str]) -> (common::Outcome, Option<Bitmap>) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("label.png");
    let fixed = ["--tape-width", "12", "-w", file.to_str().unwrap()];
    let outcome = runner.invoke(fixed.iter().chain(args).copied());
    let label = std::fs::read(&file)
        .ok()
        .map(|bytes| Bitmap::from_png(&bytes).unwrap());
    (outcome, label)
}

fn label_with(runner: &CliRunner, args: &[&str]) -> Bitmap {
    let (outcome, label) = write(runner, args);
    assert_eq!(outcome.code, 0, "{args:?}: {}", outcome.stderr);
    label.unwrap()
}

fn label(args: &[&str]) -> Bitmap {
    label_with(&CliRunner::new(), args)
}

fn assert_error(runner: &CliRunner, args: &[&str], message: &str) {
    let (outcome, label) = write(runner, args);
    assert_eq!(outcome.code, 1, "{args:?}");
    assert!(
        outcome.stderr.contains(message),
        "{args:?}: {}",
        outcome.stderr
    );
    assert_eq!(label, None, "{args:?}");
}

/// The black bars in column `x`: the first row of each and the one after its last.
fn bars(label: &Bitmap, x: u32) -> Vec<(u32, u32)> {
    let mut bars: Vec<(u32, u32)> = Vec::new();
    for y in (0..label.height()).filter(|&y| label.get(x, y)) {
        match bars.last_mut() {
            Some((_, end)) if *end == y => *end = y + 1,
            _ => bars.push((y, y + 1)),
        }
    }
    bars
}

/// The columns with black dots in row `y`, `#` for black.
fn row(label: &Bitmap, y: u32) -> String {
    let dot = |x| if label.get(x, y) { '#' } else { '.' };
    (0..label.width()).map(dot).collect()
}

#[test]
fn fr_out_11_heights_of_the_rows() {
    let rows = |args: &[&str]| bars(&label(args), 0);
    assert_eq!(
        rows(&["--vline", "--below", "--vline"]),
        [(0, 37), (39, 76)]
    );
    assert_eq!(
        rows(&["--vline", "--below=20px", "--vline"]),
        [(0, 54), (56, 76)]
    );
    assert_eq!(
        rows(&["--vline", "--below=4", "--vline"]),
        [(0, 46), (48, 76)]
    );
    assert_eq!(
        rows(&["--vline", "--below=30%", "--vline"]),
        [(0, 52), (54, 76)]
    );
    let three = ["--vline", "--below", "--vline", "--below", "--vline"];
    assert_eq!(rows(&three), [(0, 24), (26, 50), (52, 76)]);
    // print commands after it stand beside it
    let beside = label(&["--vline", "--below", "--vline", "--vline"]);
    assert_eq!(bars(&beside, 1), [(0, 76)]);
}

#[test]
fn fr_out_11_row_gap() {
    let bar = ["--vline", "--below", "--vline"];
    let rows = |args: &[&str]| bars(&label(&[args, &bar].concat()), 0);
    assert_eq!(rows(&["--row-gap", "10px"]), [(0, 33), (43, 76)]);
    assert_eq!(rows(&["--row-gap", "0"]), [(0, 76)]);
    assert_eq!(rows(&["--row-gap", "1"]), [(0, 35), (42, 76)]);
    // the configuration key, no error without --below
    let mut config = tempfile::NamedTempFile::new().unwrap();
    writeln!(config, "row-gap = \"10px\"").unwrap();
    let runner = CliRunner::new().config_path(config.path());
    assert_eq!(bars(&label_with(&runner, &bar), 0), [(0, 33), (43, 76)]);
    assert_eq!(label_with(&runner, &["A"]), label(&["A"]));
    // the one in effect at the lower print command
    let runner = CliRunner::new().multi_label();
    let args = [
        "--row-gap",
        "4px",
        "--vline",
        "--below",
        "--vline",
        "--below",
        "--row-gap",
        "0",
        "--vline=1px",
    ];
    assert_eq!(bars(&label_with(&runner, &args), 0), [(0, 24), (28, 76)]);
}

#[test]
fn fr_out_11_value_only_with_equals() {
    let text = label(&["--vline", "--below", "4"]);
    assert_eq!(text, label(&["--vline", "--below", "-t", "4"]));
    for value in ["", "0", "100.1", "0%", "100%", "1418px", "x", "auto"] {
        let message = format!("invalid value for --below: '{value}'");
        let option = format!("--below={value}");
        assert_error(&CliRunner::new(), &["A", &option, "B"], &message);
    }
    for value in ["20.01", "301px", "-1", "auto"] {
        let message = format!("invalid value for --row-gap: '{value}'");
        let option = format!("--row-gap={value}");
        assert_error(&CliRunner::new(), &[&option, "A", "--below", "B"], &message);
    }
}

#[test]
fn fr_out_11_align_places_the_shorter_rows() {
    let args = ["--vline=6px", "--below", "--vline=2px"];
    let lower = |align: &[&str]| row(&label(&[align, &args].concat()), 60);
    assert_eq!(lower(&[]), "..##..");
    assert_eq!(lower(&["-a", "center"]), "..##..");
    assert_eq!(lower(&["-a", "left"]), "##....");
    assert_eq!(lower(&["-a", "right"]), "....##");
}

#[test]
fn fr_out_11_text_follows_the_height_of_its_row() {
    // the same text as between margins of the same size
    let runner = CliRunner::new().multi_label();
    let row = label(&["-p", "1px", "--overlay", "Ag"]);
    assert_eq!(row, label(&["Ag"]));
    let between = label_with(&runner, &["--vmargin", "60px:0", "Ag"]);
    let stack = label(&["--vline", "--below=20px", "Ag"]);
    // 84 dots of tape: 60 px of margin are 56 of the printed rows
    assert_eq!(stack.width(), between.width());
    for (x, y) in (0..stack.width()).flat_map(|x| (56..76).map(move |y| (x, y))) {
        assert_eq!(stack.get(x, y), between.get(x, y), "{x} {y}");
    }
    // --multi-label is not needed, and -n after --below starts a text
    let newline = label(&["-t", "A", "--below", "-n", "B"]);
    assert_eq!(newline, label(&["A", "--below", "B"]));
}

#[test]
fn fr_out_11_vmargin_frame_and_invert() {
    let stack = ["--vline=9px", "--below", "--vline=9px"];
    let with = |options: &[&str]| label(&[options, &stack].concat());
    // 14 px from the edge of the tape, 4 of them not printed
    assert_eq!(bars(&with(&["--vmargin", "14px"]), 4), [(10, 37), (39, 66)]);
    // the frame is as high as the whole stack: 2 px of line, 4 px of space
    let framed = with(&["--frame"]);
    assert_eq!(bars(&framed, 10), [(0, 2), (6, 37), (39, 70), (74, 76)]);
    assert_eq!(bars(&framed, 0), [(0, 76)]);
    let white = with(&["--invert"]);
    assert_eq!(bars(&white, 4), [(37, 39)]);
    // the values of the first row count, a change applies after the stack
    let runner = CliRunner::new().multi_label();
    let args = [
        "--vline",
        "--below",
        "--vmargin",
        "24px",
        "--invert",
        "--vline",
        "--vline",
    ];
    let changed = label_with(&runner, &args);
    assert_eq!(bars(&changed, 0), [(0, 37), (39, 76)]);
    assert_eq!(bars(&changed, 1), [(0, 20), (56, 76)]);
}

#[test]
fn fr_out_11_full_width_line_beyond_the_edge_only_outside() {
    // `-w` shows the tape without the overlap: the rows fill it up to its edges
    let args = ["--full-width", "--vline", "--below", "--vline"];
    assert_eq!(bars(&label(&args), 0), [(0, 41), (43, 84)]);
}

/// A PNG `width` × `height`, all black.
fn image(dir: &std::path::Path, width: u32, height: u32) -> String {
    let mut image = Bitmap::new(width, height);
    image.fill(0_u32, 0_u32, width, height);
    let path = dir.join(format!("{height}.png"));
    std::fs::write(&path, image.to_png().unwrap()).unwrap();
    path.to_str().unwrap().to_owned()
}

#[test]
fn fr_out_11_images() {
    let dir = tempfile::tempdir().unwrap();
    // lower than its row: centered, an odd dot at the bottom; outside of a stack at the top
    let low = image(dir.path(), 5, 10);
    let stack = label(&["-i", &low, "--below", "-i", &low]);
    assert_eq!(bars(&stack, 0), [(13, 23), (52, 62)]);
    assert_eq!(bars(&label(&["-i", &low]), 0), [(0, 10)]);
    // higher than its row
    let high = image(dir.path(), 5, 50);
    let message = format!("image '{high}' is higher than its row: 50 px, row 37 px");
    let args = ["-i", &high, "--below", "--vline"];
    assert_error(&CliRunner::new(), &args, &message);
    let (outcome, clipped) = write(&CliRunner::new(), &[&["-f"], &args[..]].concat());
    assert!(
        outcome
            .stdout
            .contains(&format!("warning: {message}, clipped"))
    );
    assert_eq!(bars(&clipped.unwrap(), 0), [(0, 37)]);
    // -I follows the row
    let scaled = label(&["-I", &high, "--below", "--vline"]);
    assert_eq!(bars(&scaled, 0), [(0, 37)]);
}

#[test]
fn fr_qr_01_only_the_gap_counts_towards_the_next_row() {
    // 21 modules: 2 px each need 42 rows and 2 white ones towards the text
    let code = |heights: &[&str]| {
        let args = [&["-Q", "1"], heights, &["--vline"]].concat();
        let label = label(&args);
        // the finder pattern in the first column of the code
        let column = (0..label.width()).find(|&x| {
            let bars = bars(&label, x);
            bars.first().is_some_and(|bar| bar.1 < 40)
        });
        bars(&label, column.unwrap())[0]
    };
    // row of 42 px, gap of 2: the edge of the tape is the quiet zone above
    assert_eq!(code(&["--below=32px"]), (0, 14));
    // without a gap the code has to be smaller: 1 px, an error
    let args = ["--row-gap", "0", "-Q", "1", "--below=34px", "--vline"];
    let message = "QR code modules are only 1 px";
    assert_error(&CliRunner::new(), &args, message);
    // free space within the row counts
    let args = ["--row-gap", "0", "-Q", "1", "--below=30px", "--vline"];
    label(&args);
}

#[test]
fn fr_out_11_no_dot_for_a_row() {
    let message = "--below leaves no dot for row 1 of 2 on a height of 76 px";
    for args in [
        &["A", "--below=74px", "B"][..],
        &["-f", "A", "--below=100", "B"],
        &["--row-gap", "20", "A", "--below", "B"],
    ] {
        assert_error(&CliRunner::new(), args, message);
    }
}

#[test]
fn v59_nothing_before() {
    let (one, several) = (CliRunner::new(), CliRunner::new().multi_label());
    let before = "Option --below requires a print command before it on the same label";
    assert_error(&one, &["--below", "A"], before);
    assert_error(&several, &["A", "-C", "--below", "B"], before);
}

#[test]
fn v60_nothing_after() {
    let (one, several) = (CliRunner::new(), CliRunner::new().multi_label());
    let after = "Option --below requires a print command after it on the same label";
    assert_error(&one, &["A", "--below"], after);
    assert_error(&one, &["A", "--below", "--below", "B"], after);
    assert_error(&one, &["A", "--below", "--overlay", "B"], after);
    assert_error(&several, &["A", "--below", "-C", "B"], after);
}

#[test]
fn v61_not_with_overlay_in_the_same_element() {
    let message = "Options --below and --overlay can't be used in the same element";
    for args in [
        ["A", "--below", "B", "--overlay", "C"],
        ["A", "--overlay", "B", "--below", "C"],
    ] {
        assert_error(&CliRunner::new(), &args, message);
    }
    // side by side is fine
    label(&["A", "--below", "B", "C", "--overlay", "D"]);
}

#[test]
fn v62_not_as_a_row() {
    let flag = ["-F", "--fixed-length", "20", "A", "--below", "--vline"];
    let message = |option: &str| format!("Option --below can't be used with --{option}");
    assert_error(&CliRunner::new(), &flag, &message("flag"));
    for args in [["A", "--below", "-c"], ["-c", "--below", "A"]] {
        assert_error(&CliRunner::new(), &args, &message("cutmark"));
    }
    assert_error(
        &CliRunner::new(),
        &["-p", "1", "--below", "A"],
        &message("pad"),
    );
    // beside the stack they are fine
    label(&["-c", "-p", "1", "A", "--below", "B", "-p", "1", "-c"]);
}

#[test]
fn v63_row_gap_without_below() {
    let message = "Option --row-gap can only be used with --below";
    assert_error(&CliRunner::new(), &["--row-gap", "1", "A"], message);
}

#[test]
fn fr_out_11_golden() {
    let icon = ["--draw-svg-path", ICON, "--below", "WLAN"];
    assert_golden("fr-out-11-text-below-drawing", &label(&icon));
    let framed = [
        "--frame=round",
        "--invert",
        "--draw-svg-path",
        ICON,
        "--below=30%",
        "Guest",
        "-p",
        "1",
        "12 V",
    ];
    assert_golden("fr-out-11-frame-invert", &label(&framed));
}
