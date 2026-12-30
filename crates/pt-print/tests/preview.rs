// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests of `-P` with a mocked image viewer (FR-PRV-01, Q-64).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};

use common::{CliRunner, Outcome};
use pt_print_protocol::testing::{STATUS_REQUEST, fixtures};
use pt_print_render::Bitmap;
use pt_print_render::testing::rgb;
use pt_print_transport::mock::MockTransport;

const QUESTION: &str = "Print this image? [Y|n] ";

/// The length line and question for `-p 10px` at 180 dpi (Q-97).
const ASKED: &str = "label length: 1.4 mm (10 px)\nPrint this image? [Y|n] ";

fn write(runner: &CliRunner, dir: &Path) -> (Outcome, PathBuf) {
    let file = dir.join("out.png");
    let outcome = runner.invoke([
        "-P",
        "--force-tape-width",
        "76",
        "-w",
        file.to_str().unwrap(),
        "-p",
        "10px",
    ]);
    (outcome, file)
}

#[test]
fn fr_prv_01_confirmed_writes() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CliRunner::new().interactive().stdin("y\n");
    let (outcome, file) = write(&runner, dir.path());
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (0, ""),
        "{outcome:?}"
    );
    assert!(outcome.stdout.starts_with(ASKED), "{outcome:?}");
    assert!(outcome.stdout.contains("requires"), "{outcome:?}");
    assert_eq!(runner.viewer().opened().len(), 1);
    let written = Bitmap::from_png(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!((written.width(), written.height()), (10, 76));
}

#[test]
fn fr_prv_01_enter_and_y_confirm() {
    // default yes: Enter confirms
    for answer in ["Y\n", "y", "\n", "y\r\n", " \n"] {
        let dir = tempfile::tempdir().unwrap();
        let runner = CliRunner::new().interactive().stdin(answer);
        assert_eq!(write(&runner, dir.path()).0.code, 0, "{answer:?}");
    }
    // EOF without an answer does not count as yes
    for answer in ["n\n", "N\n", "", "yes\n", "j\n"] {
        let dir = tempfile::tempdir().unwrap();
        let runner = CliRunner::new().interactive().stdin(answer);
        let (outcome, file) = write(&runner, dir.path());
        // Q-64
        assert_eq!(
            (
                outcome.code,
                outcome.stdout.as_str(),
                outcome.stderr.as_str()
            ),
            (1, ASKED, "aborted\n"),
            "{answer:?}"
        );
        assert!(!file.exists());
    }
}

#[test]
fn fr_prv_01_not_a_terminal() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CliRunner::new().var("DISPLAY", ":0").stdin("y\n");
    let (outcome, file) = write(&runner, dir.path());
    assert_eq!(
        (
            outcome.code,
            outcome.stdout.as_str(),
            outcome.stderr.as_str()
        ),
        (1, "", "--preview requires an interactive terminal\n")
    );
    assert!(!file.exists());
    assert_eq!(runner.viewer().opened(), Vec::<Vec<u8>>::new());
}

#[test]
fn fr_prv_01_no_graphical_environment() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CliRunner::new()
        .terminal(true)
        .var("DISPLAY", "")
        .stdin("y\n");
    let (outcome, file) = write(&runner, dir.path());
    assert_eq!(
        (
            outcome.code,
            outcome.stdout.as_str(),
            outcome.stderr.as_str()
        ),
        (1, "", "--preview requires a graphical environment\n")
    );
    assert!(!file.exists());
    // Wayland alone is enough
    let runner = CliRunner::new()
        .terminal(true)
        .var("WAYLAND_DISPLAY", "wayland-0")
        .stdin("y\n");
    assert_eq!(write(&runner, dir.path()).0.code, 0);
}

#[test]
fn fr_prv_01_viewer_fails() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CliRunner::new()
        .interactive()
        .viewer_failing("error spawning command(s) 'xdg-open'")
        .stdin("y\n");
    let (outcome, file) = write(&runner, dir.path());
    assert_eq!(
        (
            outcome.code,
            outcome.stdout.as_str(),
            outcome.stderr.as_str()
        ),
        (
            1,
            "",
            "cannot open image viewer: error spawning command(s) 'xdg-open'\n"
        )
    );
    assert!(!file.exists());
}

#[test]
fn fr_prv_01_lp_shows_the_unrotated_image() {
    let runner = CliRunner::new().interactive().stdin("y\n");
    let outcome = runner.invoke(["-P", "-L", "-p", "10px"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(
        outcome.stdout,
        // lp renders at 203 dpi
        format!("label length: 1.3 mm (10 px)\n{QUESTION}request id is PT-12 (1 file(s))\n")
    );
    // 203 px across the tape, 8 px per dot and once more 1 px per dot, and what lies around both boxes
    assert_eq!(
        rgb(&runner.viewer().opened()[0]).height(),
        203 * 9 + 375 + 200
    );
    let spooled = Bitmap::from_png(&runner.spooler().jobs()[0].png).unwrap();
    assert_eq!((spooled.width(), spooled.height()), (203, 10));
    // declined: lp is not called
    let runner = CliRunner::new().interactive().stdin("n\n");
    assert_eq!(runner.invoke(["-P", "-L", "-p", "10px"]).code, 1);
    assert_eq!(runner.spooler().jobs(), []);
}

#[test]
fn fr_prv_01_printer_declined_prints_nothing() {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    let runner = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .interactive()
        .stdin("n\n");
    let outcome = runner.invoke(["-P", "-p", "10px"]);
    assert_eq!(
        (
            outcome.code,
            outcome.stdout.as_str(),
            outcome.stderr.as_str()
        ),
        (
            1,
            "label length: 1.4 mm (10 px)\nnote: label is shorter than the minimum of 20.6 mm \
             (146 px); the printer feeds at least 24.5 mm of tape, margins included\n\
             Print this image? [Y|n] ",
            "PT-P710BT found on USB bus 1, device 7, serial -\naborted\n"
        )
    );
    // the whole tape, 84 px at 180 dpi
    assert_eq!(
        rgb(&runner.viewer().opened()[0]).height(),
        84 * 9 + 375 + 200
    );
    // only invalidate, initialize and the status request: no raster data
    mock.finish().unwrap();
    insta::assert_snapshot!(pt_print_protocol::testing::annotated(&mock));
}

#[test]
fn fr_prv_01_checks_before_the_printer_is_opened() {
    let mock = MockTransport::new();
    let runner = CliRunner::new().usb("PT-P710BT", &mock).stdin("y\n");
    let outcome = runner.invoke(["-P", "-p", "10px"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (1, "--preview requires an interactive terminal\n")
    );
    // the printer is not even opened
    assert_eq!(mock.written(), b"");
    assert!(!outcome.stderr.contains("found on USB"));
}

#[test]
fn fr_cfg_03_preview_from_the_config_file_and_no_preview() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "preview = true\n").unwrap();
    let runner = CliRunner::new().config_path(&config);
    let outcome = runner.invoke(["-L", "-p", "10px"]);
    assert_eq!(
        outcome.stderr,
        "--preview requires an interactive terminal\n"
    );
    let outcome = runner.invoke(["--no-preview", "-L", "-p", "10px"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn q_97_lengths_per_section_and_minimum() {
    let printer = |args: &[&str]| {
        let mock = MockTransport::new();
        mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
        let runner = CliRunner::new()
            .multi_label()
            .usb("PT-P710BT", &mock)
            .interactive()
            .stdin("n\n");
        runner.invoke(args.iter().copied()).stdout
    };
    // two sections: each with its length; only the short one gets the note
    assert_eq!(
        printer(&["-P", "-p", "146px", "-C", "-p", "145px"]),
        "label 1 length: 20.6 mm (146 px)\n\
         label 2 length: 20.5 mm (145 px)\n\
         note: label 2 is shorter than the minimum of 20.6 mm (146 px); the printer feeds at \
         least 24.5 mm of tape, margins included\n\
         Print this image? [Y|n] "
    );
    // --margin 5: 174 - 2 * 35 = 104 px
    assert!(
        printer(&["-P", "--margin", "5", "-p", "100px"])
            .contains("shorter than the minimum of 14.7 mm (104 px)")
    );
    // models without a minimum tape length in the device table: length only (Q-103)
    assert_eq!(
        preview_on("PT-D600", &["-P", "-p", "10px"]),
        "label length: 1.4 mm (10 px)\nPrint this image? [Y|n] "
    );
}

/// The preview output on `model` with 12 mm tape, answered with "n".
fn preview_on(model: &str, args: &[&str]) -> String {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    let runner = CliRunner::new()
        .usb(model, &mock)
        .interactive()
        .stdin("n\n");
    runner.invoke(args.iter().copied()).stdout
}

#[test]
fn q_103_minimum_tape_length_per_device() {
    // PT-P700 (flags profile): 24.5 mm, printer default margin 14 dots: 174 - 28 = 146 px
    assert!(preview_on("PT-P700", &["-P", "-p", "10px"]).contains(
        "shorter than the minimum of 20.6 mm (146 px); the printer feeds at least 24.5 mm"
    ));
    // PT-P900Wc: 27 mm at 360 dpi = 383 dots, margin 14 dots: 383 - 28 = 355 px
    assert!(preview_on("PT-P900Wc", &["-P", "-p", "10px"]).contains(
        "shorter than the minimum of 25.0 mm (355 px); the printer feeds at least 27 mm"
    ));
    // PT-E560BT (DM, E28): 24.7 mm = 175 dots, margin 1 dot: 175 - 2 = 173 px
    assert!(preview_on("PT-E560BT", &["-P", "-p", "10px"]).contains(
        "shorter than the minimum of 24.4 mm (173 px); the printer feeds at least 24.7 mm"
    ));
}

#[test]
fn q_98_lengths_once_when_printing_after_the_preview() {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
    let runner = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .interactive()
        .stdin("y\n");
    let outcome = runner.invoke(["-P", "-p", "150px"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(
        outcome.stdout,
        "label length: 21.2 mm (150 px)\nPrint this image? [Y|n] image size (150px x 76px)\n"
    );
}

/// The list, then the prompt; the picture is shown first (FR-EXT-15).
const CLOSE: &str = "Press Enter to close the preview ";

#[test]
fn fr_ext_15_picture_of_symbols() {
    let runner = CliRunner::new().interactive().stdin("\n");
    let list = CliRunner::new().invoke(["--list-symbols", "lock"]);
    for args in [
        &["--list-symbols", "lock", "-P"][..],
        &["-P", "-t", "ignored", "-t", "too", "--list-symbols", "lock"],
    ] {
        let outcome = runner.invoke(args);
        assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""), "{args:?}");
        assert_eq!(outcome.stdout, format!("{}{CLOSE}", list.stdout));
    }
    let large = runner.invoke(["--list-symbols", "lock", "-P", "-s", "8", "-s", "40"]);
    assert_eq!(large.code, 0);
    let heights: Vec<u32> = runner
        .viewer()
        .opened()
        .iter()
        .map(|png| Bitmap::from_png(png).unwrap().height())
        .collect();
    assert_eq!(heights.len(), 3);
    assert!(
        heights[0] == heights[1] && heights[2] > heights[0],
        "{heights:?}"
    );
}

#[test]
fn fr_ext_15_picture_of_all_symbols() {
    let runner = CliRunner::new().interactive().stdin("\n");
    let list = CliRunner::new().invoke(["--list-symbols", "-f"]);
    let outcome = runner.invoke(["--list-symbols", "-f", "-P"]);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    assert_eq!(outcome.stdout, format!("{}{CLOSE}", list.stdout));
    let shown = Bitmap::from_png(&runner.viewer().opened()[0]).unwrap();
    assert!(shown.width() > 5000 && shown.height() > 5000);
    // Q-235: -s counts, an error instead of the list if the picture gets too large
    let outcome = runner.invoke(["--list-symbols", "-f", "-P", "-s", "144"]);
    assert_eq!((outcome.code, outcome.stdout.as_str()), (1, ""));
    assert!(
        outcome
            .stderr
            .starts_with("the picture of 2338 entries is too large: "),
        "{outcome:?}"
    );
}

#[test]
fn fr_ext_15_picture_of_fonts() {
    let list = CliRunner::new().invoke(["--list-fonts", "roboto"]);
    let runner = CliRunner::new().interactive().stdin("\n");
    for args in [
        &["--list-fonts", "roboto", "-P"][..],
        &["--list-fonts", "roboto", "-P", "-t", r"Rack 3 \u03a9"],
        &["--list-fonts", "roboto", "-P", "-s", "auto"],
    ] {
        let outcome = runner.invoke(args);
        assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""), "{args:?}");
        assert_eq!(outcome.stdout, format!("{}{CLOSE}", list.stdout));
    }
    let shown = runner.viewer().opened();
    assert!(shown[0] != shown[1] && shown[0] == shown[2]);
}

#[test]
fn fr_ext_15_errors_before_the_list() {
    let runner = CliRunner::new().interactive().stdin("\n");
    let error = |runner: &CliRunner, args: &[&str]| {
        let outcome = runner.invoke(args);
        assert_eq!((outcome.code, outcome.stdout.as_str()), (1, ""), "{args:?}");
        outcome.stderr
    };
    for args in [&["--list-symbols", "-P"][..], &["--list-symbols", "", "-P"]] {
        assert_eq!(
            error(&runner, args),
            "pt-print: Option --preview requires a word, a group or --force with \
             --list-symbols: Invalid argument\n"
        );
    }
    for extra in [&["-t", "a", "-t", "b"][..], &["-n", "a"], &["-t", r"a\nb"]] {
        let args = [&["--list-fonts", "roboto", "-P"], extra].concat();
        assert_eq!(
            error(&runner, &args),
            "pt-print: Option --text must be given once, with one line, for --list-fonts with \
             --preview: Invalid argument\n"
        );
    }
    let fonts = ["--list-fonts", "roboto", "-P"];
    assert_eq!(
        error(&runner, &[&fonts[..], &["-s", "200"]].concat()),
        "pt-print: invalid value for --font-size: '200'\n"
    );
    assert_eq!(
        error(&runner, &[&fonts[..], &["-t", r"\ud800"]].concat()),
        "pt-print: invalid character '\\ud800'\n"
    );
    assert_eq!(
        error(&runner, &["--list-symbols", "a", "-P"]),
        "too many entries for a picture: 575, the maximum is 300; add a word to the search\n"
    );
    assert_eq!(runner.viewer().opened().len(), 0);

    let viewer = CliRunner::new().interactive();
    assert_eq!(
        error(
            &viewer.var("DISPLAY", "").var("WAYLAND_DISPLAY", ""),
            &fonts
        ),
        "--preview requires a graphical environment\n"
    );
    assert_eq!(
        error(&CliRunner::new().var("DISPLAY", ":0"), &fonts),
        "--preview requires an interactive terminal\n"
    );
    // without -P these options have no effect
    let list = runner.invoke(["--list-fonts", "roboto"]);
    let ignored = runner.invoke(["--list-fonts", "roboto", "-t", "a", "-n", "b", "-s", "200"]);
    assert_eq!(
        (ignored.code, ignored.stdout.as_str()),
        (0, list.stdout.as_str())
    );
}
