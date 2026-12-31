// SPDX-License-Identifier: GPL-3.0-only
//! FR-PRN-09 (M9.6, Q-113): `--halfcut` sends `ESC i K` with bit 2 to models with a half cutter
//! (flag `HC`); other models get a warning.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{CliRunner, Outcome};
use pt_print_protocol::testing::{STATUS_REQUEST, annotated, fixtures};
use pt_print_transport::mock::MockTransport;

/// Prints `args` on `model` over USB; reference models get "printing completed" for `pages`.
fn print(model: &str, pages: usize, args: &[&str]) -> (Outcome, String) {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    for _ in 0..pages {
        mock.respond(fixtures::phase_printing());
        mock.respond(fixtures::printing_completed());
        mock.respond(fixtures::phase_receiving());
    }
    let outcome = CliRunner::new()
        .usb(model, &mock)
        .invoke(args.iter().copied().chain(["-p", "2px"]));
    assert_eq!(outcome.code, 0, "{outcome:?}");
    (outcome, annotated(&mock))
}

/// The parameters of every `ESC i K`.
fn advanced(sent: &str) -> Vec<&str> {
    sent.lines()
        .filter(|line| line.starts_with("1B 69 4B "))
        .map(|line| &line[9..11])
        .collect()
}

#[test]
fn fr_prn_09_reference_model_every_page() {
    let (outcome, sent) = print("PT-P750W", 2, &["--halfcut", "--copies", "2"]);
    assert!(!outcome.stdout.contains("--halfcut"), "{outcome:?}");
    // Half cut and no chain, the example of the references; after ESC i M, before M 02.
    assert_eq!(advanced(&sent), ["0C", "0C"]);
    assert!(
        sent.contains("half cut on, no chain on, high resolution off"),
        "{sent}"
    );
    let page = sent.split("1B 69 7A ").nth(1).unwrap();
    assert!(
        page.find("1B 69 4D 40").unwrap() < page.find("1B 69 4B 0C").unwrap()
            && page.find("1B 69 4B 0C").unwrap() < page.find("4D 02").unwrap(),
        "{sent}"
    );
}

#[test]
fn fr_prn_09_chain_and_high_resolution() {
    let (_, sent) = print("PT-P750W", 1, &["--halfcut", "--chain"]);
    assert_eq!(advanced(&sent), ["04"]);
    let (_, sent) = print("PT-P750W", 1, &["--halfcut", "--hires"]);
    assert_eq!(advanced(&sent), ["4C"]);
}

#[test]
fn fr_prn_09_sections_of_cut() {
    // Q-113: -C between labels cuts half as well.
    let (_, sent) = print(
        "PT-P750W",
        2,
        &["--multi-label", "--halfcut", "-t", "a", "-C"],
    );
    assert_eq!(advanced(&sent), ["0C", "0C"]);
}

#[test]
fn fr_prn_09_standalone_cut_is_a_full_cut() {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
    let outcome = CliRunner::new()
        .usb("PT-P750W", &mock)
        .invoke(["--halfcut", "--cut"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(advanced(&annotated(&mock)), ["08"]);
}

#[test]
fn fr_prn_09_models_without_reference() {
    // PT-P900 (Ref-P900): ESC i K after ESC i M and ESC i A, as the high resolution.
    let (_, sent) = print("PT-P900", 0, &["--halfcut", "--copies", "2"]);
    assert_eq!(advanced(&sent), ["0C", "0C"]);
    // PT-E560BT (DM): ESC i K replaces the chain command 1B 69 4B 00 00.
    let (_, sent) = print("PT-E560BT", 0, &["--halfcut", "--chain"]);
    assert_eq!(advanced(&sent), ["04"]);
    assert!(!sent.contains("1B 69 4B 00 00"), "{sent}");
}

#[test]
fn fr_prn_09_warning_without_half_cutter() {
    // The PT-P710BT gets ESC i K as every reference model, but without bit 2.
    for (model, pages, modes) in [("PT-P710BT", 1, &["08"][..]), ("PT-P700", 0, &[])] {
        let (outcome, sent) = print(model, pages, &["--halfcut"]);
        assert!(
            outcome.stdout.starts_with(&format!(
                "--halfcut is not supported for {model}, ignored\n"
            )),
            "{outcome:?}"
        );
        assert_eq!(advanced(&sent), modes);
    }
}

#[test]
fn fr_cli_12_quiet_suppresses_the_warning() {
    let (outcome, _) = print("PT-P710BT", 1, &["-q", "--halfcut"]);
    assert_eq!(outcome.stdout, "");
}

#[test]
fn v10_not_with_lp() {
    CliRunner::new()
        .invoke(["-L", "--halfcut", "-t", "x"])
        .assert_einval("Option --halfcut can't be used with --lp");
}

fn config(text: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

#[test]
fn fr_cfg_02_halfcut_key() {
    let (_dir, path) = config("halfcut = true\n");
    let run = |args: &[&str]| {
        let mock = MockTransport::new();
        mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
        mock.respond(fixtures::phase_printing());
        mock.respond(fixtures::printing_completed());
        mock.respond(fixtures::phase_receiving());
        let outcome = CliRunner::new()
            .config_path(&path)
            .usb("PT-P750W", &mock)
            .invoke(args.iter().copied());
        assert_eq!(outcome.code, 0, "{outcome:?}");
        annotated(&mock)
    };
    assert_eq!(advanced(&run(&["-p", "2px"])), ["0C"]);
    assert_eq!(advanced(&run(&["--no-halfcut", "-p", "2px"])), ["08"]);
}

#[test]
fn fr_cfg_04_halfcut_from_the_file_is_ignored_with_lp() {
    let (_dir, path) = config("halfcut = true\n");
    let runner = CliRunner::new().config_path(&path);
    let outcome = runner.invoke(["-L", "-t", "x"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(runner.spooler().jobs().len(), 1);
}
