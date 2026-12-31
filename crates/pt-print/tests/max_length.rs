// SPDX-License-Identifier: GPL-3.0-only
//! FR-PRN-06 (M9.1, Q-120): maximum label length of 1000 mm, 500 mm on heat shrink tube; an
//! error before anything is sent to a printer, a note with `-w`, `-L` and the preview.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::CliRunner;
use pt_print_protocol::testing::{STATUS_REQUEST, StatusBuilder, fixtures};
use pt_print_transport::mock::MockTransport;

/// `-p 100mm` n times: n · 709 px at 180 dpi (the maximum of `--pad` is 100 mm).
fn pads(count: usize) -> Vec<&'static str> {
    ["-p", "100mm"].repeat(count)
}

fn args<'a>(head: &[&'a str], tail: &[&'a str]) -> Vec<&'a str> {
    head.iter().chain(tail).copied().collect()
}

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

/// Nothing but the status request reached the printer: no raster mode, no print information.
#[track_caller]
fn nothing_printed(mock: &MockTransport) {
    let written = mock.written();
    assert!(
        !written
            .windows(3)
            .any(|w| w == b"\x1b\x69\x61" || w == b"\x1b\x69\x7a"),
        "{written:02x?}"
    );
}

#[test]
fn fr_prn_06_printer_error_before_anything_is_sent() {
    let mock = printer(0x01);
    let outcome = CliRunner::new().usb("PT-P710BT", &mock).invoke(pads(11));
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome.stderr.ends_with(
            "label is too long: 1100.5 mm (7799 px), the maximum is 1000 mm (7086 px)\n"
        ),
        "{outcome:?}"
    );
    nothing_printed(&mock);
}

#[test]
fn fr_prn_06_exactly_the_maximum_is_printed() {
    // 7086 px = 9 × 709 px + 705 px
    let mock = printer(0x01);
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
    let outcome = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .invoke(args(&pads(9), &["-p", "705px", "--chain"]));
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(!outcome.stderr.contains("too long"), "{outcome:?}");
    assert!(
        outcome
            .stdout
            .contains("label length: 999.9 mm (7086 px)\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_prn_06_heat_shrink_tube_500_mm() {
    for media_type in [0x11, 0x17] {
        let mock = printer(media_type);
        let outcome = CliRunner::new().usb("PT-P710BT", &mock).invoke(pads(6));
        assert_eq!(outcome.code, 1, "{outcome:?}");
        assert!(
            outcome.stderr.ends_with(
                "label is too long: 600.3 mm (4254 px), the maximum for heat shrink tube is \
                 500 mm (3543 px)\n"
            ),
            "{outcome:?}"
        );
        nothing_printed(&mock);
    }
}

#[test]
fn fr_prn_06_first_section_too_long_and_copies() {
    let mock = printer(0x01);
    let outcome = CliRunner::new()
        .multi_label()
        .usb("PT-P710BT", &mock)
        .invoke(args(
            &["-t", "short", "-C"],
            &args(&pads(11), &["--copies", "3"]),
        ));
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome.stderr.ends_with(
            "label 2 is too long: 1100.5 mm (7799 px), the maximum is 1000 mm (7086 px)\n"
        ),
        "{outcome:?}"
    );
    nothing_printed(&mock);
}

#[test]
fn fr_prn_06_error_before_the_preview() {
    let mock = printer(0x01);
    let runner = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .interactive()
        .stdin("y\n");
    let outcome = runner.invoke(args(&["-P"], &pads(11)));
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(!outcome.stdout.contains("Print this image?"), "{outcome:?}");
    assert_eq!(runner.viewer().opened(), Vec::<Vec<u8>>::new());
    nothing_printed(&mock);
}

#[test]
fn fr_prn_06_png_gets_a_note() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("long.png");
    let file = file.to_str().unwrap();
    let outcome = CliRunner::new().multi_label().invoke(args(
        &["--force-tape-width", "76", "-w", file],
        &args(&pads(11), &["-C", "-t", "short"]),
    ));
    assert_eq!(outcome.code, 0, "{outcome:?}");
    let note = "note: label 1 is longer than the maximum of 1000 mm (7086 px)\n";
    let written = format!(
        "printing '{}' requires 1100.5 mm",
        dir.path().join("long-1.png").display()
    );
    let note_at = outcome.stdout.find(note).expect("note");
    assert!(
        note_at < outcome.stdout.find(&written).expect("written"),
        "{outcome:?}"
    );
    assert!(!outcome.stdout.contains("label 2 is longer"), "{outcome:?}");
}

#[test]
fn fr_prn_06_png_with_the_printer_width_uses_the_media_type() {
    let mock = printer(0x11);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("tube.png");
    let outcome = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .invoke(args(&["-w", file.to_str().unwrap()], &pads(6)));
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome
            .stdout
            .contains("note: label is longer than the maximum of 500 mm (3543 px)\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_prn_06_lp_gets_a_note_at_its_dpi() {
    let runner = CliRunner::new();
    let outcome = runner.invoke(args(&["-L"], &pads(11)));
    assert_eq!(outcome.code, 0, "{outcome:?}");
    // --lp-dpi default 203: 7086 · 203 / 180 = 7991 px
    assert!(
        outcome
            .stdout
            .starts_with("note: label is longer than the maximum of 1000 mm (7991 px)\n"),
        "{outcome:?}"
    );
    assert_eq!(runner.spooler().jobs().len(), 1);
}

#[test]
fn fr_prn_06_preview_shows_the_note_with_the_lengths() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("long.png");
    let runner = CliRunner::new().interactive().stdin("n\n");
    let outcome = runner.invoke(args(
        &[
            "--force-tape-width",
            "76",
            "-P",
            "-w",
            file.to_str().unwrap(),
        ],
        &pads(11),
    ));
    assert_eq!(
        outcome.stdout,
        "label length: 1100.5 mm (7799 px)\n\
         note: label is longer than the maximum of 1000 mm (7086 px)\n\
         Print this image? [Y|n] "
    );
}

#[test]
fn fr_cli_12_quiet_suppresses_the_note() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("long.png");
    let outcome = CliRunner::new().invoke(args(
        &[
            "-q",
            "--force-tape-width",
            "76",
            "-w",
            file.to_str().unwrap(),
        ],
        &pads(11),
    ));
    assert_eq!(
        (outcome.code, outcome.stdout.as_str()),
        (0, ""),
        "{outcome:?}"
    );
}

/// 1000 mm, the largest `--fixed-length` and `--max-length`, are not longer than the maximum.
#[test]
fn fr_lay_01_1000_mm_are_printed() {
    for args in [
        &["--fixed-length", "1000", "abc"][..],
        &["--fixed-length", "1000", "-F", "abc"],
        &["--fixed-length", "1000", "--vertical", "abc"],
        &["--fixed-length", "1000", "-r", "abc"],
        &["--fixed-length", "1000", "--high-resolution", "abc"],
        &["--max-length", "1000", "--rotate-repeat", "abc"],
    ] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.png");
        let head = ["--force-tape-width", "76", "-w", file.to_str().unwrap()];
        let outcome = CliRunner::new().invoke(head.iter().chain(args));
        assert_eq!(outcome.code, 0, "{outcome:?}");
        assert!(!outcome.stdout.contains("longer than"), "{outcome:?}");
    }
}
