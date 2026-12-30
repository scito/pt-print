// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests of the Windows and macOS rules on any host (chapter 18, Q-78): hidden
//! options (V25), Bluetooth over a serial port (`--bt-port`), configuration keys of other
//! platforms, help and messages.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::CliRunner;
use pt_print_core::Platform;
use pt_print_protocol::testing::{STATUS_REQUEST, fixtures};
use pt_print_transport::mock::MockTransport;
use pt_print_transport::{SerialPortInfo, SerialPortKind, TransportError, UsbPortDetails};

fn windows() -> CliRunner {
    CliRunner::new().platform(Platform::Windows)
}

fn macos() -> CliRunner {
    CliRunner::new().platform(Platform::MacOs)
}

#[test]
fn fr_plt_02_bt_port_info() {
    for (runner, port) in [(windows(), "COM5"), (macos(), "/dev/cu.PT-P710BT")] {
        let mock = MockTransport::new();
        mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
        let runner = runner.bluetooth(&mock);
        let outcome = runner.invoke(["--bt-port", port, "--info"]);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        assert_eq!(outcome.stderr, format!("connecting to {port}\n"));
        assert!(
            outcome.stdout.starts_with("printer has 180 dpi"),
            "{outcome:?}"
        );
        assert_eq!(runner.bluetooth_attempts(), [(port.to_owned(), 0)]);
    }
}

#[test]
fn fr_plt_02_bt_port_open_error_exit_5() {
    let outcome = windows()
        .bluetooth_failing(TransportError::NotFound)
        .invoke(["--bt-port", "COM9", "-t", "x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            5,
            "connecting to COM9\ncould not open bluetooth port COM9: device not found\n\
             no serial ports found\n"
        )
    );
}

fn ports() -> Vec<SerialPortInfo> {
    vec![
        SerialPortInfo::new("COM3", SerialPortKind::Other),
        SerialPortInfo::new("COM5", SerialPortKind::Bluetooth),
    ]
}

#[test]
fn q_90_open_error_lists_the_ports() {
    let outcome = windows()
        .serial_ports(Ok(ports()))
        .invoke(["--bt-port", "COM9", "-t", "x"]);
    assert_eq!(outcome.code, 5, "{outcome:?}");
    assert!(
        outcome.stderr.ends_with(
            "could not open bluetooth port COM9: device not found\n\
             available serial ports: COM3, COM5 (bluetooth)\n"
        ),
        "{outcome:?}"
    );
    // No line if the ports cannot be listed; -q keeps errors and the hint.
    let outcome = windows()
        .serial_ports(Err(TransportError::Io("denied".into())))
        .invoke(["-q", "--bt-port", "COM9", "-t", "x"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (5, "could not open bluetooth port COM9: device not found\n")
    );
}

#[test]
fn q_90_list_ports() {
    for runner in [windows(), macos()] {
        let outcome = runner.serial_ports(Ok(ports())).invoke(["--list-ports"]);
        assert_eq!(
            (
                outcome.code,
                outcome.stdout.as_str(),
                outcome.stderr.as_str()
            ),
            (0, "COM3\nCOM5 (bluetooth)\n", "")
        );
    }
    let outcome = macos()
        .serial_ports(Ok(Vec::new()))
        .invoke(["--list-ports"]);
    assert_eq!(
        (outcome.code, outcome.stdout.as_str()),
        (0, "no serial ports found\n")
    );
    let outcome = windows()
        .serial_ports(Err(TransportError::Io("denied".into())))
        .invoke(["--list-ports"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (5, "could not list serial ports: denied\n")
    );
    // Like --list-supported: before every other check, no configuration file.
    let outcome = windows()
        .serial_ports(Ok(ports()))
        .config_path("/no/such/config.toml")
        .invoke(["--list-ports", "-L"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

/// Windows: the direction shows which port to print with (Q-163).
#[test]
fn q_163_list_ports_shows_the_direction() {
    let ports = || {
        Ok(vec![
            SerialPortInfo::new("COM3", SerialPortKind::BluetoothOutgoing),
            SerialPortInfo::new("COM4", SerialPortKind::BluetoothIncoming),
        ])
    };
    let outcome = windows().serial_ports(ports()).invoke(["--list-ports"]);
    assert_eq!(
        (outcome.code, outcome.stdout.as_str()),
        (
            0,
            "COM3 (bluetooth, outgoing)\nCOM4 (bluetooth, incoming)\n"
        )
    );
    let outcome = windows()
        .serial_ports(ports())
        .invoke(["--bt-port", "COM9", "-t", "x"]);
    assert!(
        outcome.stderr.ends_with(
            "available serial ports: COM3 (bluetooth, outgoing), COM4 (bluetooth, incoming)\n"
        ),
        "{outcome:?}"
    );
}

/// `-v`: USB ID, manufacturer and product of USB ports, the address of the paired device of an
/// outgoing Bluetooth port on Windows (FR-EXT-19).
#[test]
fn fr_ext_19_list_ports_verbose() {
    let ports = || {
        let usb = |manufacturer: Option<&str>| {
            Some(UsbPortDetails {
                vendor_id: 0x0403,
                product_id: 0x6001,
                manufacturer: manufacturer.map(str::to_owned),
                product: Some("FT232R USB UART".to_owned()),
            })
        };
        Ok(vec![
            SerialPortInfo::new("COM1", SerialPortKind::Other),
            SerialPortInfo {
                address: Some("EC:79:49:00:11:22".to_owned()),
                ..SerialPortInfo::new("COM3", SerialPortKind::BluetoothOutgoing)
            },
            SerialPortInfo::new("COM4", SerialPortKind::BluetoothIncoming),
            SerialPortInfo {
                usb: usb(Some("FTDI")),
                ..SerialPortInfo::new("COM7", SerialPortKind::Other)
            },
            SerialPortInfo {
                usb: usb(None),
                ..SerialPortInfo::new("COM8", SerialPortKind::Other)
            },
        ])
    };
    let outcome = windows()
        .serial_ports(ports())
        .invoke(["--list-ports", "-v"]);
    assert_eq!(
        (
            outcome.code,
            outcome.stdout.as_str(),
            outcome.stderr.as_str()
        ),
        (
            0,
            "COM1\n\
             COM3 (bluetooth, outgoing)\tEC:79:49:00:11:22\n\
             COM4 (bluetooth, incoming)\n\
             COM7\tusb 0403:6001\tFTDI\tFT232R USB UART\n\
             COM8\tusb 0403:6001\t-\tFT232R USB UART\n",
            ""
        )
    );
    // Without -v as before; -v before the option too.
    let outcome = windows().serial_ports(ports()).invoke(["--list-ports"]);
    assert_eq!(
        outcome.stdout,
        "COM1\nCOM3 (bluetooth, outgoing)\nCOM4 (bluetooth, incoming)\nCOM7\nCOM8\n"
    );
    let outcome = macos().serial_ports(ports()).invoke(["-v", "--list-ports"]);
    assert!(
        outcome.stdout.contains("COM7\tusb 0403:6001\tFTDI"),
        "{outcome:?}"
    );
    // The hint after an error stays short.
    let outcome = windows()
        .serial_ports(ports())
        .invoke(["-v", "--bt-port", "COM9", "-t", "x"]);
    assert!(
        outcome.stderr.ends_with(
            "available serial ports: COM1, COM3 (bluetooth, outgoing), \
             COM4 (bluetooth, incoming), COM7, COM8\n"
        ),
        "{outcome:?}"
    );
}

/// The incoming port of a paired printer is refused before it is opened (Q-164).
#[test]
fn q_164_incoming_port_is_refused() {
    let mock = MockTransport::new();
    for port in ["COM4", "com4", r"\\.\COM4"] {
        let runner = windows().bluetooth(&mock).serial_ports(Ok(vec![
            SerialPortInfo::new("COM3", SerialPortKind::BluetoothOutgoing),
            SerialPortInfo::new("COM4", SerialPortKind::BluetoothIncoming),
        ]));
        let outcome = runner.invoke(["--bt-port", port, "--info"]);
        assert_eq!(
            (outcome.code, outcome.stderr.as_str()),
            (
                5,
                format!(
                    "connecting to {port}\n\
                     could not open bluetooth port {port}: incoming port, use the outgoing port\n\
                     available serial ports: COM3 (bluetooth, outgoing), \
                     COM4 (bluetooth, incoming)\n"
                )
                .as_str()
            )
        );
        assert_eq!(runner.bluetooth_attempts(), Vec::new());
    }
    assert_eq!(mock.written(), Vec::<u8>::new());
}

/// A port that does not accept the status request gives the hint and the port list (Q-164).
#[test]
fn q_164_write_timeout_gives_the_no_status_hint() {
    let mock = MockTransport::new();
    mock.fail_writes(TransportError::Timeout);
    let outcome = windows()
        .bluetooth(&mock)
        .serial_ports(Ok(ports()))
        .invoke(["--bt-port", "COM3", "--info"]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome.stderr.ends_with(
            "read error: timeout\nptouch_getstatus() failed\nno status reply on bluetooth port \
             COM3: the port may belong to another device or another program is connected to the \
             printer\navailable serial ports: COM3, COM5 (bluetooth)\n"
        ),
        "{outcome:?}"
    );
}

#[test]
fn fr_plt_02_bt_port_without_status_hint() {
    let mock = MockTransport::new();
    let outcome = macos()
        .bluetooth(&mock)
        .invoke(["--bt-port", "/dev/cu.X", "--info"]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome.stderr.ends_with(
            "ptouch_getstatus() failed\nno status reply on bluetooth port /dev/cu.X: the port \
             may belong to another device or another program is connected to the printer\n\
             no serial ports found\n"
        ),
        "{outcome:?}"
    );
}

#[test]
fn q_90_no_status_lists_the_ports() {
    let mock = MockTransport::new();
    let outcome = macos()
        .bluetooth(&mock)
        .serial_ports(Ok(vec![SerialPortInfo::new(
            "/dev/cu.PT-P710BT",
            SerialPortKind::Bluetooth,
        )]))
        .invoke(["--bt-port", "/dev/cu.X", "--info"]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome.stderr.ends_with(
            "connected to the printer\navailable serial ports: /dev/cu.PT-P710BT (bluetooth)\n"
        ),
        "{outcome:?}"
    );
}

#[test]
fn v25_options_of_other_platforms() {
    windows()
        .invoke(["-L", "x"])
        .assert_einval("Option --lp is not supported on this platform");
    // On macOS, -B is --bt-port (Q-124); the long name of Linux is hidden.
    macos()
        .invoke(["--bt-address", "EC:79:49:00:11:22", "x"])
        .assert_einval("Option --bt-address is not supported on this platform");
    CliRunner::new()
        .invoke(["--bt-port", "COM5", "x"])
        .assert_einval("Option --bt-port is not supported on this platform");
    CliRunner::new()
        .invoke(["--list-ports"])
        .assert_einval("Option --list-ports is not supported on this platform");
    let help = CliRunner::new().invoke(["--help"]).stdout;
    assert!(!help.contains("--list-ports"));
}

#[test]
fn fr_plt_04_no_lp_on_windows() {
    let help = windows().invoke(["--help"]).stdout;
    assert!(!help.contains("--lp"), "{help}");
    assert!(help.contains("--bt-port") && !help.contains("--bt-channel"));
    assert!(macos().invoke(["--help"]).stdout.contains("--lp-options"));
    let usage = windows().invoke(["--usage"]).stdout;
    assert!(!usage.contains("--lp") && !usage.contains("-L"), "{usage}");
}

#[test]
fn fr_plt_04_config_lp_ignored_on_windows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(
        &path,
        "transport = \"lp\"\nlp-dpi = 300\nbt-address = \"EC:79:49:00:11:22\"\n",
    )
    .unwrap();
    // Linux: the lp transport of the file counts for V10
    let outcome = CliRunner::new().config_path(&path).invoke(["--info"]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    // Windows: lp and bt-address are ignored, USB is used: no printer
    let outcome = windows().config_path(&path).invoke(["--info"]);
    assert_eq!(outcome.code, 5, "{outcome:?}");
    assert!(
        outcome.stderr.starts_with("No P-Touch printer found"),
        "{outcome:?}"
    );
}

#[test]
fn fr_plt_05_messages_name_the_platform_options() {
    windows()
        .invoke(["-U", "--bt-port", "COM5", "x"])
        .assert_einval("Options --usb and --bt-port are mutually exclusive");
    macos()
        .invoke(["--model", "PT-P750W", "x"])
        .assert_einval("Option --model requires --bt-port");
    let help = windows().invoke(["--help"]).stdout;
    assert!(help.contains(r"%APPDATA%\pt-print\config.toml"), "{help}");
    let help = macos().invoke(["--help"]).stdout;
    assert!(
        help.contains("~/Library/Application Support/pt-print/config.toml"),
        "{help}"
    );
}
