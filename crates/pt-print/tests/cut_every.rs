// SPDX-License-Identifier: GPL-3.0-only
//! FR-OUT-05 (M9.4, Q-114, Q-121, Q-123): `--cut-every <n>` cuts after every n copies. Reference
//! models print one job per strip, models with `ESC i A` (flag `CA`) send it, the others end a
//! strip with `1A`; `--auto-cut` with strips cuts first with a blank cut of its own.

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

/// How every page ends: `0C` or `1A`.
fn endings(sent: &str) -> Vec<&str> {
    sent.lines()
        .filter_map(|line| ["0C ", "1A "].into_iter().find(|end| line.starts_with(end)))
        .map(str::trim_end)
        .collect()
}

fn count(sent: &str, what: &str) -> usize {
    sent.lines().filter(|line| line.contains(what)).count()
}

#[test]
fn fr_out_05_reference_one_job_per_strip() {
    // Q-121 (a), device test A3: no ESC i M, 0C within a strip, 1A at its end, a new job.
    let (outcome, sent) = print("PT-P710BT", 4, &["--copies", "4", "--cut-every", "2"]);
    assert_eq!(endings(&sent), ["0C", "1A", "0C", "1A"]);
    assert_eq!(count(&sent, "invalidate"), 2);
    assert_eq!(count(&sent, "ESC i M"), 0);
    // ESC i z n9: first page of each job 0
    assert_eq!(count(&sent, "page 0"), 2);
    assert!(
        outcome.stdout.contains("note: 2 strips of 2 labels\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_out_05_remainder_and_zero() {
    let (outcome, sent) = print("PT-P710BT", 3, &["--copies", "3", "--cut-every", "2"]);
    assert_eq!(endings(&sent), ["0C", "1A", "1A"]);
    assert!(
        outcome
            .stdout
            .contains("note: 1 strip of 2 labels and 1 strip of 1 label\n"),
        "{outcome:?}"
    );
    for n in ["0", "3", "99"] {
        let (outcome, sent) = print("PT-P710BT", 3, &["--copies", "3", "--cut-every", n]);
        assert_eq!(endings(&sent), ["0C", "0C", "1A"], "{n}");
        assert_eq!(
            (count(&sent, "invalidate"), count(&sent, "ESC i M")),
            (1, 0)
        );
        assert!(
            outcome.stdout.contains("note: 1 strip of 3 labels\n"),
            "{outcome:?}"
        );
    }
}

#[test]
fn fr_out_05_default_cuts_every_copy() {
    let (default, sent) = print("PT-P710BT", 2, &["--copies", "2"]);
    let (_, one) = print("PT-P710BT", 2, &["--copies", "2", "--cut-every", "1"]);
    assert_eq!(sent, one);
    assert_eq!(count(&sent, "ESC i M  various mode: auto cut on"), 2);
    assert!(!default.stdout.contains("strip"), "{default:?}");
    // --copies 1: without effect, no note
    let (single, _) = print("PT-P710BT", 1, &["--cut-every", "5"]);
    assert!(!single.stdout.contains("strip"), "{single:?}");
}

#[test]
fn fr_out_05_chain_leaves_the_last_strip_open() {
    let (_, sent) = print(
        "PT-P710BT",
        4,
        &["--copies", "4", "--cut-every", "2", "--chain"],
    );
    assert_eq!(endings(&sent), ["0C", "1A", "0C", "0C"]);
}

#[test]
fn q_123_sections_ignore_cut_every() {
    let args = ["-t", "A", "-C", "-t", "B", "--copies", "2"];
    let (_, plain) = print("PT-P710BT", 4, &args);
    let with: Vec<&str> = args.iter().copied().chain(["--cut-every", "2"]).collect();
    let (outcome, sent) = print("PT-P710BT", 4, &with);
    assert_eq!(sent, plain);
    assert!(!outcome.stdout.contains("strip"), "{outcome:?}");
}

#[test]
fn fr_out_05_other_models_end_a_strip_with_1a() {
    // Q-123 (1): the default cuts every copy, unlike C.
    let (_, sent) = print("PT-P700", 0, &["--copies", "2"]);
    assert_eq!(endings(&sent), ["1A", "1A"]);
    let (_, sent) = print("PT-P700", 0, &["--copies", "3", "--cut-every", "2"]);
    assert_eq!(endings(&sent), ["0C", "1A", "1A"]);
    assert_eq!(count(&sent, "invalidate"), 1);
    let (_, sent) = print("PT-P700", 0, &["--copies", "3", "--cut-every", "0"]);
    assert_eq!(endings(&sent), ["0C", "0C", "1A"]);
}

#[test]
fn fr_out_05_esc_i_a_on_models_with_flag_ca() {
    let (_, sent) = print("PT-P900", 0, &["--copies", "4", "--cut-every", "2"]);
    assert_eq!(endings(&sent), ["0C", "0C", "0C", "1A"]);
    assert_eq!(count(&sent, "1B 69 4D 40 "), 4);
    assert_eq!(count(&sent, "1B 69 41 02 "), 4);
    // One strip: neither auto cut nor ESC i A 00.
    let (_, sent) = print("PT-P900", 0, &["--copies", "4", "--cut-every", "0"]);
    assert_eq!(endings(&sent), ["0C", "0C", "0C", "1A"]);
    assert_eq!((count(&sent, "ESC i A"), count(&sent, "ESC i M")), (0, 0));
    // DM model: ESC i A after ESC i M, the default sends ESC i A 01.
    let (_, sent) = print("PT-E560BT", 0, &["--copies", "2"]);
    assert_eq!(count(&sent, "1B 69 41 01 "), 2);
    assert!(sent.find("1B 69 4D 40").unwrap() < sent.find("1B 69 41 01").unwrap());
}

#[test]
fn q_123_precut_with_strips_cuts_first() {
    // A blank cut job as the standalone -C (one white raster line, 1A, E26), then one job for
    // the strip of two copies.
    let (outcome, sent) = print(
        "PT-P710BT",
        3,
        &["--auto-cut", "--copies", "2", "--cut-every", "0"],
    );
    assert!(!outcome.stdout.contains("ignored"), "{outcome:?}");
    assert_eq!(count(&sent, "ESC i M"), 0);
    assert_eq!(endings(&sent), ["1A", "0C", "1A"]);
    let jobs: Vec<&str> = sent.split("1B 40 ").collect();
    assert_eq!(jobs.len(), 3, "{sent}");
    assert!(jobs[1].contains(" 1 raster lines, page 0 "), "{sent}");
    assert!(jobs[2].contains(" 2 raster lines, page 0 "), "{sent}");
    // -C at the start: the same.
    let (_, sent_c) = print(
        "PT-P710BT",
        3,
        &["-C", "-p", "1px", "--copies", "2", "--cut-every", "0"],
    );
    assert_eq!(endings(&sent_c), ["1A", "0C", "1A"]);
    // Models without reference: the cut ends with 1A, the strip follows in the same job.
    let (_, sent) = print(
        "PT-P700",
        0,
        &["--auto-cut", "--copies", "2", "--cut-every", "0"],
    );
    assert_eq!(endings(&sent), ["1A", "0C", "1A"]);
    assert_eq!(count(&sent, "ESC i M"), 0);
    // Every copy cut: --auto-cut in the first page as before, no extra cut.
    let (_, sent) = print("PT-P710BT", 2, &["--auto-cut", "--copies", "2"]);
    assert_eq!(endings(&sent).len(), 2);
}

#[test]
fn fr_out_05_checks() {
    let run = |args: &[&str]| CliRunner::new().invoke(args.iter().copied());
    run(&["-L", "--cut-every", "2", "-t", "x"])
        .assert_einval("Option --cut-every can't be used with --lp");
    for value in ["100", "x", "-1", "+2"] {
        let outcome = run(&["--cut-every", value, "-t", "x"]);
        assert_eq!(outcome.code, 1, "{outcome:?}");
        assert!(
            outcome
                .stderr
                .contains(&format!("invalid value for --cut-every: '{value}'")),
            "{outcome:?}"
        );
    }
    // -w ignores it.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("x.png");
    let outcome = run(&[
        "--force-tape-width",
        "76",
        "-w",
        file.to_str().unwrap(),
        "--copies",
        "3",
        "--cut-every",
        "2",
        "-t",
        "x",
    ]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fr_cfg_02_cut_every_key() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "cut-every = 0\n").unwrap();
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    for _ in 0..2 {
        mock.respond(fixtures::phase_printing());
        mock.respond(fixtures::printing_completed());
        mock.respond(fixtures::phase_receiving());
    }
    let outcome = CliRunner::new()
        .config_path(&config)
        .usb("PT-P710BT", &mock)
        .invoke(["--copies", "2", "-p", "2px"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(endings(&annotated(&mock)), ["0C", "1A"]);
    // From the file it has no effect with -L.
    let lp = CliRunner::new()
        .config_path(&config)
        .invoke(["-L", "-t", "x"]);
    assert_eq!(lp.code, 0, "{lp:?}");
}

#[test]
fn fr_prv_01_preview_shows_the_strips() {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    let runner = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .interactive()
        .stdin("n\n");
    let outcome = runner.invoke(["-P", "--copies", "4", "--cut-every", "2", "-p", "10mm"]);
    assert!(
        outcome.stdout.ends_with(
            "label length: 10.0 mm (71 px)\nnote: label is shorter than the minimum of 20.6 mm \
             (146 px); the printer feeds at least 24.5 mm of tape, margins included\nnote: 2 \
             strips of 2 labels\nPrint this image? [Y|n] "
        ),
        "{outcome:?}"
    );
}
