// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests of `-L` with a mocked `lp` (FR-LP-01, FR-LP-02, Q-65).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{CliRunner, SpoolJob};
use pt_print_core::SpoolError;
use pt_print_render::Bitmap;

const REQUEST_ID: &str = "request id is PT-12 (1 file(s))\n";

fn only_job(runner: &CliRunner) -> SpoolJob {
    let jobs = runner.spooler().jobs();
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    jobs[0].clone()
}

#[test]
fn fr_lp_01_rotated_image_to_lp_and_its_output_to_stdout() {
    let runner = CliRunner::new();
    let outcome = runner.invoke(["-L", "-t", "Hallo"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (0, ""),
        "{outcome:?}"
    );
    // Q-65: the output of lp unchanged, after the render messages.
    assert!(
        outcome.stdout.starts_with("choosing font size="),
        "{outcome:?}"
    );
    assert!(outcome.stdout.ends_with(REQUEST_ID), "{outcome:?}");
    let job = only_job(&runner);
    assert_eq!(job.args, Vec::<String>::new());
    // The same label as `-L -w`, turned by 90° clockwise: 203 px wide, label start on top.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("label.png");
    let written = CliRunner::new().invoke(["-L", "-w", file.to_str().unwrap(), "-t", "Hallo"]);
    assert_eq!(written.code, 0, "{written:?}");
    let label = Bitmap::from_png(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(label.height(), 203);
    let spooled = Bitmap::from_png(&job.png).unwrap();
    assert_eq!(spooled.width(), 203);
    assert_eq!(spooled, label.rotate_clockwise());
}

#[test]
fn fr_lp_01_width_and_dpi() {
    let runner = CliRunner::new();
    let outcome = runner.invoke([
        "-L",
        "--lp-width-px",
        "100",
        "--lp-dpi",
        "300",
        "-p",
        "10px",
    ]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    let spooled = Bitmap::from_png(&only_job(&runner).png).unwrap();
    assert_eq!((spooled.width(), spooled.height()), (100, 10));
    // pHYs: 300 dpi = 11811 dots per metre
    let png = only_job(&runner).png;
    let phys = png.windows(4).position(|w| w == b"pHYs").unwrap();
    assert_eq!(png[phys + 4..phys + 8], 11811_u32.to_be_bytes());
}

#[test]
fn fr_lp_01_largest_width_and_dpi() {
    let runner = CliRunner::new();
    let largest = ["-L", "--lp-width-px", "2400", "--lp-dpi", "2400"];
    let outcome = runner.invoke([&largest[..], &["-p", "10px", "-c"]].concat());
    assert_eq!(outcome.code, 0, "{outcome:?}");
    let spooled = Bitmap::from_png(&only_job(&runner).png).unwrap();
    assert_eq!(spooled.width(), 2400);
}

#[test]
fn fr_lp_02_options_and_copies() {
    let runner = CliRunner::new();
    let outcome = runner.invoke([
        "-L",
        "--lp-options",
        "-d 'Label Printer' -o fit-to-page",
        "--copies",
        "3",
        "-p",
        "10px",
    ]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(
        only_job(&runner).args,
        ["-d", "Label Printer", "-o", "fit-to-page", "-n", "3"]
    );
}

#[test]
fn fr_lp_02_invalid_options_exit_1() {
    let runner = CliRunner::new();
    let outcome = runner.invoke(["-L", "--lp-options", "-d 'Label", "-p", "10px"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (1, "pt-print: invalid value for --lp-options: '-d 'Label'\n")
    );
    assert_eq!(runner.spooler().jobs(), []);
}

#[test]
fn fr_lp_01_lp_missing_or_failing_exit_1() {
    let runner = CliRunner::new().lp_result(Err(SpoolError::NotFound));
    let outcome = runner.invoke(["-L", "-p", "10px"]);
    assert_eq!(
        (
            outcome.code,
            outcome.stdout.as_str(),
            outcome.stderr.as_str()
        ),
        (1, "", "lp command not found\n")
    );
    let runner = CliRunner::new().lp_result(Err(SpoolError::Exited {
        code: 1,
        output: "lp: The printer or class does not exist.".into(),
    }));
    let outcome = runner.invoke(["-L", "-p", "10px"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "lp command exited 1: lp: The printer or class does not exist.\n"
        )
    );
}

#[test]
fn fr_lp_01_transport_and_options_from_the_config_file() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "transport = \"lp\"\nlp-options = \"-d Label\"\n").unwrap();
    let runner = CliRunner::new().config_path(&config);
    let outcome = runner.invoke(["-p", "10px"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(outcome.stdout, REQUEST_ID);
    assert_eq!(only_job(&runner).args, ["-d", "Label"]);
}

/// The jobs that `lp` took before an error can be canceled only if their IDs are shown.
#[test]
fn fr_lp_01_jobs_before_an_error_are_shown() {
    let args = ["-L", "--sequence", "1:4", "P{n}"];
    let failing = || {
        CliRunner::new()
            .lp_accepts(2)
            .lp_result(Err(SpoolError::NotFound))
    };
    let outcome = failing().invoke(args);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome
            .stdout
            .ends_with("request id is PT-1 (1 file(s))\nrequest id is PT-2 (1 file(s))\n"),
        "{outcome:?}"
    );
    assert_eq!(
        outcome.stderr,
        "lp command not found\nstopped at {n} = 3 (3 of 4)\n"
    );
    let quiet = failing().invoke(["-q"].into_iter().chain(args));
    assert_eq!(quiet.stdout, "", "{quiet:?}");
}

#[test]
fn fr_ext_08_lp_error_in_a_series_of_one_label() {
    for copies in ["1", "2"] {
        let args = ["-L", "--copies", copies, "--sequence", "7:7", "P{n}"];
        let failing = CliRunner::new().lp_result(Err(SpoolError::NotFound));
        let outcome = failing.invoke(args);
        assert_eq!(outcome.code, 1, "{outcome:?}");
        assert_eq!(
            outcome.stderr,
            "lp command not found\nstopped at {n} = 7 (1 of 1)\n"
        );
    }
}
