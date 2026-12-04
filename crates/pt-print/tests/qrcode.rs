//! In-process CLI tests of `-Q`/`--qrcode` and `--qr-ecc` (M8.4, FA-QR-01). Decoding the codes
//! back is tested in `pt-print-render` (NFA-BC-01); here the CLI must produce the same image.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::Path;

use common::{CliRunner, Outcome};
use pt_print_render::qr::{Neighbours, QrEcc, render_qr};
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

#[track_caller]
fn assert_error(extra: &[&str], message: &str) {
    let dir = tempfile::tempdir().unwrap();
    let (outcome, label) = png(dir.path(), extra);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert_eq!(outcome.stderr.trim_end(), message);
    assert!(label.is_none());
}

#[test]
fn fa_qr_01_default_ecc_m() {
    let dir = tempfile::tempdir().unwrap();
    let (outcome, label) = png(dir.path(), &["-Q", "https://example.ch"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(
        label.unwrap(),
        render_qr("https://example.ch", QrEcc::M, 76, Neighbours::default()).unwrap()
    );
}

#[test]
fn fa_qr_01_ecc_from_command_line_and_config() {
    let dir = tempfile::tempdir().unwrap();
    let expected = render_qr("https://example.ch", QrEcc::H, 76, Neighbours::default()).unwrap();
    assert_ne!(
        expected,
        render_qr("https://example.ch", QrEcc::M, 76, Neighbours::default()).unwrap()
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
fn fa_qr_01_order_with_other_print_commands() {
    let dir = tempfile::tempdir().unwrap();
    // Padding is not a neighbour; text and another code are (Q-88).
    let (_, label) = png(
        dir.path(),
        &["-p", "5", "-Q", "1", "-p", "9", "-Q", "2", "-Q", "3", "x"],
    );
    let qr = |content, before, after| {
        render_qr(content, QrEcc::M, 76, Neighbours { before, after }).unwrap()
    };
    let pad = |length| Bitmap::new(length, 76);
    let (_, text) = png(dir.path(), &["x"]);
    let expected = join(&[
        pad(5),
        qr("1", false, false),
        pad(9),
        qr("2", false, true),
        qr("3", true, true),
        text.unwrap(),
    ])
    .unwrap();
    assert_eq!(label.unwrap(), expected);
}

#[test]
fn fa_qr_01_errors() {
    assert_error(&["-Q", ""], "QR code content must not be empty");
    assert_error(
        &["--qr-ecc", "h", "-Q", "x"],
        "pt-print: invalid value for --qr-ecc: 'h'",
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

#[test]
fn v3_cut_with_qrcode() {
    let outcome = CliRunner::new().invoke(["-C", "-Q", "x"]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome.stderr.contains("Option --cut can only be combined"),
        "{outcome:?}"
    );
}
