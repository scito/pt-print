// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests with a mocked Bluetooth printer (M5, NFR-14): connection, messages,
//! device profile of `--model`, waiting for the end of printing, exit codes and byte streams.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fmt::Write as _;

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

/// Completion of a page, readable only after its `1A` (models with `P700_INIT` read and
/// discard a status after every `ESC i a`).
fn page_completes_after_1a(mock: &MockTransport) {
    mock.respond_after(PRINT_WITH_FEED, fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
}

/// `-B` on the fixed channel 1 (FR-BT-01); without `-N` the channel is searched (FR-BT-03).
fn run(mock: &MockTransport, args: &[&str]) -> (CliRunner, Outcome) {
    let runner = CliRunner::new().bluetooth(mock);
    let outcome = runner.invoke(["-B", ADDRESS, "-N", "1"].iter().chain(args).copied());
    (runner, outcome)
}

#[track_caller]
fn assert_ok(outcome: &Outcome) {
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fr_bt_01_info() {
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
fn fr_bt_01_channel() {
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
fn fr_bt_01_connect_error_exit_5() {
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
fn fr_bt_01_channel_out_of_range_exit_5() {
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
fn fr_bt_01_without_bluetooth_support() {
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
fn fr_sts_02_print_waits_for_completion() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    page_completes(&mock);
    let (_, outcome) = run(&mock, &["-p", "4px", "-c"]);
    assert_ok(&outcome);
    assert_eq!(outcome.stderr, CONNECTING);
    assert_eq!(
        outcome.stdout,
        "label length: 1.8 mm (13 px)\n\
         note: label is shorter than the minimum of 20.6 mm (146 px); the printer feeds at least \
         24.5 mm of tape, margins included\n\
         image size (13px x 76px)\n"
    );
    mock.finish().unwrap();
    insta::assert_snapshot!(annotated(&mock));
}

#[test]
fn fr_bt_02_model_profile_waits_after_every_copy() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    page_completes_after_1a(&mock);
    page_completes_after_1a(&mock);
    let (_, outcome) = run(&mock, &["--model", "pt-p700", "--copies", "2", "-p", "2px"]);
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

/// Q-265: an error of the last page is reported, whatever the pages before it completed.
#[test]
fn fr_sts_02_error_on_a_later_page_without_reference() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    page_completes_after_1a(&mock);
    page_completes_after_1a(&mock);
    mock.respond_after(PRINT_WITH_FEED, fixtures::phase_printing());
    mock.respond(fixtures::error(error_bit::NO_MEDIA));
    let args = ["-v", "--model", "PT-D460BT", "--copies", "3", "-p", "2px"];
    let (_, outcome) = run(&mock, &args);
    assert_eq!(outcome.code, 2, "{outcome:?}");
    assert!(outcome.stderr.contains("no media"), "{outcome:?}");
    assert!(
        outcome.stdout.contains("printed copy 2 of 3"),
        "{outcome:?}"
    );
    assert!(!outcome.stdout.contains("copy 3 of 3"), "{outcome:?}");
    mock.finish().unwrap();
}

#[test]
fn fr_sts_02_timeout_exit_2() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    let (runner, outcome) = run(&mock, &["--model", "PT-P700", "-p", "2px"]);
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
fn fr_sts_02_error_while_printing_exit_2() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::error(error_bit::CUTTER_JAM));
    let (_, outcome) = run(&mock, &["-p", "2px"]);
    assert_eq!(outcome.code, 2, "{outcome:?}");
    assert!(outcome.stderr.ends_with("\ncutter jam\n"), "{outcome:?}");
}

/// FR-USB-03: the message names what is wrong with the status.
#[test]
fn fr_sts_02_invalid_status_while_printing_exit_2() {
    for (reply, message) in [
        (fixtures::invalid_header(), "invalid status header"),
        (
            fixtures::short_16(),
            "read error: got 16 instead of 32 bytes",
        ),
    ] {
        let mock = MockTransport::new();
        ready(&mock, 12);
        mock.respond(fixtures::phase_printing());
        mock.respond(reply);
        let (_, outcome) = run(&mock, &["-p", "2px"]);
        assert_eq!(outcome.code, 2, "{outcome:?}");
        let end = format!("\n{message}\n");
        assert!(outcome.stderr.ends_with(&end), "{outcome:?}");
    }
}

#[test]
fn fr_sts_02_chain_waits_on_reference_models() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    page_completes(&mock);
    let (_, outcome) = run(&mock, &["--chain", "-p", "2px"]);
    assert_ok(&outcome);
    mock.finish().unwrap();
}

#[test]
fn fr_sts_02_chain_does_not_wait_without_reference() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    let (_, outcome) = run(&mock, &["--model", "PT-P700", "--chain", "-p", "2px"]);
    assert_ok(&outcome);
    mock.finish().unwrap();
}

#[test]
fn fr_cut_over_bluetooth_waits() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    page_completes_after_1a(&mock);
    let (_, outcome) = run(&mock, &["--model", "PT-P700", "--cut"]);
    assert_ok(&outcome);
    mock.finish().unwrap();
}

#[test]
fn fr_bt_01_no_status_hints_at_the_channel() {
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

/// The found channel answers the probe and the status request of the run (FR-BT-03).
fn found(printer: &MockTransport) {
    ready(printer, 12);
    ready(printer, 12);
}

fn refused() -> TransportError {
    TransportError::Refused("Connection refused (os error 111)".into())
}

fn connecting(channels: std::ops::RangeInclusive<u32>) -> String {
    channels.fold(String::new(), |mut text, channel| {
        let _ = writeln!(text, "connecting to {ADDRESS} on channel {channel}");
        text
    })
}

#[test]
fn fr_bt_03_auto_finds_the_channel() {
    // channel 1 connects but stays silent (device test B1), the printer is on channel 2
    let silent = MockTransport::new();
    let printer = MockTransport::new();
    found(&printer);
    let runner = CliRunner::new().bluetooth_channels(Ok(&silent), &[(2, Ok(&printer))]);
    let outcome = runner.invoke(["-B", ADDRESS, "-N", "auto", "--info"]);
    assert_ok(&outcome);
    assert_eq!(
        outcome.stderr,
        format!("{}found printer on channel 2\n", connecting(1..=2))
    );
    assert_eq!(
        runner.bluetooth_attempts(),
        [(ADDRESS.to_owned(), 1), (ADDRESS.to_owned(), 2)]
    );
    assert!(
        outcome.stdout.starts_with("printer has 180 dpi"),
        "{outcome:?}"
    );
    assert!(printer.is_closed());
}

#[test]
fn fr_bt_03_auto_is_the_default() {
    // Q-63: without -N and bt-channel the channel is searched
    let silent = MockTransport::new();
    let printer = MockTransport::new();
    found(&printer);
    let runner = CliRunner::new().bluetooth_channels(Ok(&silent), &[(2, Ok(&printer))]);
    let outcome = runner.invoke(["-B", ADDRESS, "--info"]);
    assert_ok(&outcome);
    assert_eq!(
        outcome.stderr,
        format!("{}found printer on channel 2\n", connecting(1..=2))
    );
}

#[test]
fn fr_bt_03_auto_skips_refused_channels() {
    let printer = MockTransport::new();
    found(&printer);
    let runner = CliRunner::new().bluetooth_channels(Err(refused()), &[(5, Ok(&printer))]);
    let outcome = runner.invoke(["-B", ADDRESS, "--bt-channel", "auto", "--info"]);
    assert_ok(&outcome);
    assert_eq!(
        outcome.stderr,
        format!("{}found printer on channel 5\n", connecting(1..=5))
    );
}

#[test]
fn fr_bt_03_auto_stops_when_the_device_is_unreachable() {
    let runner = CliRunner::new().bluetooth_channels(
        Err(refused()),
        &[(
            3,
            Err(TransportError::Io("Host is down (os error 112)".into())),
        )],
    );
    let outcome = runner.invoke(["-B", ADDRESS, "-N", "auto", "-t", "x"]);
    assert_eq!(
        (outcome.code, outcome.stderr),
        (
            5,
            format!(
                "{}could not connect to bluetooth device {ADDRESS} on channel 3: Host is down \
                 (os error 112)\n",
                connecting(1..=3)
            )
        )
    );
    assert_eq!(runner.bluetooth_attempts().len(), 3);
}

#[test]
fn fr_bt_03_auto_no_channel_answers() {
    // silent, refused or another service with a strange reply
    let silent = MockTransport::new();
    let other = MockTransport::new();
    other.respond_after(STATUS_REQUEST, vec![0x41; 32]);
    let runner =
        CliRunner::new().bluetooth_channels(Ok(&silent), &[(2, Err(refused())), (3, Ok(&other))]);
    // --timeout 0 would wait forever: the search waits 1 s per channel (Q-80)
    let outcome = runner.invoke(["-B", ADDRESS, "-N", "auto", "--timeout", "0", "--info"]);
    assert_eq!(
        (outcome.code, outcome.stderr),
        (
            1,
            format!(
                "{}no status reply on any bluetooth channel (1-30): the printer may be busy or \
                 another program is connected to it\n",
                connecting(1..=30)
            )
        )
    );
    assert_eq!(runner.bluetooth_attempts().len(), 30);
    assert!(silent.is_closed());
}

#[test]
fn fr_bt_03_auto_debug_shows_every_probe() {
    let silent = MockTransport::new();
    let printer = MockTransport::new();
    found(&printer);
    let runner = CliRunner::new().bluetooth_channels(Ok(&silent), &[(2, Ok(&printer))]);
    let outcome = runner.invoke(["-B", ADDRESS, "-N", "auto", "--debug", "--info"]);
    assert_ok(&outcome);
    // init and status request on both channels, the status once found and once in the run
    assert!(
        outcome.stdout.matches("debug: ").count() >= 10,
        "{outcome:?}"
    );
}

#[test]
fn fr_bt_03_invalid_values() {
    for value in ["0", "Auto", "auto1", "-1"] {
        let outcome = CliRunner::new().invoke(["-B", ADDRESS, "-N", value, "x"]);
        assert_eq!(
            (outcome.code, outcome.stderr),
            (
                1,
                format!("pt-print: invalid value for --bt-channel: '{value}'\n")
            ),
            "{value}"
        );
    }
}

fn paired_devices(devices: &[(&str, &str)]) -> Vec<pt_print_transport::PairedDevice> {
    let device = |&(address, name): &(&str, &str)| pt_print_transport::PairedDevice {
        address: address.into(),
        name: name.into(),
    };
    devices.iter().map(device).collect()
}

fn paired(devices: &[(&str, &str)]) -> CliRunner {
    CliRunner::new().paired(Ok(paired_devices(devices)))
}

#[test]
fn fr_ext_14_list_of_paired_printers() {
    let phone = ("00:11:22:33:44:55", "My phone");
    let runner = paired(&[
        phone,
        ("EC:79:49:00:11:22", "PT-P710BT1234"),
        ("EC:79:49:00:11:23", "PT-P900W5678"),
    ]);
    // immediately, before all checks and without a connection
    for args in [
        &["--list-bluetooth"][..],
        &["--copies", "-3", "-U", "-L", "--list-bluetooth", "text"],
    ] {
        let outcome = runner.invoke(args);
        assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""), "{args:?}");
        assert_eq!(
            outcome.stdout,
            "EC:79:49:00:11:22\tPT-P710BT1234\nEC:79:49:00:11:23\tPT-P900W5678\n"
        );
    }
    assert_eq!(runner.bluetooth_attempts().len(), 0);
    for devices in [&[][..], &[phone]] {
        let outcome = paired(devices).invoke(["--list-bluetooth"]);
        assert_eq!((outcome.code, outcome.stdout.as_str()), (5, ""));
        assert_eq!(outcome.stderr, "No paired P-Touch printer found\n");
    }
}

/// FR-EXT-19: with `-v` the state of every printer from BlueZ, without a connection; nothing more
/// for one whose state cannot be read.
#[test]
fn fr_ext_19_list_of_paired_printers_verbose() {
    let state = |connected, trusted, serial_port| pt_print_transport::PairedState {
        connected,
        trusted,
        serial_port,
    };
    let runner = paired(&[
        ("EC:79:49:00:11:22", "PT-P710BT1234"),
        ("EC:79:49:00:11:23", "PT-P900W5678"),
        ("EC:79:49:00:11:24", "PT-E560BT1"),
    ])
    .paired_state("EC:79:49:00:11:22", state(false, true, true))
    .paired_state("EC:79:49:00:11:23", state(true, false, false));
    let outcome = runner.invoke(["--list-bluetooth", "-v"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (0, ""),
        "{outcome:?}"
    );
    assert_eq!(
        outcome.stdout,
        "EC:79:49:00:11:22\tPT-P710BT1234\tnot connected\ttrusted\tserial port\n\
         EC:79:49:00:11:23\tPT-P900W5678\tconnected\tnot trusted\tno serial port\n\
         EC:79:49:00:11:24\tPT-E560BT1\n"
    );
    assert_eq!(runner.bluetooth_attempts().len(), 0);
}

#[test]
fn fr_ext_14_bluetooth_not_available() {
    let error = TransportError::Io("bluetoothctl command not found".into());
    let outcome = CliRunner::new()
        .paired(Err(error))
        .invoke(["--list-bluetooth"]);
    assert_eq!((outcome.code, outcome.stdout.as_str()), (5, ""));
    assert_eq!(
        outcome.stderr,
        "cannot list Bluetooth devices: bluetoothctl command not found\n"
    );
}

#[test]
fn fr_ext_14_linux_only() {
    use pt_print_core::Platform;
    for platform in [Platform::Windows, Platform::MacOs] {
        let runner = CliRunner::new().platform(platform);
        runner.invoke(["--list-bluetooth"]).assert_validation(
            "Option --list-bluetooth is not supported on this platform",
            "Invalid argument",
        );
        let help = runner.invoke(["--help"]).stdout;
        assert!(!help.contains("--list-bluetooth"));
    }
    let help = CliRunner::new().invoke(["--help"]).stdout;
    assert!(help.contains("--list-bluetooth"));
}

/// `-B auto` with these paired devices; the printer answers `--info` through a mock.
fn auto(devices: &[(&str, &str)], args: &[&str]) -> (CliRunner, Outcome) {
    let mock = MockTransport::new();
    // twice: the channel search asks for the status too
    ready(&mock, 12);
    ready(&mock, 12);
    let runner = CliRunner::new()
        .bluetooth(&mock)
        .paired(Ok(paired_devices(devices)));
    let outcome = runner.invoke(args.iter().copied());
    (runner, outcome)
}

const PHONE: (&str, &str) = ("00:11:22:33:44:55", "My phone");

#[test]
fn fr_ext_16_the_only_paired_printer() {
    let devices = [PHONE, (ADDRESS, "PT-P710BT1234")];
    // `-N auto` works on the address found; `a` as every fixed word (FR-CLI-10)
    for args in [
        &["-B", "auto", "-N", "1", "--info"][..],
        &["--bt-address", "auto", "--info"],
        &["-B", "a", "--info"],
    ] {
        let (runner, outcome) = auto(&devices, args);
        assert_ok(&outcome);
        assert!(outcome.stderr.starts_with(CONNECTING), "{outcome:?}");
        assert_eq!(runner.bluetooth_attempts(), [(ADDRESS.to_owned(), 1)]);
    }
}

#[test]
fn fr_ext_16_model_from_the_name() {
    let devices = [(ADDRESS, "PT-P900Wc5678")];
    let untested = |model: &str| format!("bluetooth support for {model} is untested\n");
    let (_, outcome) = auto(&devices, &["-B", "auto", "-N", "1", "--info"]);
    assert_ok(&outcome);
    assert!(
        outcome.stdout.contains("printer has 360 dpi"),
        "{outcome:?}"
    );
    assert!(
        outcome.stdout.contains(&untested("PT-P900Wc")),
        "{outcome:?}"
    );
    // --model takes precedence
    let args = ["-B", "auto", "-N", "1", "--model", "PT-P750W", "--info"];
    let (_, outcome) = auto(&devices, &args);
    assert_ok(&outcome);
    assert!(
        outcome.stdout.contains("printer has 180 dpi"),
        "{outcome:?}"
    );
    assert!(
        outcome.stdout.contains(&untested("PT-P750W")),
        "{outcome:?}"
    );
    // an address does not look at the name
    let (_, outcome) = auto(&devices, &["-B", ADDRESS, "-N", "1", "--info"]);
    assert!(
        outcome.stdout.contains("printer has 180 dpi"),
        "{outcome:?}"
    );
}

#[test]
fn fr_ext_16_model_that_is_not_supported() {
    let (runner, outcome) = auto(&[(ADDRESS, "PT-E550W1234")], &["-B", "auto", "x"]);
    assert_eq!(outcome.code, 5);
    assert_eq!(
        outcome.stderr,
        "Unfortunately, that printer currently is unsupported (it has a different raster data \
         transfer)\n"
    );
    assert_eq!(runner.bluetooth_attempts().len(), 0);
}

#[test]
fn fr_ext_16_none_or_several_printers() {
    let several = [
        (ADDRESS, "PT-P710BT1234"),
        PHONE,
        ("EC:79:49:00:11:23", "PT-P900W5678"),
    ];
    for (devices, error) in [
        (&[PHONE][..], "No paired P-Touch printer found\n"),
        (
            &several,
            "several paired P-Touch printers found, choose one with -B <MAC>:\n\
             EC:79:49:00:11:22\tPT-P710BT1234\nEC:79:49:00:11:23\tPT-P900W5678\n",
        ),
    ] {
        let (runner, outcome) = auto(devices, &["-B", "auto", "x"]);
        assert_eq!(
            (
                outcome.code,
                outcome.stdout.as_str(),
                outcome.stderr.as_str()
            ),
            (5, "", error)
        );
        assert_eq!(runner.bluetooth_attempts().len(), 0);
    }
    let outcome = CliRunner::new()
        .paired(Err(TransportError::Io("reason".into())))
        .invoke(["-B", "auto", "x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (5, "cannot list Bluetooth devices: reason\n")
    );
}

#[test]
fn fr_ext_16_configuration_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.toml");
    for text in [
        "transport = \"bluetooth\"\n",
        "transport = \"bluetooth\"\nbt-address = \"auto\"\n",
    ] {
        std::fs::write(&file, text).unwrap();
        let args = ["--config", file.to_str().unwrap(), "--info"];
        let (_, outcome) = auto(&[(ADDRESS, "PT-P710BT1234")], &args);
        assert_ok(&outcome);
        assert!(outcome.stderr.starts_with(CONNECTING), "{outcome:?}");
    }
}
