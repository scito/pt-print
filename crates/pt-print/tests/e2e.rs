//! A few end-to-end tests of the real binary (NFA-14).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use assert_cmd::Command;
use predicates::prelude::*;

fn pt_print() -> Command {
    Command::cargo_bin("pt-print").expect("binary built")
}

#[test]
fn fa_cli_05_help() {
    pt_print()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("print commands"));
}

#[test]
fn fa_cli_05_usage() {
    pt_print()
        .arg("--usage")
        .assert()
        .success()
        .stdout(predicate::str::contains("pt-print"));
}

#[test]
fn fa_cli_05_version() {
    pt_print()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::starts_with("pt-print "));
}

#[test]
fn fa_inf_02_list_supported() {
    pt_print()
        .arg("--list-supported")
        .assert()
        .success()
        .stdout(predicate::str::starts_with(
            "Supported printers (some might have quirks)\n",
        ));
}

#[test]
fn fa_cli_01_syntax_error_exit_64() {
    pt_print()
        .arg("--bogus")
        .assert()
        .code(64)
        .stderr(predicate::str::contains(
            "Try 'pt-print --help' or 'pt-print --usage'",
        ));
}
