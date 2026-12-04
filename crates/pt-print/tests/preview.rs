//! In-process CLI tests of `-P` with a mocked image viewer (FA-PRV-01, Q-64).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};

use common::{CliRunner, Outcome};
use pt_print_protocol::testing::{STATUS_REQUEST, fixtures};
use pt_print_render::Bitmap;
use pt_print_transport::mock::MockTransport;

const QUESTION: &str = "Print this image? [Y|n] ";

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
fn fa_prv_01_confirmed_writes() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CliRunner::new().interactive().stdin("y\n");
    let (outcome, file) = write(&runner, dir.path());
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (0, ""),
        "{outcome:?}"
    );
    assert!(outcome.stdout.starts_with(QUESTION), "{outcome:?}");
    assert!(outcome.stdout.contains("requires"), "{outcome:?}");
    // the viewer got the same image that was written
    assert_eq!(runner.viewer().opened(), [std::fs::read(&file).unwrap()]);
}

#[test]
fn fa_prv_01_enter_and_y_confirm() {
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
            (1, QUESTION, "aborted\n"),
            "{answer:?}"
        );
        assert!(!file.exists());
    }
}

#[test]
fn fa_prv_01_not_a_terminal() {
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
fn fa_prv_01_no_graphical_environment() {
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
fn fa_prv_01_viewer_fails() {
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
fn fa_prv_01_lp_shows_the_unrotated_image() {
    let runner = CliRunner::new().interactive().stdin("y\n");
    let outcome = runner.invoke(["-P", "-L", "-p", "10px"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(
        outcome.stdout,
        format!("{QUESTION}request id is PT-12 (1 file(s))\n")
    );
    let shown = Bitmap::from_png(&runner.viewer().opened()[0]).unwrap();
    let spooled = Bitmap::from_png(&runner.spooler().jobs()[0].png).unwrap();
    assert_eq!(shown.height(), 203);
    assert_eq!(shown.rotate_clockwise(), spooled);
    // declined: lp is not called
    let runner = CliRunner::new().interactive().stdin("n\n");
    assert_eq!(runner.invoke(["-P", "-L", "-p", "10px"]).code, 1);
    assert_eq!(runner.spooler().jobs(), []);
}

#[test]
fn fa_prv_01_printer_declined_prints_nothing() {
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
            QUESTION,
            "PT-P710BT found on USB bus 1, device 7\naborted\n"
        )
    );
    let shown = Bitmap::from_png(&runner.viewer().opened()[0]).unwrap();
    assert_eq!(shown.height(), 76);
    // only invalidate, initialize and the status request: no raster data
    mock.finish().unwrap();
    insta::assert_snapshot!(pt_print_protocol::testing::annotated(&mock));
}

#[test]
fn fa_prv_01_checks_before_the_printer_is_opened() {
    let mock = MockTransport::new();
    let runner = CliRunner::new().usb("PT-P710BT", &mock).stdin("y\n");
    let outcome = runner.invoke(["-P", "-p", "10px"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (1, "--preview requires an interactive terminal\n")
    );
    // the printer is not even opened
    assert_eq!(mock.written(), []);
    assert!(!outcome.stderr.contains("found on USB"));
}

#[test]
fn fa_cfg_03_preview_from_the_config_file_and_no_preview() {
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
