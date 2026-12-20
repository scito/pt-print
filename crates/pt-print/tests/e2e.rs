// SPDX-License-Identifier: GPL-3.0-only
//! A few end-to-end tests of the real binary (NFR-14).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use assert_cmd::Command;
use predicates::prelude::*;

fn pt_print() -> Command {
    Command::cargo_bin("pt-print").expect("binary built")
}

#[test]
fn fr_cli_05_help() {
    pt_print()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("printing and cutting:"));
}

#[test]
fn fr_cli_05_usage() {
    pt_print()
        .arg("--usage")
        .assert()
        .success()
        .stdout(predicate::str::contains("pt-print"));
}

#[test]
fn fr_cli_05_version() {
    pt_print()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::starts_with("pt-print "));
}

#[test]
fn fr_inf_02_list_supported() {
    pt_print()
        .arg("--list-supported")
        .assert()
        .success()
        .stdout(predicate::str::starts_with(
            "Supported printers (some might have quirks)\n",
        ));
}

#[test]
fn fr_cli_01_syntax_error_exit_64() {
    pt_print()
        .arg("--bogus")
        .assert()
        .code(64)
        .stderr(predicate::str::contains(
            "Try 'pt-print --help' or 'pt-print --usage'",
        ));
}

#[test]
fn fr_out_02_write_png_with_font_file() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("label.png");
    let font = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fonts/Roboto-Regular.ttf"
    );
    pt_print()
        // Without the configuration file of the user (FR-CFG-01): it may set a transport (V2).
        .args([
            "--no-config",
            "--force-tape-width",
            "76",
            "--font",
            font,
            "-w",
        ])
        .arg(&out)
        .args(["-t", "Hallo"])
        .assert()
        .success()
        .stdout(predicate::str::contains("mm of tape\n"));
    let label = pt_print_render::Bitmap::from_png(&std::fs::read(&out).unwrap()).unwrap();
    pt_print_render::testing::assert_golden("fr-txt-05-1-lines", &label);
}
