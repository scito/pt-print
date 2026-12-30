// SPDX-License-Identifier: GPL-3.0-only
//! FR-PRN-08 (M9.5, Q-119): `--compress` sends the raster lines of reference models with real
//! TIFF PackBits compression and `5A` for empty lines; other models get a warning and the bytes
//! of the C version.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{CliRunner, Outcome};
use pt_print_protocol::testing::{STATUS_REQUEST, StatusBuilder, annotated, fixtures};
use pt_print_transport::mock::MockTransport;

fn printer() -> MockTransport {
    let mock = MockTransport::new();
    mock.respond_after(
        STATUS_REQUEST,
        StatusBuilder::ready().media_width_mm(12).build(),
    );
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
    mock
}

/// Prints `args` on `model`; the outcome, the bytes written and the annotated byte stream.
fn print(model: &str, args: &[&str]) -> (Outcome, usize, String) {
    let mock = printer();
    let outcome = CliRunner::new()
        .usb(model, &mock)
        .invoke(args.iter().copied());
    assert_eq!(outcome.code, 0, "{outcome:?}");
    (outcome, mock.written().len(), annotated(&mock))
}

/// The raster lines of the byte stream: `47 …` and `5A`.
fn raster_lines(sent: &str) -> Vec<&str> {
    sent.lines()
        .filter(|line| line.starts_with("47 ") || line.starts_with("5A "))
        .collect()
}

#[test]
fn fr_prn_08_reference_model_compresses() {
    let args = ["-p", "4px", "-t", "Hallo"];
    let (_, plain_bytes, plain) = print("PT-P710BT", &args);
    let (outcome, bytes, sent) = print("PT-P710BT", &[&["--compress"][..], &args].concat());
    assert!(!outcome.stdout.contains("--compress"), "{outcome:?}");
    assert!(sent.contains("4D 02 "), "{sent}");
    let lines = raster_lines(&sent);
    assert_eq!(lines.len(), raster_lines(&plain).len());
    // -p 4px before the text: four empty lines as Z (Ref. 4 "Z").
    assert!(
        lines[..4].iter().all(|line| line.starts_with("5A ")),
        "{sent}"
    );
    // Text lines: shorter than the literal run of 17 bytes, never longer.
    assert!(
        lines
            .iter()
            .any(|line| line.contains("raster line, ") && !line.contains(", 17 bytes")),
        "{sent}"
    );
    assert!(bytes < plain_bytes, "{bytes} >= {plain_bytes}");
    // Everything before the raster lines is unchanged.
    let head = |s: &str| -> Vec<String> {
        s.lines()
            .take_while(|line| !line.starts_with("47 ") && !line.starts_with("5A "))
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(head(&sent), head(&plain));
}

#[test]
fn fr_prn_08_default_keeps_the_c_bytes() {
    let (_, _, sent) = print("PT-P710BT", &["-t", "Hallo"]);
    let lines = raster_lines(&sent);
    assert!(
        lines.iter().all(|line| line.starts_with("47 11 00 0F ")),
        "{sent}"
    );
}

#[test]
fn fr_prn_08_warning_without_reference() {
    let args = ["-t", "Hallo"];
    let (_, _, plain) = print("PT-P700", &args);
    let (outcome, _, sent) = print("PT-P700", &["--compress", "-t", "Hallo"]);
    assert!(
        outcome
            .stdout
            .starts_with("--compress is not supported for PT-P700, ignored\n"),
        "{outcome:?}"
    );
    assert_eq!(sent, plain);
}

#[test]
fn fr_cli_12_quiet_suppresses_the_warning() {
    let (outcome, _, _) = print("PT-P700", &["-q", "--compress", "-t", "Hallo"]);
    assert_eq!(outcome.stdout, "");
}

#[test]
fn fr_prn_08_no_effect_on_png() {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, compress: bool| {
        let file = dir.path().join(name);
        let mut args = vec!["--force-tape-width", "76", "-w", file.to_str().unwrap()];
        if compress {
            args.push("--compress");
        }
        args.extend(["-t", "Hallo"]);
        let outcome = CliRunner::new().invoke(args);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        assert!(!outcome.stdout.contains("--compress"), "{outcome:?}");
        std::fs::read(file).unwrap()
    };
    assert_eq!(write("plain.png", false), write("compressed.png", true));
}

#[test]
fn v10_not_with_lp() {
    CliRunner::new()
        .invoke(["-L", "--compress", "-t", "x"])
        .assert_einval("Option --compress can't be used with --lp");
}

fn config(text: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

#[test]
fn fr_cfg_02_compress_key() {
    let (_dir, path) = config("compress = true\n");
    let run = |args: &[&str]| {
        let mock = printer();
        let outcome = CliRunner::new()
            .config_path(&path)
            .usb("PT-P710BT", &mock)
            .invoke(args.iter().copied());
        assert_eq!(outcome.code, 0, "{outcome:?}");
        annotated(&mock)
    };
    assert!(run(&["-p", "4px"]).contains("\n5A "));
    assert!(!run(&["--no-compress", "-p", "4px"]).contains("\n5A "));
}

#[test]
fn fr_cfg_04_compress_from_the_file_is_ignored_with_lp() {
    let (_dir, path) = config("compress = true\n");
    let runner = CliRunner::new().config_path(&path);
    let outcome = runner.invoke(["-L", "-t", "x"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(runner.spooler().jobs().len(), 1);
}

/// `--debug` prints what is sent without raster lines (Q-59), also the empty ones.
#[test]
fn fr_prn_08_debug_without_raster_lines() {
    let args = ["--debug", "-p", "4px", "-t", "Hallo"];
    let count = |args: &[&str]| {
        let (outcome, _, sent) = print("PT-P710BT", args);
        assert!(raster_lines(&sent).len() > 4);
        assert!(!outcome.stdout.contains("raster line   "), "{outcome:?}");
        outcome.stdout.matches("debug: ").count()
    };
    assert_eq!(count(&args), count(&[&["--compress"][..], &args].concat()));
}
