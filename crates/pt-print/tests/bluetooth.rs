//! In-process CLI tests with a mocked Bluetooth printer (M5, NFA-14): connection, messages,
//! device profile of `--model`, waiting for the end of printing, exit codes and byte streams.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{CliRunner, Outcome};
use pt_print_protocol::status::error_bit;
use pt_print_protocol::testing::{PRINT_WITH_FEED, STATUS_REQUEST, annotated, fixtures};
use pt_print_transport::mock::MockTransport;
use pt_print_transport::{Clock, TransportError};

const ADDRESS: &str = "EC:79:49:00:11:22";
const CONNECTING: &str = "connecting to EC:79:49:00:11:22 on channel 1\n";

fn ready(mock: &MockTransport, width_mm: u8) {
    mock.respond_after(STATUS_REQUEST, fixtures::ready(width_mm));
}

fn page_completes(mock: &MockTransport) {
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
}

/// Completion of the last page, readable only after its `1A` (models with `P700_INIT` read and
/// discard a status after every `ESC i a`).
fn last_page_completes(mock: &MockTransport) {
    mock.respond_after(PRINT_WITH_FEED, fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
}

fn run(mock: &MockTransport, args: &[&str]) -> (CliRunner, Outcome) {
    let runner = CliRunner::new().bluetooth(mock);
    let outcome = runner.invoke(["-B", ADDRESS].iter().chain(args).copied());
    (runner, outcome)
}

#[track_caller]
fn assert_ok(outcome: &Outcome) {
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fa_bt_01_info() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    let (runner, outcome) = run(&mock, &["--info"]);
    assert_ok(&outcome);
    assert_eq!(outcome.stderr, CONNECTING);
    assert!(
        outcome
            .stdout
            .starts_with("printer has 180 dpi, maximum printing width is 128 px\n"),
        "{outcome:?}"
    );
    assert_eq!(runner.bluetooth_attempts(), [(ADDRESS.to_owned(), 1)]);
    mock.finish().unwrap();
    assert!(mock.is_closed());
}

#[test]
fn fa_bt_01_channel() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    let (runner, outcome) = run(&mock, &["-N", "3", "--info"]);
    assert_ok(&outcome);
    assert_eq!(
        outcome.stderr,
        "connecting to EC:79:49:00:11:22 on channel 3\n"
    );
    assert_eq!(runner.bluetooth_attempts(), [(ADDRESS.to_owned(), 3)]);
}

#[test]
fn fa_bt_01_connect_error_exit_5() {
    let runner = CliRunner::new()
        .bluetooth_failing(TransportError::Io("Host is down (os error 112)".into()));
    let outcome = runner.invoke(["-B", ADDRESS, "-t", "x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            5,
            "connecting to EC:79:49:00:11:22 on channel 1\n\
             could not connect to bluetooth device EC:79:49:00:11:22 on channel 1: \
             Host is down (os error 112)\n"
        )
    );
}

#[test]
fn fa_bt_01_channel_out_of_range_exit_5() {
    let mock = MockTransport::new();
    let (runner, outcome) = run(&mock, &["-N", "300", "--info"]);
    assert_eq!(outcome.code, 5);
    assert!(
        outcome.stderr.ends_with(
            "could not connect to bluetooth device EC:79:49:00:11:22 on channel 300: \
             invalid RFCOMM channel 300\n"
        ),
        "{outcome:?}"
    );
    assert_eq!(runner.bluetooth_attempts(), []);
}

#[test]
fn fa_bt_01_without_bluetooth_support() {
    // CliRunner without a Bluetooth printer uses the connector of builds without Bluetooth
    let outcome = CliRunner::new().invoke(["-B", ADDRESS, "--info"]);
    assert_eq!(outcome.code, 5);
    assert!(
        outcome
            .stderr
            .ends_with("on channel 1: bluetooth support is not available in this build\n"),
        "{outcome:?}"
    );
}

#[test]
fn fa_sts_02_print_waits_for_completion() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    page_completes(&mock);
    let (_, outcome) = run(&mock, &["-p", "4", "-c"]);
    assert_ok(&outcome);
    assert_eq!(outcome.stderr, CONNECTING);
    assert_eq!(outcome.stdout, "image size (13px x 76px)\n");
    mock.finish().unwrap();
    insta::assert_snapshot!(annotated(&mock));
}

#[test]
fn fa_bt_02_model_profile_waits_after_last_copy() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    last_page_completes(&mock);
    let (_, outcome) = run(&mock, &["--model", "pt-p700", "--copies", "2", "-p", "2"]);
    assert_ok(&outcome);
    assert!(
        outcome
            .stdout
            .starts_with("bluetooth support for PT-P700 is untested\n"),
        "{outcome:?}"
    );
    mock.finish().unwrap();
    insta::assert_snapshot!(annotated(&mock));
}

#[test]
fn fa_sts_02_timeout_exit_2() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    let (runner, outcome) = run(&mock, &["--model", "PT-P700", "-p", "2"]);
    assert_eq!(outcome.code, 2, "{outcome:?}");
    assert!(
        outcome
            .stderr
            .ends_with("timeout while waiting for printing to complete\n"),
        "{outcome:?}"
    );
    assert!(runner.clock().now().as_secs() >= 30);
    assert!(mock.is_closed());
}

#[test]
fn fa_sts_02_error_while_printing_exit_2() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::error(error_bit::CUTTER_JAM));
    let (_, outcome) = run(&mock, &["-p", "2"]);
    assert_eq!(outcome.code, 2, "{outcome:?}");
    assert!(outcome.stderr.ends_with("\ncutter jam\n"), "{outcome:?}");
}

#[test]
fn fa_sts_02_chain_does_not_wait() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    let (_, outcome) = run(&mock, &["--model", "PT-P700", "--chain", "-p", "2"]);
    assert_ok(&outcome);
    mock.finish().unwrap();
}

#[test]
fn fa_cut_over_bluetooth_waits() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    last_page_completes(&mock);
    let (_, outcome) = run(&mock, &["--model", "PT-P700", "--cut"]);
    assert_ok(&outcome);
    mock.finish().unwrap();
}

#[test]
fn fa_bt_01_no_status_hints_at_the_channel() {
    // connected, but nothing answers (wrong channel or printer busy; device tests B1, B7, B10)
    let mock = MockTransport::new();
    let (_, outcome) = run(&mock, &["--info"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "connecting to EC:79:49:00:11:22 on channel 1\n\
             timeout (1 sec) while waiting for status response\n\
             ptouch_getstatus() failed\n\
             no status reply on bluetooth channel 1: the printer may use another channel \
             (option -N/--bt-channel) or another program is connected to it\n"
        )
    );
    assert!(mock.is_closed());
}
