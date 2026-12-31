// SPDX-License-Identifier: GPL-3.0-only
//! FR-PRN-07 (M9.8, Q-111, Q-122): `--high-resolution` prints twice the raster lines with
//! `ESC i K` bit 6; the label keeps its length. Models without high resolution and models that
//! need laminated tape get a warning.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{CliRunner, Outcome};
use pt_print_protocol::testing::{STATUS_REQUEST, StatusBuilder, annotated, fixtures};
use pt_print_transport::mock::MockTransport;

fn printer(media_type: u8) -> MockTransport {
    let mock = MockTransport::new();
    mock.respond_after(
        STATUS_REQUEST,
        StatusBuilder::ready()
            .media_width_mm(12)
            .media_type(media_type)
            .build(),
    );
    mock
}

fn page_completes(mock: &MockTransport) {
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
}

/// Prints `args` on `model` with laminated tape; the outcome and the annotated byte stream.
fn print(model: &str, args: &[&str]) -> (Outcome, String) {
    let mock = printer(0x01);
    page_completes(&mock);
    let outcome = CliRunner::new()
        .usb(model, &mock)
        .invoke(args.iter().copied());
    assert_eq!(outcome.code, 0, "{outcome:?}");
    (outcome, annotated(&mock))
}

fn lines<'a>(sent: &'a str, command: &str) -> Vec<&'a str> {
    sent.lines().filter(|line| line.contains(command)).collect()
}

#[test]
fn fr_prn_07_same_length_twice_the_raster_lines() {
    let (normal, normal_sent) = print("PT-P710BT", &["-p", "10mm"]);
    let (high, high_sent) = print("PT-P710BT", &["--high-resolution", "-p", "10mm"]);
    // 10 mm: 71 px at 180 dpi, 142 px at 360 dpi; the length in mm stays.
    assert!(
        normal.stdout.contains("label length: 10.0 mm (71 px)\n"),
        "{normal:?}"
    );
    assert!(
        high.stdout.contains("label length: 10.0 mm (142 px)\n"),
        "{high:?}"
    );
    assert!(
        high.stdout.contains("image size (142px x 76px)\n"),
        "{high:?}"
    );
    assert!(
        matches!(lines(&normal_sent, "ESC i K")[..], [line] if line.starts_with("1B 69 4B 08 ")),
        "{normal_sent}"
    );
    // Without --margin the printer keeps its margin of 1 mm (Q-255 (2)).
    assert_eq!(lines(&high_sent, "ESC i d"), Vec::<&str>::new());
    assert_eq!(
        lines(&high_sent, "ESC i K"),
        [
            "1B 69 4B 48   ESC i K  advanced mode 48: half cut off, no chain on, high resolution on   (Ref. 4 \"ESC i K\")"
        ]
    );
    assert!(high_sent.contains("142 raster lines"), "{high_sent}");
    assert_eq!(lines(&high_sent, "raster line,").len(), 142);
}

#[test]
fn fr_prn_07_hires_is_an_alias() {
    let (_, long) = print("PT-P710BT", &["--high-resolution", "-t", "Hallo"]);
    let (_, alias) = print("PT-P710BT", &["--hires", "-t", "Hallo"]);
    assert_eq!(long, alias);
}

#[test]
fn fr_prn_07_chain_bit() {
    let (_, sent) = print("PT-P710BT", &["--hires", "--chain", "-p", "2px"]);
    assert!(sent.contains("1B 69 4B 40 "), "{sent}");
    // E20, Q-255: the last page ends with 1A, as every job.
    assert!(lines(&sent, "(Ref. 4 \"FF\")").is_empty(), "{sent}");
    assert_eq!(lines(&sent, "(Ref. 4 \"Control-Z\")").len(), 1, "{sent}");
}

#[test]
fn fr_prn_07_margin_counts_at_360_dpi() {
    // ESC i d counts dots at 360 dpi (device test H2): 2 mm = 28 dots, 127 mm = 1800 dots.
    for (margin, dots) in [
        ("2", "1C 00"),
        ("28px", "1C 00"),
        ("127", "08 07"),
        ("1800px", "08 07"),
    ] {
        let (_, sent) = print("PT-P710BT", &["--hires", "--margin", margin, "-p", "2px"]);
        assert!(
            sent.contains(&format!("1B 69 64 {dots} ")),
            "{margin}: {sent}"
        );
    }
}

#[test]
fn v21_margin_px_range_doubles() {
    let message = "Option --margin must be between 2 and 127 mm or 28 and 1800 px";
    for margin in ["27px", "1801px"] {
        CliRunner::new()
            .invoke(["--hires", "--margin", margin, "-t", "x"])
            .assert_einval(message);
    }
    // Without --high-resolution 1800 px is out of range as before.
    CliRunner::new()
        .invoke(["--margin", "1800px", "-t", "x"])
        .assert_einval("Option --margin must be between 2 and 127 mm or 14 and 900 px");
}

#[test]
fn fr_prn_07_minimum_length_at_360_dpi() {
    // 24.5 mm at 360 dpi = 347 dots, minus 2 × 14 dots of the printer default (assumption).
    let (outcome, _) = print("PT-P710BT", &["--hires", "-p", "2px"]);
    assert!(
        outcome
            .stdout
            .contains("note: label is shorter than the minimum of 22.5 mm (319 px)"),
        "{outcome:?}"
    );
}

#[test]
fn fr_prn_07_warning_without_high_resolution() {
    let (outcome, sent) = print("PT-P700", &["--hires", "-p", "10mm"]);
    assert!(
        outcome
            .stdout
            .starts_with("--high-resolution is not supported for PT-P700, ignored\n"),
        "{outcome:?}"
    );
    assert!(outcome.stdout.contains("(71 px)"), "{outcome:?}");
    assert!(!sent.contains("ESC i K"), "{sent}");
}

#[test]
fn fr_prn_07_laminated_tape_only() {
    // PT-E560BT (Ref-E5): high resolution on laminated tape only, ESC i z media type 09.
    let (outcome, sent) = print("PT-E560BT", &["--hires", "-p", "2px"]);
    assert!(!outcome.stdout.contains("--high-resolution"), "{outcome:?}");
    assert!(sent.contains("1B 69 7A 00 09 0C"), "{sent}");
    assert!(sent.contains("1B 69 4B 48 "), "{sent}");

    let mock = printer(0x03);
    let outcome = CliRunner::new()
        .usb("PT-E560BT", &mock)
        .invoke(["--hires", "-p", "2px"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome
            .stdout
            .starts_with("--high-resolution needs laminated tape on PT-E560BT, ignored\n"),
        "{outcome:?}"
    );
    let sent = annotated(&mock);
    assert!(
        !sent.contains("ESC i K") && sent.contains("1B 69 7A 00 00 0C"),
        "{sent}"
    );
}

#[test]
fn fr_cli_12_quiet_suppresses_the_warning() {
    let (outcome, _) = print("PT-P700", &["-q", "--hires", "-p", "2px"]);
    assert_eq!(outcome.stdout, "");
}

/// The `pHYs` chunk of a PNG: pixels per metre in x and y.
fn phys(png: &[u8]) -> (u32, u32) {
    let at = png
        .windows(4)
        .position(|w| w == b"pHYs")
        .expect("pHYs chunk");
    let number = |from: usize| u32::from_be_bytes(png[from..from + 4].try_into().unwrap());
    (number(at + 4), number(at + 8))
}

#[test]
fn fr_prn_07_png_with_360_x_180_dpi() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("high.png");
    let outcome = CliRunner::new().invoke([
        "--force-tape-width",
        "76",
        "--hires",
        "-w",
        file.to_str().unwrap(),
        "-p",
        "10mm",
    ]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome.stdout.ends_with("requires 10.0 mm of tape\n"),
        "{outcome:?}"
    );
    let png = std::fs::read(&file).unwrap();
    let bitmap = pt_print_render::Bitmap::from_png(&png).unwrap();
    assert_eq!((bitmap.width(), bitmap.height()), (142, 76));
    // 360 dpi = 14173 px/m along (x), 180 dpi = 7087 px/m across (y)
    assert_eq!(phys(&png), (14173, 7087));
}

#[test]
fn fr_prn_07_png_with_the_printer_checks_the_model() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("p700.png");
    let mock = printer(0x01);
    let outcome = CliRunner::new().usb("PT-P700", &mock).invoke([
        "--hires",
        "-w",
        file.to_str().unwrap(),
        "-p",
        "10mm",
    ]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome
            .stdout
            .starts_with("--high-resolution is not supported for PT-P700, ignored\n"),
        "{outcome:?}"
    );
    let png = std::fs::read(&file).unwrap();
    assert_eq!(phys(&png), (7087, 7087));
}

#[test]
fn fr_prn_07_preview_in_real_proportions() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("preview.png");
    let runner = CliRunner::new().interactive().stdin("n\n");
    let outcome = runner.invoke([
        "--force-tape-width",
        "76",
        "--hires",
        "-P",
        "-w",
        file.to_str().unwrap(),
        "-p",
        "10mm",
    ]);
    assert_eq!(
        outcome.stdout,
        "label length: 10.0 mm (142 px)\nPrint this image? [Y|n] "
    );
    let opened = runner.viewer().opened();
    // 142 px at 360 dpi are as long as 71 px at 180 dpi; the header is wider than the label
    let preview = pt_print_render::testing::rgb(&opened[0]);
    assert_eq!(preview.height(), 84 * 9 + 375 + 200);
    let row = |x: u32| preview.get_pixel(x, 800).0;
    let white = (0..preview.width()).filter(|&x| row(x) == [0xff; 3]);
    assert_eq!(white.count(), 71 * 8 - 4);
}

#[test]
fn v10_not_with_lp() {
    CliRunner::new()
        .invoke(["-L", "--hires", "-t", "x"])
        .assert_einval("Option --high-resolution can't be used with --lp");
}

fn config(text: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

#[test]
fn fr_cfg_02_high_resolution_key() {
    let (_dir, path) = config("high-resolution = true\nmargin = \"1800px\"\n");
    let run = |args: &[&str]| {
        let mock = printer(0x01);
        page_completes(&mock);
        let outcome = CliRunner::new()
            .config_path(&path)
            .usb("PT-P710BT", &mock)
            .invoke(args.iter().copied());
        (outcome, annotated(&mock))
    };
    let (outcome, sent) = run(&["-p", "2px"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        sent.contains("1B 69 4B 48 ") && sent.contains("1B 69 64 08 07 "),
        "{sent}"
    );
    // --no-high-resolution: the margin of the file is out of the range at 180 dpi (V21).
    run(&["--no-high-resolution", "-p", "2px"])
        .0
        .assert_einval("Option --margin must be between 2 and 127 mm or 14 and 900 px");
}

#[test]
fn fr_cfg_04_high_resolution_from_the_file_is_ignored_with_lp() {
    let (_dir, path) = config("high-resolution = true\n");
    let runner = CliRunner::new().config_path(&path);
    let outcome = runner.invoke(["-L", "-p", "10mm"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    let job = &runner.spooler().jobs()[0];
    let png = pt_print_render::Bitmap::from_png(&job.png).unwrap();
    // rotated for lp: 10 mm at 203 dpi = 80 px
    assert_eq!(png.height(), 80);
}
