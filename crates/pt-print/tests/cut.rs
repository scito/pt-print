// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests of `-C` between print commands (FR-CUT, Q-92): sections as pages with a
//! cut between them, one PNG or `lp` job per section, the preview with cut marks, and `-C` at the
//! start and end. The cut on its own is tested in `printer.rs`, its option combinations (Q-93) here.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::Path;

use common::{CliRunner, Outcome};
use pt_print::args::{Parsed, parse};
use pt_print_core::{Job, Length};
use pt_print_protocol::testing::{STATUS_REQUEST, annotated, fixtures};
use pt_print_render::Bitmap;
use pt_print_render::testing::rgb;
use pt_print_transport::mock::MockTransport;

fn ready(mock: &MockTransport) {
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
}

fn page_completes(mock: &MockTransport) {
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
}

/// The lengths shown before printing `-p 2px -C -p 3px` (Q-98).
fn lengths_2_3() -> String {
    let note = |n| {
        format!(
            "note: label {n} is shorter than the minimum of 20.6 mm (146 px); the printer feeds \
             at least 24.5 mm of tape, margins included\n"
        )
    };
    format!(
        "label 1 length: 0.3 mm (2 px)\n{}label 2 length: 0.4 mm (3 px)\n{}",
        note(1),
        note(2)
    )
}

#[track_caller]
fn assert_ok(outcome: &Outcome) {
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

fn arguments(args: &[&str]) -> pt_print_core::Arguments {
    let command_line = std::iter::once("pt-print").chain(args.iter().copied());
    match parse(command_line, pt_print_core::Platform::Linux).unwrap() {
        Parsed::Run(arguments) => *arguments,
        other => panic!("unexpected {other:?}"),
    }
}

fn text(lines: &[&str]) -> Job {
    Job::Text(lines.iter().map(|&line| line.to_owned()).collect())
}

/// `--force-tape-width 76 -w <dir>/<name> <args>`.
fn write(runner: &CliRunner, dir: &Path, name: &str, args: &[&str]) -> Outcome {
    let out = dir.join(name);
    runner.invoke(
        ["--force-tape-width", "76", "-w", out.to_str().unwrap()]
            .iter()
            .chain(args)
            .copied(),
    )
}

fn read(path: &Path) -> Bitmap {
    Bitmap::from_png(&std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn q_92_cut_positions_and_newline() {
    use pt_print_core::Entry;
    let args = arguments(&["a", "-C", "-n", "b", "-C", "-C", "-p", "3px"]);
    assert_eq!(
        args.jobs(),
        vec![text(&["a"]), text(&["b"]), Job::Pad(Length::Px(3))]
    );
    // the number of jobs before each cut
    let jobs = |entries: &[Entry]| entries.iter().filter_map(Entry::job).count();
    let cuts = (0..args.entries.len()).filter(|&at| args.entries[at] == Entry::Cut);
    let cuts: Vec<usize> = cuts.map(|at| jobs(&args.entries[..at])).collect();
    assert_eq!(cuts, [1, 2, 2]);
    assert!(args.cut);
    // -a after a cut: the -n does not continue the block before the cut (no V26).
    let args = arguments(&["a", "-C", "-a", "c", "-n", "b"]);
    assert_eq!(args.jobs().len(), 3);
}

#[test]
fn q_92_one_png_per_section() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = write(
        &CliRunner::new().multi_label(),
        dir.path(),
        "label.png",
        &["-M", "Eins", "-C", "-C", "Zwei"],
    );
    assert_ok(&outcome);
    let first = dir.path().join("label-1.png");
    let second = dir.path().join("label-2.png");
    assert!(!dir.path().join("label.png").exists());
    let lines: Vec<&str> = outcome.stdout.lines().collect();
    assert!(
        lines[lines.len() - 2].starts_with(&format!("printing '{}' requires", first.display()))
            && lines[lines.len() - 1]
                .starts_with(&format!("printing '{}' requires", second.display())),
        "{outcome:?}"
    );
    // Each section is a label of its own, with its own middle mark.
    let single = tempfile::tempdir().unwrap();
    assert_ok(&write(
        &CliRunner::new().multi_label(),
        single.path(),
        "x.png",
        &["-M", "Eins"],
    ));
    assert_eq!(read(&first), read(&single.path().join("x.png")));
    assert_ok(&write(
        &CliRunner::new().multi_label(),
        single.path(),
        "y",
        &["-M", "Zwei"],
    ));
    assert_eq!(read(&second), read(&single.path().join("y")));
}

#[test]
fn q_92_section_names_without_extension() {
    let dir = tempfile::tempdir().unwrap();
    assert_ok(&write(
        &CliRunner::new().multi_label(),
        dir.path(),
        "label",
        &["a", "-C", "b"],
    ));
    assert!(dir.path().join("label-1").exists() && dir.path().join("label-2").exists());
}

#[test]
fn q_92_cut_at_start_or_end_keeps_one_file() {
    let dir = tempfile::tempdir().unwrap();
    assert_ok(&write(
        &CliRunner::new(),
        dir.path(),
        "x.png",
        &["-C", "a", "-C"],
    ));
    assert!(dir.path().join("x.png").exists());
    assert!(!dir.path().join("x-1.png").exists());
}

#[test]
fn q_92_alignment_continues_across_cuts() {
    let dir = tempfile::tempdir().unwrap();
    let block = r"Lang\nx";
    assert_ok(&write(
        &CliRunner::new().multi_label(),
        dir.path(),
        "x.png",
        &["-a", "r", block, "-C", block],
    ));
    assert_ok(&write(
        &CliRunner::new().multi_label(),
        dir.path(),
        "r.png",
        &["-a", "r", block],
    ));
    assert_eq!(
        read(&dir.path().join("x-2.png")),
        read(&dir.path().join("r.png"))
    );
}

#[test]
fn q_92_sections_printed_as_cut_pages() {
    let mock = MockTransport::new();
    ready(&mock);
    page_completes(&mock);
    page_completes(&mock);
    let outcome = CliRunner::new()
        .multi_label()
        .usb("PT-P710BT", &mock)
        .invoke(["-p", "2px", "-C", "-p", "3px"]);
    assert_ok(&outcome);
    assert_eq!(
        outcome.stdout,
        format!(
            "{}image size (2px x 76px)\nimage size (3px x 76px)\n",
            lengths_2_3()
        )
    );
    mock.finish().unwrap();
    insta::assert_snapshot!(annotated(&mock));
}

#[test]
fn q_92_copies_repeat_the_whole_sequence() {
    let mock = MockTransport::new();
    ready(&mock);
    for _ in 0..4 {
        page_completes(&mock);
    }
    let outcome = CliRunner::new()
        .multi_label()
        .usb("PT-P710BT", &mock)
        .invoke(["--copies", "2", "-p", "2px", "-C", "-p", "3px"]);
    assert_ok(&outcome);
    // the lengths once, the pages twice
    assert_eq!(
        outcome.stdout,
        format!(
            "{}{}",
            lengths_2_3(),
            "image size (2px x 76px)\nimage size (3px x 76px)\n".repeat(2)
        )
    );
    mock.finish().unwrap();
}

#[test]
fn q_92_cut_at_start_and_end_with_chain() {
    let mock = MockTransport::new();
    ready(&mock);
    page_completes(&mock);
    let outcome = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .invoke(["--chain", "-C", "-p", "2px", "-C"]);
    assert_ok(&outcome);
    mock.finish().unwrap();
    let bytes = annotated(&mock);
    // -C at the start: like --auto-cut; at the end: cut (1A) even with --chain.
    insta::assert_snapshot!(bytes);
}

#[test]
fn q_92_models_without_reference_cut_with_1a() {
    let mock = MockTransport::new();
    ready(&mock);
    let outcome = CliRunner::new()
        .multi_label()
        .usb("PT-P700", &mock)
        .invoke(["-p", "2px", "-C", "-p", "3px"]);
    assert_ok(&outcome);
    mock.finish().unwrap();
    insta::assert_snapshot!(annotated(&mock));
}

#[test]
fn q_92_one_lp_job_per_section_and_copy() {
    let runner = CliRunner::new()
        .multi_label()
        .lp_result(Ok(b"request id is PT-1\n"));
    let outcome = runner.invoke([
        "-L",
        "--lp-options",
        "-d Label",
        "--copies",
        "2",
        "-p",
        "2px",
        "-C",
        "-p",
        "3px",
    ]);
    assert_ok(&outcome);
    let jobs = runner.spooler().jobs();
    assert_eq!(jobs.len(), 4);
    let widths: Vec<u32> = jobs
        .iter()
        .map(|job| Bitmap::from_png(&job.png).unwrap().height())
        .collect();
    // rotated: the label length is the height
    assert_eq!(widths, [2, 3, 2, 3]);
    assert!(jobs.iter().all(|job| job.args == ["-d", "Label"]));
    assert_eq!(outcome.stdout, "request id is PT-1\n".repeat(4));
}

#[test]
fn q_92_preview_shows_all_sections() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CliRunner::new().multi_label().interactive().stdin("y\n");
    let outcome = write(
        &runner,
        dir.path(),
        "x.png",
        &["-P", "-p", "2px", "-C", "-p", "3px"],
    );
    assert_ok(&outcome);
    let shown = runner.viewer().opened();
    assert_eq!(shown.len(), 1);
    // a column of the tape between the ends of the box: white but for the cut after 2 of 5 px
    let image = rgb(&shown[0]);
    let cut: Vec<u32> = (200..225)
        .filter(|&x| image.get_pixel(x, 700).0 != [0xff; 3])
        .collect();
    assert_eq!(cut, [204, 205, 206, 207]);
    assert!(dir.path().join("x-1.png").exists());
}

#[test]
fn q_93_cut_alone_ignores_options_without_effect() {
    // One cut, the same bytes as `--cut` alone: --copies, -M and --font have nothing to do.
    let mock = MockTransport::new();
    ready(&mock);
    page_completes(&mock);
    let outcome = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .invoke(["-C", "--copies", "2", "-M", "--font", "Roboto", "-a", "c"]);
    assert_ok(&outcome);
    assert_eq!(outcome.stdout, "image size (1px x 76px)\n");
    mock.finish().unwrap();
    let alone = MockTransport::new();
    ready(&alone);
    page_completes(&alone);
    assert_ok(&CliRunner::new().usb("PT-P710BT", &alone).invoke(["-C"]));
    alone.finish().unwrap();
    assert_eq!(annotated(&mock), annotated(&alone));
}

#[test]
fn q_93_cut_alone_with_info_png_or_lp_does_not_cut() {
    // --info: only the information.
    let mock = MockTransport::new();
    ready(&mock);
    let outcome = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .invoke(["-C", "--info"]);
    assert_ok(&outcome);
    assert!(
        outcome.stdout.contains("media width = 12 mm"),
        "{outcome:?}"
    );
    mock.finish().unwrap();
    assert!(
        !annotated(&mock).contains("Control-Z"),
        "{}",
        annotated(&mock)
    );
    // -w: nothing to write.
    let dir = tempfile::tempdir().unwrap();
    assert_ok(&write(&CliRunner::new(), dir.path(), "x.png", &["-C"]));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    // -L: nothing to print (no V10 any more).
    let runner = CliRunner::new();
    assert_ok(&runner.invoke(["-L", "-C"]));
    assert_eq!(runner.spooler().jobs().len(), 0);
}
