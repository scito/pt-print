// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests of `--tape-width`, the preview without output and `--margin` in the PNG
//! (FR-OUT-02, FR-PRV-01, FR-PRN-05, M13.3, Q-190, Q-191, Q-199).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{CliRunner, Outcome};
use pt_print_protocol::status::error_bit;
use pt_print_protocol::testing::{STATUS_REQUEST, StatusBuilder, fixtures, scenario};
use pt_print_render::Bitmap;
use pt_print_transport::mock::MockTransport;

const NOT_SUPPORTED: &str = "Operation not supported";

fn run(args: &[&str]) -> Outcome {
    CliRunner::new().invoke(args.iter().copied())
}

/// The PNG of `-w` and the output of the program.
fn png_with(runner: &CliRunner, args: &[&str]) -> (Bitmap, Outcome) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("out.png");
    let outcome = runner.invoke(["-w", file.to_str().unwrap()].iter().chain(args));
    assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    let png = Bitmap::from_png(&std::fs::read(&file).unwrap()).unwrap();
    (png, outcome)
}

fn png(args: &[&str]) -> Bitmap {
    png_with(&CliRunner::new(), args).0
}

/// The number of images shown by a preview, and its output.
fn shown(args: &[&str]) -> (usize, Outcome) {
    let runner = CliRunner::new().interactive().stdin("\n");
    let outcome = runner.invoke(args.iter().copied());
    (runner.viewer().opened().len(), outcome)
}

#[test]
fn fr_out_02_tape_width_as_with_the_tape_inserted() {
    for (mm, fixture, px) in [
        ("3.5", 4, 24),
        ("6", 6, 32),
        ("9", 9, 52),
        ("12", 12, 76),
        ("18", 18, 120),
        ("24", 24, 128),
    ] {
        let label = png(&["--tape-width", mm, "Hallo"]);
        assert_eq!(label.height(), px, "{mm}");
        let mock = MockTransport::new();
        mock.respond_after(STATUS_REQUEST, fixtures::ready(fixture));
        let printer = CliRunner::new().usb("PT-P710BT", &mock);
        assert_eq!(png_with(&printer, &["Hallo"]).0, label, "{mm}");
    }
    assert_eq!(png(&["--tape-width", "21", "x"]).height(), 124);
}

#[test]
fn fr_out_02_tape_width_with_model() {
    let height = |args: &[&str]| png(args).height();
    // dpi and print head of the model
    let p900 = ["--model", "PT-P900", "--tape-width"];
    assert_eq!(height(&[&p900[..], &["12", "x"]].concat()), 150);
    assert_eq!(height(&[&p900[..], &["36", "x"]].concat()), 454);
    assert_eq!(
        height(&["--tape-width", "18", "--model", "PT-2300", "x"]),
        112
    );
    assert_eq!(height(&["--tape-width", "12", "--full-width", "x"]), 84);
    // -p 1 at 360 dpi
    assert_eq!(png(&["--tape-width", "12", "-H", "-p", "1"]).width(), 14);
    // the warnings of the model
    let args = ["--tape-width", "12", "--model", "PT-D600", "-H", "-p", "1"];
    let (label, outcome) = png_with(&CliRunner::new(), &args);
    assert_eq!(label.width(), 7);
    assert!(
        outcome
            .stdout
            .contains("--high-resolution is not supported for PT-D600, ignored"),
        "{outcome:?}"
    );
}

#[test]
fn fr_out_02_tape_width_notation() {
    for value in ["12", "12mm", "12,0", "1.2cm"] {
        assert_eq!(
            png(&["--tape-width", value, "-p", "1"]).height(),
            76,
            "{value}"
        );
    }
    for value in ["3,5", "3.5mm", "0.35cm"] {
        assert_eq!(
            png(&["--tape-width", value, "-p", "1"]).height(),
            24,
            "{value}"
        );
    }
    for value in ["4", "10", "76px", "12 mm", "", "-12", "x"] {
        let outcome = run(&["--tape-width", value, "-w", "x.png", "x"]);
        assert_eq!(
            (outcome.code, outcome.stderr.as_str()),
            (
                1,
                format!(
                    "pt-print: invalid value for --tape-width: '{value}' \
                     (3.5, 6, 9, 12, 18, 21, 24 or 36)\n"
                )
                .as_str()
            )
        );
    }
}

#[test]
fn v1_v2_v8_v11_v28_v42_v43_tape_width() {
    let tape = |args: &[&str]| run(&[&["--tape-width", "12", "x"], args].concat());
    tape(&[]).assert_validation("Option --write-png or --preview missing", NOT_SUPPORTED);
    tape(&["-P", "--no-preview"])
        .assert_validation("Option --write-png or --preview missing", NOT_SUPPORTED);
    tape(&["-P", "--info"]).assert_validation(
        "Options --tape-width and --info can't be used together",
        NOT_SUPPORTED,
    );
    tape(&["-P", "-N", "2"]).assert_einval("Option --bt-channel requires --bt-address");
    for transport in [&["-U"][..], &["-L"], &["-B", "EC:79:49:12:34:56"]] {
        tape(&[&["-P"], transport].concat())
            .assert_einval("Option --tape-width can't be used with --usb, --bt-address or --lp");
    }
    tape(&["-P", "--usb-serial", "1"])
        .assert_einval("Option --usb-serial can only be used with --usb");
    tape(&["-P", "--model", "PT-XYZ"])
        .assert_einval("unknown printer model 'PT-XYZ' (see --list-supported)");
    tape(&["-P", "--force-tape-width", "76"])
        .assert_einval("Options --force-tape-width and --tape-width can't be used together");
    run(&["--force-tape-width", "76", "-P", "--model", "PT-P900", "x"])
        .assert_einval("Option --model requires --bt-address");
    run(&["--tape-width", "36", "-P", "x"])
        .assert_einval("a tape of 36 mm does not fit PT-P710BT, use --model");
}

/// The images that previews have left in the temporary directory.
fn temporary_images(runner: &CliRunner) -> Vec<Vec<u8>> {
    std::fs::read_dir(runner.temp_dir())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .map(|path| std::fs::read(path.join("label.png")).unwrap())
        .collect()
}

#[test]
fn fr_prv_01_preview_without_output() {
    // no question (Q-238), so no terminal is needed
    for terminal in [true, false] {
        let runner = CliRunner::new().var("DISPLAY", ":0").terminal(terminal);
        let outcome = runner.invoke(["-P", "--force-tape-width", "76", "-p", "10px"]);
        assert_eq!(
            (
                outcome.code,
                outcome.stdout.as_str(),
                outcome.stderr.as_str()
            ),
            (0, "label length: 1.4 mm (10 px)\n", "")
        );
        let opened = runner.viewer().opened();
        assert_eq!(opened.len(), 1);
        // the image stays for the viewer
        assert_eq!(temporary_images(&runner), opened);
    }
    // the minimum length of the printer is known with --tape-width
    let (images, outcome) = shown(&["-P", "--tape-width", "12", "-p", "10px"]);
    assert_eq!(
        outcome.stdout,
        "label length: 1.4 mm (10 px)\nnote: label is shorter than the minimum of 20.6 mm \
             (146 px); the printer feeds at least 24.5 mm of tape, margins included\n"
    );
    assert_eq!(images, 1);
    // nothing to show
    let (images, outcome) = shown(&["-P", "--tape-width", "12"]);
    assert_eq!((outcome.code, outcome.stdout.as_str()), (0, ""));
    assert_eq!(images, 0);
}

#[test]
fn fr_prv_01_image_deleted_after_the_question_or_an_error() {
    let args = ["-P", "--tape-width", "12", "-w"];
    for answer in ["y\n", "n\n", ""] {
        let runner = CliRunner::new().interactive().stdin(answer);
        let file = runner.temp_dir().join("out.png");
        runner.invoke([&args[..], &[file.to_str().unwrap(), "x"]].concat());
        assert_eq!(runner.viewer().opened().len(), 1);
        assert!(temporary_images(&runner).is_empty(), "{answer:?}");
    }
    let runner = CliRunner::new().interactive().viewer_failing("broken");
    let outcome = runner.invoke(["-P", "--tape-width", "12", "x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (1, "cannot open image viewer: broken\n")
    );
    assert_eq!(temporary_images(&runner).len(), 0);
}

#[test]
fn fr_prv_01_preview_without_output_needs_a_graphical_environment() {
    let runner = CliRunner::new().terminal(true).stdin("\n");
    let outcome = runner.invoke(["-P", "--tape-width", "12", "x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (1, "--preview requires a graphical environment\n")
    );
}

#[test]
fn fr_prv_01_with_a_file_the_question_stays() {
    let runner = CliRunner::new().interactive().stdin("n\n");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("out.png");
    let outcome = runner.invoke([
        "-P",
        "--tape-width",
        "12",
        "-w",
        file.to_str().unwrap(),
        "x",
    ]);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (1, "aborted\n"));
    assert!(outcome.stdout.ends_with("Print this image? [Y|n] "));
    assert!(!file.exists());
}

/// Whether the columns `from..to` are white.
fn white(label: &Bitmap, from: u32, to: u32) -> bool {
    (from..to).all(|x| (0..label.height()).all(|y| !label.get(x, y)))
}

#[test]
fn fr_out_02_margin_as_white_columns() {
    let vline = ["--vline=10px"];
    let label = |args: &[&str]| png(&[args, &vline].concat());
    let tape = ["--tape-width", "12"];
    // both ends in full: 14 and 30 px
    let both = label(&[&tape[..], &["--margin", "14px:30px"]].concat());
    assert_eq!(both.width(), 14 + 10 + 30);
    assert!(white(&both, 0, 14) && both.get(14, 0) && both.get(23, 0) && white(&both, 24, 54));
    // 5 mm at 180 dpi = 35 px, also with --feed, --force-tape-width and for any model
    for args in [
        &["--tape-width", "12", "--margin", "5"][..],
        &["--tape-width", "12", "--feed", "35"],
        &["--force-tape-width", "76", "--margin", "5"],
        &["--tape-width", "12", "--model", "PT-D600", "--margin", "5"],
    ] {
        assert_eq!(label(args).width(), 80, "{args:?}");
    }
    // at the resolution along the tape
    assert_eq!(
        label(&["--tape-width", "12", "-H", "--margin", "5", "--no-invert"]).width(),
        // --vline counts its px in this resolution
        10 + 2 * 71
    );
    // the same with the tape width of the printer
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    let printer = CliRunner::new().usb("PT-P710BT", &mock);
    let (file, outcome) = png_with(&printer, &["--margin", "5", "--vline=10px"]);
    assert_eq!(file.width(), 80);
    assert!(outcome.stdout.contains("requires 11.3 mm"), "{outcome:?}");
}

#[test]
fn q_199_margin_of_the_file_not_in_the_png() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "margin = 5\ntransport = \"lp\"\n").unwrap();
    let runner = CliRunner::new().config_path(&config);
    let width = |args: &[&str]| png_with(&runner, args).0.width();
    // nor has the transport an effect (Q-190)
    assert_eq!(width(&["--tape-width", "12", "-p", "10px"]), 10);
    assert_eq!(width(&["--force-tape-width", "76", "-p", "10px"]), 10);
    assert_eq!(width(&["--force-tape-width", "1000", "-p", "10px"]), 10);
    assert_eq!(
        width(&["--tape-width", "12", "--margin", "5", "-p", "10px"]),
        80
    );
}

#[test]
fn fr_prn_05_margin_in_the_preview_without_output() {
    // as when printing: 174 - 2 * 35 px
    let args = ["-P", "--tape-width", "12", "--margin", "5", "-p", "100px"];
    let (_, outcome) = shown(&args);
    assert!(
        outcome
            .stdout
            .contains("shorter than the minimum of 14.7 mm (104 px)"),
        "{outcome:?}"
    );
    // a model that ignores --margin
    let (_, outcome) = shown(&[&args[..], &["--model", "PT-D600"]].concat());
    assert_eq!(
        outcome.stdout,
        "--margin is not supported for PT-D600, ignored\nlabel length: 14.1 mm (100 px)\n"
    );
}

/// A PT-P710BT that answers with `status` and gets no raster data.
fn printer_with(status: Vec<u8>) -> (CliRunner, MockTransport) {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, status);
    (CliRunner::new().usb("PT-P710BT", &mock), mock)
}

/// The last line on stderr after an error of exit code 1, and what was sent to the printer.
fn refused(status: Vec<u8>, args: &[&str]) -> (String, Vec<u8>) {
    let (runner, mock) = printer_with(status);
    let runner = runner.interactive().stdin("y\n");
    let outcome = runner.invoke(args.iter().copied());
    assert_eq!(
        (outcome.code, outcome.stdout.as_str()),
        (1, ""),
        "{args:?}: {outcome:?}"
    );
    assert!(runner.viewer().opened().is_empty(), "{args:?}");
    let error = outcome.stderr.lines().last().unwrap().to_owned();
    (error, mock.written())
}

#[test]
fn fr_ext_10_other_tape_is_not_printed() {
    // only the initialization and the status request, as with an empty print job
    let (_, before) = refused(
        fixtures::error(error_bit::NO_MEDIA),
        &["--require-tape", "12", "x"],
    );
    for (inserted, required, error) in [
        (12, "24", "wrong tape: 12 mm in the printer, 24 mm required"),
        (4, "6", "wrong tape: 3.5 mm in the printer, 6 mm required"),
        (
            24,
            "3.5",
            "wrong tape: 24 mm in the printer, 3.5 mm required",
        ),
    ] {
        // before rendering (no such font) and the preview; -f does not change it
        for more in [&[][..], &["-P"], &["-f"], &["--font", "Comic Sans"]] {
            let args = [&["--require-tape", required, "x"], more].concat();
            let (message, written) = refused(fixtures::ready(inserted), &args);
            assert_eq!(message, error, "{args:?}");
            assert_eq!(written, before, "{args:?}");
        }
    }
}

#[test]
fn fr_ext_10_heat_shrink_tube_is_no_tape() {
    for media_type in [0x11, 0x17] {
        let status = StatusBuilder::ready()
            .media_width_mm(12)
            .media_type(media_type)
            .build();
        assert_eq!(
            refused(status, &["--require-tape", "12", "x"]).0,
            "wrong tape: heat shrink tube in the printer, 12 mm tape required"
        );
    }
}

#[test]
fn fr_ext_10_errors_of_the_status_come_first() {
    let status = StatusBuilder::ready()
        .media_width_mm(12)
        .errors(error_bit::COVER_OPEN)
        .build();
    assert_eq!(
        refused(status, &["--require-tape", "24", "x"]).0,
        "cover open"
    );
}

#[test]
fn fr_ext_10_required_tape_prints() {
    let print = |args: &[&str]| {
        let mock = MockTransport::new();
        scenario::print_one_page(&mock, 12);
        let outcome = CliRunner::new()
            .usb("PT-P710BT", &mock)
            .invoke(args.iter().copied());
        assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
        mock.written()
    };
    assert_eq!(print(&["--require-tape", "12", "x"]), print(&["x"]));
}

#[test]
fn fr_ext_10_write_png_info_and_cut() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.png");
    let png = ["-w", path.to_str().unwrap(), "x", "--require-tape"];
    let wrong = [&png[..], &["24"]].concat();
    assert_eq!(
        refused(fixtures::ready(12), &wrong).0,
        "wrong tape: 12 mm in the printer, 24 mm required"
    );
    assert!(!path.exists());
    let (runner, _) = printer_with(fixtures::ready(12));
    assert_eq!(runner.invoke([&png[..], &["12"]].concat()).code, 0);
    assert!(path.exists());
    // without effect, as nothing is printed
    let (runner, _) = printer_with(fixtures::ready(12));
    assert_eq!(runner.invoke(["--info", "--require-tape", "24"]).code, 0);
    let mock = MockTransport::new();
    scenario::print_one_page(&mock, 12);
    let runner = CliRunner::new().usb("PT-P710BT", &mock);
    let cut = runner.invoke(["-C", "--require-tape", "24"]);
    assert_eq!(cut.code, 0, "{cut:?}");
}

#[test]
fn v52_require_tape_needs_a_printer() {
    for (option, value) in [("--tape-width", "12"), ("--force-tape-width", "76")] {
        let outcome = run(&["--require-tape", "12", option, value, "-w", "x.png", "x"]);
        assert_eq!(
            (outcome.code, outcome.stderr),
            (
                1,
                format!(
                    "pt-print: Option --require-tape can't be used with {option}: Invalid argument\n"
                )
            )
        );
    }
}

#[test]
fn v10_require_tape_with_lp() {
    let outcome = run(&["-L", "--require-tape", "12", "x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "pt-print: Option --require-tape can't be used with --lp: Invalid argument\n"
        )
    );
}

#[test]
fn fr_ext_10_invalid_width() {
    for value in ["13", "12px", "", "4"] {
        let outcome = run(&["--require-tape", value, "x"]);
        assert_eq!(
            (outcome.code, outcome.stderr),
            (
                1,
                format!(
                    "pt-print: invalid value for --require-tape: '{value}' (3.5, 6, 9, 12, 18, \
                     21, 24 or 36)\n"
                )
            )
        );
    }
}
