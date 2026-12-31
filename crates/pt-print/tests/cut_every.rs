// SPDX-License-Identifier: GPL-3.0-only
//! FR-OUT-05 (M9.4, Q-114, Q-121, Q-123): `--cut-every <n>` cuts after every n copies. Reference
//! models print one page per strip (Q-149), models with `ESC i A` (flag `CA`) send it, the others
//! end a strip with `1A`; `--auto-cut` with strips cuts first with a blank cut of its own there.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{CliRunner, Outcome};
use pt_print_protocol::testing::{STATUS_REQUEST, annotated, fixtures};
use pt_print_transport::mock::MockTransport;

/// The raster lines of every page (`ESC i z`).
fn page_lengths(sent: &str) -> Vec<u32> {
    sent.lines()
        .filter_map(|line| line.split(" raster lines").next()?.rsplit(' ').next())
        .filter_map(|number| number.parse().ok())
        .collect()
}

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
fn fr_out_05_reference_one_page_per_strip() {
    // Q-149 (1), as the sections of -C: auto cut in every page, 0C between the strips, one job.
    let (outcome, sent) = print("PT-P710BT", 2, &["--copies", "4", "--cut-every", "2"]);
    assert_eq!(endings(&sent), ["0C", "1A"]);
    assert_eq!(count(&sent, "invalidate"), 1);
    assert_eq!(count(&sent, "ESC i M  various mode: auto cut on"), 2);
    // Two copies of 2 px and twice the default margin of 14 dots between them.
    assert_eq!(page_lengths(&sent), [32, 32]);
    // ESC i z n9: only the first page of the job is 0
    assert_eq!(count(&sent, "page 0"), 1);
    assert!(
        outcome.stdout.contains("note: 2 strips of 2 labels\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_out_05_remainder_and_zero() {
    let (outcome, sent) = print("PT-P710BT", 2, &["--copies", "3", "--cut-every", "2"]);
    assert_eq!(endings(&sent), ["0C", "1A"]);
    assert_eq!(page_lengths(&sent), [32, 2]);
    assert!(
        outcome
            .stdout
            .contains("note: 1 strip of 2 labels and 1 strip of 1 label\n"),
        "{outcome:?}"
    );
    for n in ["0", "3", "99"] {
        // Q-149 (2): one strip is printed as a single label, without ESC i M.
        let (outcome, sent) = print("PT-P710BT", 1, &["--copies", "3", "--cut-every", n]);
        assert_eq!(endings(&sent), ["1A"], "{n}");
        assert_eq!(page_lengths(&sent), [62], "{n}");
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
        2,
        &["--copies", "4", "--cut-every", "2", "--chain"],
    );
    // Q-255: ESC i K 00 keeps the printer from cutting, not the end of the page
    assert_eq!(endings(&sent), ["0C", "1A"]);
    assert_eq!(count(&sent, "1B 69 4B 00 "), 2, "{sent}");
}

#[test]
fn q_149_the_margins_lie_between_the_copies() {
    let lengths = |args: &[&str]| {
        let all = [&["--copies", "2", "--cut-every", "0"], args].concat();
        page_lengths(&print("PT-P710BT", 1, &all).1)
    };
    // 2 px + twice the margin + 2 px
    assert_eq!(lengths(&["--margin", "20px"]), [44]);
    // Two values: ESC i d 14, 6 white lines at the end of every copy (Q-142).
    assert_eq!(lengths(&["--margin", "14px:20px"]), [8 + 28 + 8]);
    // High resolution: the printer default stays 14 dots (Q-103).
    assert_eq!(lengths(&["--high-resolution"]), [2 + 28 + 2]);
}

#[test]
fn q_149_the_strip_repeats_the_image() {
    // The strip is the image of "x", a gap of 4 mm and "x" again: the same bytes as with --pad.
    let mock = |pages: &[&str]| {
        let mock = MockTransport::new();
        mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
        mock.respond(fixtures::phase_printing());
        mock.respond(fixtures::printing_completed());
        mock.respond(fixtures::phase_receiving());
        let outcome = CliRunner::new()
            .usb("PT-P710BT", &mock)
            .invoke(pages.iter().copied());
        assert_eq!(outcome.code, 0, "{outcome:?}");
        annotated(&mock)
    };
    assert_eq!(
        mock(&["--copies", "2", "--cut-every", "0", "-t", "x"]),
        mock(&["-t", "x", "-p", "28px", "-t", "x"])
    );
}

#[test]
fn q_149_too_long_strips_stay_separate_pages() {
    // Q-149 (3): 2 · 3530 + 28 = 7088 px is more than 7086 px (FR-PRN-06): one job per strip as
    // in device test A3 (Q-121 (a)), no ESC i M, 0C within a strip, 1A at its end.
    let pads = ["-p", "100mm"].repeat(4);
    let args = |last: &'static str| {
        let mut args = vec!["--copies", "4", "--cut-every", "2"];
        args.extend(&pads);
        args.extend(["-p", last]);
        args
    };
    // 4 · 709 px + 692 px + 2 px = 3530 px
    let (_, sent) = print("PT-P710BT", 4, &args("692px"));
    assert_eq!(endings(&sent), ["0C", "1A", "0C", "1A"]);
    assert_eq!(count(&sent, "invalidate"), 2);
    assert_eq!(count(&sent, "ESC i M"), 0);
    assert_eq!(count(&sent, "page 0"), 2);
    // One px less per copy fits exactly.
    let (_, sent) = print("PT-P710BT", 2, &args("691px"));
    assert_eq!(page_lengths(&sent), [7086, 7086]);
    // --auto-cut with such strips: a cut of its own first (Q-123 (2)).
    let mut with_cut = args("692px");
    with_cut.push("--auto-cut");
    let (_, sent) = print("PT-P710BT", 5, &with_cut);
    assert_eq!(endings(&sent), ["1A", "0C", "1A", "0C", "1A"]);
    assert_eq!(count(&sent, "ESC i M"), 0);
}

#[test]
fn q_123_sections_ignore_cut_every() {
    let args = ["--multi-label", "-t", "A", "-C", "-t", "B", "--copies", "2"];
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
    // Reference models (Q-149): auto cut in the page of the strip, no cut of its own.
    for args in [
        ["--auto-cut", "--copies", "2", "--cut-every", "0"].as_slice(),
        &["-C", "--copies", "2", "--cut-every", "0"],
    ] {
        let (outcome, sent) = print("PT-P710BT", 1, args);
        assert!(!outcome.stdout.contains("ignored"), "{outcome:?}");
        assert_eq!(count(&sent, "ESC i M  various mode: auto cut on"), 1);
        assert_eq!(endings(&sent), ["1A"]);
        assert_eq!(page_lengths(&sent), [32]);
    }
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
    for value in ["100", "0100", "x", "-1", "+2"] {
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
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
    let outcome = CliRunner::new()
        .config_path(&config)
        .usb("PT-P710BT", &mock)
        .invoke(["--copies", "2", "-p", "2px"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(endings(&annotated(&mock)), ["1A"]);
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

/// The lines of `-v` (Q-243).
fn progress(pages: usize, args: &[&str]) -> Vec<String> {
    let (outcome, _) = print("PT-P710BT", pages, &[&["-v"], args].concat());
    let lines = outcome.stdout.lines();
    lines
        .filter(|line| line.starts_with("printed "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn fr_ext_19_a_line_per_strip() {
    assert_eq!(
        progress(2, &["--copies", "4", "--cut-every", "2"]),
        ["printed copies 1-2 of 4", "printed copies 3-4 of 4"]
    );
    assert_eq!(
        progress(3, &["--copies", "5", "--cut-every", "2"])[1..],
        ["printed copies 3-4 of 5", "printed copy 5 of 5"]
    );
    assert_eq!(
        progress(1, &["--copies", "3", "--cut-every", "0"]),
        ["printed copies 1-3 of 3"]
    );
    assert_eq!(
        progress(2, &["--copies", "2", "--cut-every", "1"]),
        ["printed copy 1 of 2", "printed copy 2 of 2"]
    );
    // too long for one page: the printer reports every copy
    let pads = ["-p", "100mm"].repeat(5);
    let long = progress(
        3,
        &[&["--copies", "3", "--cut-every", "0"], &pads[..]].concat(),
    );
    assert_eq!(
        long,
        [
            "printed copy 1 of 3",
            "printed copy 2 of 3",
            "printed copy 3 of 3"
        ]
    );
}
