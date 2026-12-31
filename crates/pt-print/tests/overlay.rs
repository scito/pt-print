// SPDX-License-Identifier: GPL-3.0-only
//! `--overlay`: elements on top of each other (FR-OUT-10, M13.6, Q-196, Q-197).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::unwrap_used)]

mod common;

use std::io::Write;

use common::CliRunner;
use pt_print_render::Bitmap;
use pt_print_render::testing::assert_golden;

/// Writes a label for 12 mm tape and returns the outcome and the file, if any.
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

/// The different numbers of black dots in the rows, from the top.
fn black_rows(label: &Bitmap) -> Vec<usize> {
    let black = |y| (0..label.width()).filter(|&x| label.get(x, y)).count();
    let mut rows: Vec<usize> = (0..label.height()).map(black).collect();
    rows.dedup();
    rows
}

/// The middle row, `#` for black.
fn row(label: &Bitmap) -> String {
    (0..label.width())
        .map(|x| if label.get(x, 40) { '#' } else { '.' })
        .collect()
}

#[test]
fn fr_out_10_centered_on_the_longest_element() {
    let over = |args: &[&str]| row(&label(args));
    // the shorter one is centered, an odd dot is at the end
    assert_eq!(over(&["-p", "6px", "--overlay", "--vline=2px"]), "..##..");
    assert_eq!(over(&["-p", "5px", "--overlay", "--vline=2px"]), ".##..");
    // also if it is the lower one; the next element follows after the longest one
    let args = ["--vline=2px", "--overlay", "-p", "6px", "--vline"];
    assert_eq!(over(&args), "..##..#");
    // several in a row, each one centered on all of them
    let args = [
        "--vline=8px",
        "--overlay=white",
        "--vline=6px",
        "--overlay",
        "--vline=2px",
    ];
    assert_eq!(over(&args), "#..##..#");
    // only the next print command
    let args = ["-p", "3px", "--overlay", "--vline", "--vline"];
    assert_eq!(over(&args), ".#.#");
}

#[test]
fn fr_out_10_centered_on_the_longest_of_several() {
    // not on the second one, which is shorter than the third
    let first = ["--vline=3px", "--overlay", "-p", "6px"];
    let args = [&first[..], &["--overlay", "-p", "9px"]].concat();
    assert_eq!(row(&label(&args)), "...###...");
}

#[test]
fn fr_out_10_q_259_align_places_the_shorter_ones() {
    let over = |args: &[&str]| row(&label(args));
    let on_top = ["-p", "6px", "--overlay", "--vline=2px"];
    let below = ["--vline=2px", "--overlay", "-p", "6px"];
    for (align, expected) in [
        ("left", "##...."),
        ("center", "..##.."),
        ("right", "....##"),
    ] {
        for element in [&on_top, &below] {
            assert_eq!(over(&[&["-a", align], &element[..]].concat()), expected);
        }
    }
    // the configuration key counts as -a
    let mut config = tempfile::NamedTempFile::new().unwrap();
    writeln!(config, "align = \"right\"").unwrap();
    let runner = CliRunner::new().config_path(config.path());
    assert_eq!(row(&label_with(&runner, &on_top)), "....##");
    // each print command with the -a in effect
    let runner = CliRunner::new().multi_label();
    let ends = [
        &["-a", "left"],
        &on_top[..],
        &["-a", "right", "--overlay", "--vline=1px"],
    ];
    assert_eq!(row(&label_with(&runner, &ends.concat())), "##...#");
    // --mirror turns the whole label
    let mirrored = [&["-a", "left", "--mirror"], &on_top[..]].concat();
    assert_eq!(over(&mirrored), "....##");
}

#[test]
fn fr_out_10_q_259_text_from_right_to_left_is_centered_without_align() {
    let element = ["--direction", "rtl", "-p", "300px", "--overlay", "12"];
    let centered = label(&[&["-a", "center"], &element[..]].concat());
    assert_eq!(label(&element), centered);
    let right = label(&[&["-a", "right"], &element[..]].concat());
    assert_ne!(right, centered);
}

#[test]
fn fr_out_10_black_dots_are_united_or_cut_out() {
    let args = |overlay: &'static str| ["-t", "AB", overlay, "--draw-svg-path", "M0 0L40 20"];
    let (text, line) = (label(&["-t", "AB"]), label(&args("--overlay")[3..]));
    let (black, white) = (label(&args("--overlay")), label(&args("--overlay=white")));
    let width = text.width().max(line.width());
    let at = |image: &Bitmap, x: u32, y: u32| {
        x.checked_sub((width - image.width()) / 2)
            .is_some_and(|x| image.get(x, y))
    };
    assert_eq!((black.width(), white.width()), (width, width));
    for (x, y) in (0..width).flat_map(|x| (0..black.height()).map(move |y| (x, y))) {
        let (below, above) = (at(&text, x, y), at(&line, x, y));
        assert_eq!(black.get(x, y), below || above, "{x} {y}");
        assert_eq!(white.get(x, y), below && !above, "{x} {y}");
    }
    // black is the value of the option without one; words can be shortened
    assert_eq!(label(&args("--overlay=black")), black);
    assert_eq!(label(&args("--overlay=w")), white);
}

#[test]
fn fr_out_10_value_only_with_equals() {
    // the word after the option stays a text
    let text = label(&["-p", "1px", "--overlay", "white"]);
    assert_eq!(text, label(&["-p", "1px", "--overlay", "-t", "white"]));
    let (outcome, _) = write(&CliRunner::new(), &["A", "--overlay=red", "B"]);
    assert_eq!(outcome.code, 1);
    let message = "invalid value for --overlay: 'red'";
    assert!(outcome.stderr.contains(message), "{}", outcome.stderr);
}

#[test]
fn fr_out_10_invert_applies_to_the_whole_element() {
    let row = |args: &[&str]| row(&label(args));
    let args = ["--vline=4px", "--overlay=white", "--vline=2px"];
    assert_eq!(row(&args), "#..#");
    assert_eq!(row(&[&["--invert"], &args[..]].concat()), ".##.");
    // QR codes and cut marks too, which are not inverted on their own
    for alone in [&["-Q", "x"][..], &["-c"]] {
        let element = [alone, &["--overlay", "-p", "1px"]].concat();
        let (black, white) = (
            label(&element),
            label(&[&["--invert"], &element[..]].concat()),
        );
        assert_eq!(black.width(), white.width());
        assert_eq!(white, black.inverted(black.height()));
        let inverted = label(&[&["--invert"], alone].concat());
        assert_eq!(inverted, label(alone));
    }
}

#[test]
fn fr_out_10_settings_inside_an_element() {
    let runner = CliRunner::new().multi_label();
    let row = |args: &[&str]| row(&label_with(&runner, args));
    // --invert and --frame of the lowest print command count, a change applies after the element
    let args = [
        "--vline=4px",
        "--invert",
        "--overlay=white",
        "--vline=2px",
        "-p",
        "2px",
    ];
    assert_eq!(row(&args), "#..###");
    let args = [
        "--frame",
        "-p",
        "4px",
        "--overlay",
        "--no-frame",
        "--vline=2px",
        "-p",
        "3px",
    ];
    let inside = ["--frame", "-p", "4px", "--overlay", "--vline=2px"];
    assert_eq!(row(&args), format!("{}...", row(&inside)));
}

#[test]
fn fr_out_10_frame_and_vmargin() {
    // one element inside the frame
    let single = label(&["--frame", "--vline=6px"]);
    let both = label(&["--frame", "--vline=6px", "--overlay", "--vline=2px"]);
    assert_eq!(single, both);
    // the height without an overlay: the same font size and place
    let text = label(&["--vmargin", "10px", "Ag"]);
    let over = label(&["--vmargin", "10px", "-p", "1px", "--overlay", "Ag"]);
    assert_eq!(text, over);
}

#[test]
fn fr_out_10_qr_code_like_any_other_element() {
    // no white area around the code
    let code = label(&["-Q", "x"]);
    let on_bar = label(&["--vline=100px", "--overlay=white", "-Q", "x"]);
    let start = (100 - code.width()) / 2;
    for (x, y) in (0..100).flat_map(|x| (0..code.height()).map(move |y| (x, y))) {
        let module = x >= start && code.get(x - start, y);
        assert_eq!(on_bar.get(x, y), !module, "{x} {y}");
    }
    // the quiet zone to a neighbour is on both sides, so that the logo stays in the middle
    let dot = ["--overlay=white", "--vline=3px"];
    let logo = label(&[&["-Q", "x"], &dot[..]].concat());
    let with_text = label(&[&["-Q", "x"], &dot[..], &["--vline"]].concat());
    let quiet = (with_text.width() - 1 - logo.width()) / 2;
    assert!(quiet > 0);
    for (x, y) in (0..logo.width()).flat_map(|x| (0..logo.height()).map(move |y| (x, y))) {
        assert_eq!(logo.get(x, y), with_text.get(x + quiet, y), "{x} {y}");
    }
}

#[test]
fn fr_out_10_newline_starts_a_text_on_top() {
    let newline = label(&["-t", "AAAA", "--overlay", "-n", "B"]);
    assert_eq!(newline, label(&["-t", "AAAA", "--overlay", "-t", "B"]));
    let continued = label(&["-p", "1px", "--overlay", "-t", "A", "-n", "B"]);
    assert_eq!(continued, label(&["-t", "A", "-n", "B"]));
}

#[test]
fn fr_out_10_full_width_line_on_top() {
    // the line goes on beyond the edges of the printable area, on black in white
    let args = ["--full-width", "-p", "6px", "--overlay", "--vline=2px"];
    let line = label(&args);
    assert_eq!(black_rows(&line), [2]);
    let bar = [
        "--full-width",
        "--vline=6px",
        "--overlay=white",
        "--vline=2px",
    ];
    let bar = label(&bar);
    assert_eq!(black_rows(&bar), [4]);
}

#[test]
fn v46_nothing_below() {
    let message = "Option --overlay requires a print command before it on the same label";
    assert_error(&CliRunner::new(), &["--overlay", "A"], message);
    assert_error(&CliRunner::new(), &["--invert", "--overlay", "A"], message);
    assert_error(&CliRunner::new(), &["--overlay"], message);
    let runner = CliRunner::new().multi_label();
    assert_error(&runner, &["A", "-C", "--overlay", "B"], message);
}

#[test]
fn v47_nothing_on_top() {
    let message = "Option --overlay requires a print command after it on the same label";
    assert_error(&CliRunner::new(), &["A", "--overlay"], message);
    assert_error(&CliRunner::new(), &["A", "--overlay", "-a", "r"], message);
    assert_error(
        &CliRunner::new(),
        &["A", "--overlay", "--overlay", "B"],
        message,
    );
    let runner = CliRunner::new().multi_label();
    assert_error(&runner, &["A", "--overlay", "-C", "B"], message);
}

#[test]
fn v48_flag_label() {
    let message = "Option --overlay can't be used with --flag";
    let flag = ["-F", "--fixed-length", "20"];
    for args in [["A", "--overlay", "-c"], ["-c", "--overlay", "A"]] {
        assert_error(&CliRunner::new(), &[&flag[..], &args].concat(), message);
    }
    // a flag next to it is fine
    let runner = CliRunner::new().multi_label();
    let args = [
        "-c",
        "--overlay",
        "-p",
        "1",
        "-F",
        "--fixed-length",
        "20",
        "A",
    ];
    label_with(&runner, &args);
}

#[test]
fn fr_out_10_golden() {
    let burst = "M10 0H50L60 10L50 20H10L0 10Z";
    let sign = [
        "--draw-svg-path",
        burst,
        "--overlay",
        "--font-size",
        "24",
        "OFF",
    ];
    assert_golden("fr-out-10-text-on-drawing", &label(&sign));
    let cut_out = ["--draw-fill", "--draw-svg-path", burst];
    let cut_out = [
        &cut_out[..],
        &["--overlay=white", "--font-size", "24", "OFF"],
    ]
    .concat();
    assert_golden("fr-out-10-text-cut-out", &label(&cut_out));
    let framed = [&["--frame=round", "--invert"], &cut_out[..], &["12 V"]].concat();
    assert_golden("fr-out-10-frame-invert", &label(&framed));
}
