// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests of `-q`/`--quiet` (M8.3, FR-CLI-12, V23, V58, Q-71, Q-85): no notes and
//! warnings on success; errors, requested output and the preview question stay.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};

use common::{CliRunner, Outcome};
use pt_print_protocol::testing::{STATUS_REQUEST, fixtures};
use pt_print_transport::mock::MockTransport;

#[track_caller]
fn assert_silent(outcome: &Outcome) {
    assert_eq!(
        (
            outcome.code,
            outcome.stdout.as_str(),
            outcome.stderr.as_str()
        ),
        (0, "", ""),
        "{outcome:?}"
    );
}

fn config(dir: &Path, text: &str) -> PathBuf {
    let path = dir.join("config.toml");
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn fr_cli_12_png_without_notes() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("x.png");
    // choosing font size and "requires X mm" are left out
    let outcome = CliRunner::new().invoke([
        "-q",
        "--force-tape-width",
        "76",
        "-w",
        out.to_str().unwrap(),
        "Hallo",
    ]);
    assert_silent(&outcome);
    assert!(out.exists());
}

#[test]
fn fr_cli_12_printing_without_notes() {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
    // "found on USB" (stderr) and "image size" (stdout) are left out
    let outcome = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .invoke(["--quiet", "-p", "4px", "-c"]);
    assert_silent(&outcome);
    mock.finish().unwrap();
}

#[test]
fn fr_cli_12_warnings_left_out() {
    // untested Bluetooth model (stdout), connecting and the found channel (stderr); the
    // channel search answers the probe and the status request of the run (FR-BT-03, Q-63)
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    let outcome = CliRunner::new().bluetooth(&mock).invoke([
        "-q",
        "-B",
        "EC:79:49:00:11:22",
        "--model",
        "PT-P750W",
        "--info",
    ]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (0, ""),
        "{outcome:?}"
    );
    // the requested info stays
    assert!(
        outcome.stdout.starts_with("printer has 180 dpi"),
        "{outcome:?}"
    );
}

#[test]
fn fr_cli_12_lp_output_left_out() {
    let runner = CliRunner::new();
    assert_silent(&runner.invoke(["-q", "-L", "Hallo"]));
    assert_eq!(runner.spooler().jobs().len(), 1);
}

#[test]
fn fr_cli_12_errors_stay() {
    let outcome = CliRunner::new().invoke(["-q", "Hallo"]);
    assert_eq!(
        (
            outcome.code,
            outcome.stdout.as_str(),
            outcome.stderr.as_str()
        ),
        (
            5,
            "",
            "No P-Touch printer found on USB (remember to put switch to position E)\n"
        )
    );
    // -q with the cut on its own
    assert_eq!(CliRunner::new().invoke(["-q", "-C"]).code, 5);
}

#[test]
fn fr_cli_12_requested_output_stays() {
    for args in [
        &["-q", "--help"][..],
        &["-q", "--list-supported"],
        &["-q", "--version"],
    ] {
        let outcome = CliRunner::new().invoke(args.iter().copied());
        assert_eq!(outcome.code, 0, "{args:?}");
        assert!(!outcome.stdout.is_empty(), "{args:?}");
    }
}

#[test]
fn fr_cli_12_preview_question_stays() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("x.png");
    let outcome = CliRunner::new().interactive().stdin("y\n").invoke([
        "-q",
        "-P",
        "--force-tape-width",
        "76",
        "-w",
        out.to_str().unwrap(),
        "x",
    ]);
    // the lengths belong to the preview (Q-97)
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome.stdout.starts_with("label length: ")
            && outcome.stdout.ends_with("\nPrint this image? [Y|n] "),
        "{outcome:?}"
    );
}

#[test]
fn v23_quiet_and_debug() {
    CliRunner::new()
        .invoke(["-q", "--debug", "x"])
        .assert_einval("Options --quiet and --debug can't be used together");
}

/// FR-EXT-19 step (a).
#[test]
fn v58_quiet_and_verbose() {
    let message = "Options --quiet and --verbose can't be used together";
    CliRunner::new()
        .invoke(["-q", "-v", "x"])
        .assert_einval(message);
    CliRunner::new()
        .invoke(["--verbose", "--quiet", "--info"])
        .assert_einval(message);
    // also before the lists that are executed immediately (FR-CLI-05)
    for list in [
        &["--list-supported"][..],
        &["--list-symbols"],
        &["--list-symbols", "battery"],
        &["--list-fonts", "roboto"],
        &["--list-connected-usb"],
        &["--list-bluetooth"],
    ] {
        CliRunner::new()
            .invoke([list, &["-q", "-v"]].concat())
            .assert_einval(message);
    }
    // --no-quiet takes -q back; -v with --debug is allowed
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("x.png");
    let png = ["--force-tape-width", "76", "-w", out.to_str().unwrap()];
    for extra in [&["-q", "--no-quiet", "-v"][..], &["-v", "--debug"]] {
        let outcome = CliRunner::new().invoke([&png[..], extra, &["x"]].concat());
        assert_eq!(outcome.code, 0, "{outcome:?}");
    }
    // -h and -V come first
    for first in ["-h", "-V"] {
        assert_eq!(CliRunner::new().invoke([first, "-q", "-v"]).code, 0);
    }
}

#[test]
fn fr_cli_12_command_line_wins_over_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("x.png");
    let png = |config: &Path, extra: &[&str]| {
        let mut args = vec!["--force-tape-width", "76", "-w", out.to_str().unwrap()];
        args.extend_from_slice(extra);
        args.push("x");
        CliRunner::new().config_path(config).invoke(args)
    };
    // quiet from the file
    let quiet = config(dir.path(), "quiet = true\n");
    assert_silent(&png(&quiet, &[]));
    let outcome = png(&quiet, &["--no-quiet"]);
    assert!(outcome.stdout.contains("requires"), "{outcome:?}");
    // --debug switches the file's quiet off (Q-85)
    let outcome = png(&quiet, &["--debug"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome.stdout.starts_with("using config file"),
        "{outcome:?}"
    );
    // -v switches the file's quiet off too (FR-EXT-19, Q-241 (6))
    let outcome = png(&quiet, &["-v"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(outcome.stdout.contains("requires"), "{outcome:?}");
    // -q switches the file's debug off
    let debug = config(dir.path(), "debug = true\n");
    assert_silent(&png(&debug, &["-q"]));
    // both in the file: error of the file
    let both = config(dir.path(), "quiet = true\ndebug = true\n");
    let outcome = png(&both, &[]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome
            .stderr
            .ends_with("'quiet' and 'debug' can't be used together\n"),
        "{outcome:?}"
    );
}
