// SPDX-License-Identifier: GPL-3.0-only
//! FR-PRN-10 (M9.12, Q-150): `--compensate-cut` sends the raster line twice that the PT-P710BT
//! loses when it stops to cut with auto cut; other models get a warning.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::PathBuf;

use common::{CliRunner, Outcome};
use pt_print_protocol::testing::{STATUS_REQUEST, annotated, fixtures};
use pt_print_render::Bitmap;
use pt_print_transport::mock::MockTransport;

/// Print height of the test image: 8 rows, so a column holds one byte of its number.
const ROWS: u32 = 8;

/// A label `width` long whose column x shows the bits of x % 251 + 1: neighbours always differ.
fn image(width: u32) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let path: PathBuf = dir.path().join("columns.png");
    let mut columns = Bitmap::new(width, ROWS);
    for y in 0..ROWS {
        for x in 0..width {
            columns.set(x, y, (x % 251 + 1) >> y & 1 == 1);
        }
    }
    std::fs::write(&path, columns.to_png().unwrap()).unwrap();
    let name = path.to_str().unwrap().to_owned();
    (dir, name)
}

fn printer(pages: usize) -> MockTransport {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    for _ in 0..pages {
        mock.respond(fixtures::phase_printing());
        mock.respond(fixtures::printing_completed());
        mock.respond(fixtures::phase_receiving());
    }
    mock
}

/// The raster lines of every page.
fn pages(mock: &MockTransport) -> Vec<Vec<String>> {
    let sent = annotated(mock);
    sent.split("1B 69 7A ")
        .skip(1)
        .map(|page| {
            page.lines()
                .filter(|line| line.starts_with("47 "))
                .map(|line| line.split("  ").next().unwrap().to_owned())
                .collect()
        })
        .collect()
}

fn print(model: &str, count: usize, args: &[&str]) -> (Outcome, Vec<Vec<String>>) {
    let mock = printer(count);
    let outcome = CliRunner::new()
        .usb(model, &mock)
        .invoke(args.iter().copied());
    assert_eq!(outcome.code, 0, "{outcome:?}");
    (outcome, pages(&mock))
}

/// `lines` with the lines of `doubled` sent twice.
fn doubled(lines: &[String], doubled: &[usize]) -> Vec<String> {
    let mut all = Vec::new();
    for (x, line) in lines.iter().enumerate() {
        all.push(line.clone());
        if doubled.contains(&x) {
            all.push(line.clone());
        }
    }
    all
}

/// Prints an image of `width` with `args` with and without the option; the pages of both.
fn both(width: u32, count: usize, args: &[&str]) -> (Vec<Vec<String>>, Vec<Vec<String>>) {
    let (_dir, file) = image(width);
    let args = [args, &["-i", &file]].concat();
    let (_, plain) = print("PT-P710BT", count, &args);
    let (outcome, sent) = print(
        "PT-P710BT",
        count,
        &[&["--compensate-cut"][..], &args].concat(),
    );
    assert!(!outcome.stdout.contains("--compensate-cut"), "{outcome:?}");
    assert_eq!(plain.len(), count);
    (plain, sent)
}

#[test]
fn fr_prn_10_default_margin() {
    let (plain, sent) = both(200, 1, &["--auto-cut"]);
    assert_eq!(plain[0].len(), 200);
    assert_ne!(plain[0][146], plain[0][147]);
    assert_eq!(sent[0], doubled(&plain[0], &[147]));
}

#[test]
fn fr_prn_10_margin_moves_the_place() {
    // Device test Z3: 5.5 mm = 39 dots.
    let (plain, sent) = both(200, 1, &["--auto-cut", "--margin", "5.5"]);
    assert_eq!(sent[0], doubled(&plain[0], &[122]));
    // ESC i d gets the smaller end; the rest is white lines of the page.
    let (plain, sent) = both(200, 1, &["--auto-cut", "--margin", "50px:39px"]);
    assert_eq!(plain[0].len(), 211);
    assert_eq!(sent[0], doubled(&plain[0], &[122]));
    // The place lies in the margin.
    let (plain, sent) = both(200, 1, &["--auto-cut", "--margin", "162px"]);
    assert_eq!(sent, plain);
}

#[test]
fn fr_prn_10_high_resolution() {
    // Device test Z12: line 153 of 1/180 inch, 306 and 307 of 1/360 inch.
    let (plain, sent) = both(200, 1, &["--auto-cut", "-H"]);
    assert_eq!(plain[0].len(), 400);
    assert_eq!(sent[0], doubled(&plain[0], &[306, 307]));
    let (plain, sent) = both(200, 1, &["--auto-cut", "-H", "--margin", "29px"]);
    assert_eq!(sent[0], doubled(&plain[0], &[291, 292]));
}

#[test]
fn fr_prn_10_every_page_with_auto_cut() {
    let (plain, sent) = both(200, 2, &["--copies", "2"]);
    for (plain, sent) in plain.iter().zip(&sent) {
        assert_eq!(*sent, doubled(plain, &[147]));
    }
    // Sections of -C: only the one that reaches the place.
    let (_dir, file) = image(200);
    let args = [
        "--multi-label",
        "--compensate-cut",
        "-p",
        "147px",
        "-C",
        "-i",
        &file,
    ];
    let (_, sent) = print("PT-P710BT", 2, &args);
    assert_eq!([sent[0].len(), sent[1].len()], [147, 201]);
    // A strip is one page (FR-OUT-05) and is compensated once.
    let (plain, sent) = both(100, 1, &["--auto-cut", "--copies", "2", "--cut-every", "0"]);
    assert_eq!(plain[0].len(), 228);
    assert_eq!(sent[0], doubled(&plain[0], &[147]));
}

#[test]
fn fr_prn_10_unchanged_without_auto_cut_and_for_short_labels() {
    let (plain, sent) = both(200, 1, &[]);
    assert_eq!(sent, plain);
    let (plain, sent) = both(200, 1, &["--copies", "2", "--cut-every", "0"]);
    assert_eq!(sent, plain);
    let (plain, sent) = both(147, 1, &["--auto-cut"]);
    assert_eq!(sent, plain);
    let (plain, sent) = both(148, 1, &["--auto-cut"]);
    assert_eq!(sent[0], doubled(&plain[0], &[147]));
}

#[test]
fn fr_prn_10_not_beyond_the_maximum_length() {
    // FR-PRN-06: 7086 px.
    for (width, length) in [(7085, 7086), (7086, 7086)] {
        let (_, sent) = both(width, 1, &["--auto-cut"]);
        assert_eq!(sent[0].len(), length);
    }
}

#[test]
fn fr_prn_10_label_length_without_the_added_line() {
    let (_dir, file) = image(200);
    let (outcome, _) = print(
        "PT-P710BT",
        1,
        &["--auto-cut", "--compensate-cut", "-i", &file],
    );
    assert!(outcome.stdout.contains("(200 px)"), "{outcome:?}");
    assert!(
        outcome.stdout.contains("image size (201px x 8px)"),
        "{outcome:?}"
    );
}

#[test]
fn fr_prn_10_warning_for_other_models() {
    let (_dir, file) = image(200);
    for (model, count) in [("PT-P750W", 1), ("PT-P700", 0)] {
        let args = ["--auto-cut", "--compensate-cut", "-i", &file];
        let (outcome, sent) = print(model, count, &args);
        assert!(
            outcome.stdout.starts_with(&format!(
                "--compensate-cut is not supported for {model}, ignored\n"
            )),
            "{outcome:?}"
        );
        assert_eq!(sent.concat().len(), if count == 1 { 200 } else { 0 });
        let (outcome, _) = print(model, count, &[&["-q"][..], &args].concat());
        assert_eq!(outcome.stdout, "");
    }
}

#[test]
fn v10_compensate_cut_not_with_lp() {
    CliRunner::new()
        .invoke(["-L", "--compensate-cut", "-t", "x"])
        .assert_einval("Option --compensate-cut can't be used with --lp");
}

#[test]
fn fr_cfg_02_compensate_cut_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "compensate-cut = true\nauto-cut = true\n").unwrap();
    let (_dir, file) = image(200);
    let length = |args: &[&str]| {
        let mock = printer(1);
        let outcome = CliRunner::new()
            .config_path(&path)
            .usb("PT-P710BT", &mock)
            .invoke(args.iter().copied().chain(["-i", &file]));
        assert_eq!(outcome.code, 0, "{outcome:?}");
        pages(&mock)[0].len()
    };
    assert_eq!(length(&[]), 201);
    assert_eq!(length(&["--no-compensate-cut"]), 200);
    assert_eq!(length(&["--no-auto-cut"]), 200);
    // No effect with -L (FR-CFG-04).
    let runner = CliRunner::new().config_path(&path);
    assert_eq!(runner.invoke(["-L", "-t", "x"]).code, 0);
    assert_eq!(runner.spooler().jobs().len(), 1);
}
