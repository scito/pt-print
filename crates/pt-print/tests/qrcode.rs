// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests of `-Q`/`--qrcode` and `--qr-ecc` (M8.4, FR-QR-01). Decoding the codes
//! back is tested in `pt-print-render` (NFR-BC-01); here the CLI must produce the same image.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::Path;

use common::{CliRunner, Outcome};
use pt_print_render::qr::{Across, Neighbours, QrEcc, render_qr};
use pt_print_render::{Bitmap, join};

fn png(dir: &Path, extra: &[&str]) -> (Outcome, Option<Bitmap>) {
    let out = dir.join("qr.png");
    let mut args = vec![
        "-q",
        "--force-tape-width",
        "76",
        "-w",
        out.to_str().unwrap(),
    ];
    args.extend_from_slice(extra);
    let outcome = CliRunner::new().invoke(args);
    let label = std::fs::read(&out)
        .ok()
        .map(|bytes| Bitmap::from_png(&bytes).unwrap());
    (outcome, label)
}

/// The code on 12 mm tape: 76 dots, 4 more at each edge of the tape stay white (Q-181).
fn qr(content: &str, ecc: QrEcc, neighbours: Neighbours) -> Bitmap {
    let across = Across {
        space: 76,
        above: 4,
        below: 4,
    };
    render_qr(content, ecc, across, neighbours).unwrap().bitmap
}

#[track_caller]
fn assert_error(extra: &[&str], message: &str) {
    let dir = tempfile::tempdir().unwrap();
    let (outcome, label) = png(dir.path(), extra);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert_eq!(outcome.stderr.trim_end(), message);
    assert!(label.is_none());
}

#[test]
fn fr_qr_01_default_ecc_m() {
    let dir = tempfile::tempdir().unwrap();
    let (outcome, label) = png(dir.path(), &["-Q", "https://example.ch"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(
        label.unwrap(),
        qr("https://example.ch", QrEcc::M, Neighbours::default())
    );
}

#[test]
fn fr_qr_01_ecc_from_command_line_and_config() {
    let dir = tempfile::tempdir().unwrap();
    let expected = qr("https://example.ch", QrEcc::H, Neighbours::default());
    assert_ne!(
        expected,
        qr("https://example.ch", QrEcc::M, Neighbours::default())
    );
    let (outcome, label) = png(dir.path(), &["--qr-ecc", "H", "-Q", "https://example.ch"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(label.unwrap(), expected);

    let config = dir.path().join("config.toml");
    std::fs::write(&config, "qr-ecc = \"H\"\n").unwrap();
    let out = dir.path().join("config.png");
    let outcome = CliRunner::new().config_path(&config).invoke([
        "-q",
        "--force-tape-width",
        "76",
        "-w",
        out.to_str().unwrap(),
        "--qrcode",
        "https://example.ch",
    ]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(
        Bitmap::from_png(&std::fs::read(&out).unwrap()).unwrap(),
        expected
    );
}

#[test]
fn fr_qr_01_order_with_other_print_commands() {
    let dir = tempfile::tempdir().unwrap();
    // Padding is not a neighbour; text and another code are (Q-88).
    let (_, label) = png(
        dir.path(),
        &[
            "-p", "5px", "-Q", "1", "-p", "9px", "-Q", "2", "-Q", "3", "x",
        ],
    );
    let code = |content, before, after| qr(content, QrEcc::M, Neighbours { before, after });
    let pad = |length| Bitmap::new(length, 76);
    let (_, text) = png(dir.path(), &["x"]);
    let expected = join(&[
        pad(5),
        code("1", false, false),
        pad(9),
        code("2", false, true),
        code("3", true, true),
        text.unwrap(),
    ])
    .unwrap();
    assert_eq!(label.unwrap(), expected);
}

#[test]
fn fr_qr_01_errors() {
    assert_error(&["-Q", ""], "QR code content must not be empty");
    assert_error(
        &["--qr-ecc", "x", "-Q", "x"],
        "pt-print: invalid value for --qr-ecc: 'x'",
    );
    assert_error(
        &["--qr-ecc", "H", "-Q", &"x".repeat(3000)],
        "QR code content too long for --qr-ecc H",
    );
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("narrow.png");
    let outcome = CliRunner::new().invoke([
        "--force-tape-width",
        "20",
        "-w",
        out.to_str().unwrap(),
        "-Q",
        "x",
    ]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert_eq!(
        outcome.stderr.trim_end(),
        "QR code too large for the tape: 21 modules, 20 px"
    );
}

/// Rows of the first black row and after the last one.
fn ink(label: &Bitmap) -> (u32, u32) {
    let black: Vec<u32> = (0..label.height())
        .filter(|&y| (0..label.width()).any(|x| label.get(x, y)))
        .collect();
    (black[0], black[black.len() - 1] + 1)
}

#[test]
fn q_181_white_counts_for_the_quiet_zone() {
    let dir = tempfile::tempdir().unwrap();
    let rows = |extra: &[&str], content| {
        let (outcome, label) = png(dir.path(), &[extra, &["-Q", content]].concat());
        assert_eq!(outcome.code, 0, "{outcome:?}");
        ink(&label.unwrap())
    };
    // 25 modules of 3 px; the strip at the edge of the tape is the quiet zone
    assert_eq!(rows(&[], "https://example.ch"), (0, 75));
    // 21 modules of 2 px fill the space between the margins of 21 px, 17 of them in the image
    assert_eq!(rows(&["--vmargin", "21px"], "1"), (17, 59));
    // a margin at one side only: the other one has the strip of 4 px
    assert_eq!(rows(&["--vmargin", "17px:0"], "1"), (13, 76));
}

#[test]
fn q_181_modules_of_1_px() {
    let message = "QR code modules are only 1 px (0.14 mm), may be hard to scan";
    let small = ["--vmargin", "3", "-Q", "https://example.ch"];
    assert_error(&small, message);

    // with -f the same warning only once (FR-CLI-14)
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("forced.png");
    let mut args = vec![
        "-f",
        "--force-tape-width",
        "76",
        "-w",
        out.to_str().unwrap(),
    ];
    args.extend(small);
    args.extend(["-Q", "https://example.ch/2"]);
    let outcome = CliRunner::new().invoke(args);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(outcome.stdout.matches(message).count(), 1, "{outcome:?}");
    assert!(outcome.stdout.contains(&format!("warning: {message}")));
    assert!(out.exists());
}
