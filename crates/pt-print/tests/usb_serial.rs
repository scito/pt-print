// SPDX-License-Identifier: GPL-3.0-only
//! FR-EXT-02 (M9.7, Q-112): `--usb-serial` (alias `--serial`) selects the USB printer by its
//! serial number, `--list-connected-usb` lists the printers with their serial numbers; the found
//! line names the serial number (FR-USB-01).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::CliRunner;
use pt_print_core::Platform;
use pt_print_protocol::device::find_by_name;
use pt_print_protocol::testing::{STATUS_REQUEST, fixtures};
use pt_print_transport::mock::{MockDiscovery, MockTransport};
use pt_print_transport::{TransportError, UsbDeviceInfo};

fn usb(model: &str, address: u8, serial: Option<&str>) -> UsbDeviceInfo {
    let device = find_by_name(model)
        .or_else(|| pt_print_protocol::DEVICES.iter().find(|d| d.name == model))
        .expect("model in the device table");
    let info = MockDiscovery::brother(device.product_id, address);
    match serial {
        Some(serial) => info.with_serial(serial),
        None => info,
    }
}

/// Whether the program sent anything to `mock`, i.e. opened that printer.
fn used(mock: &MockTransport) -> bool {
    !mock.written().is_empty()
}

fn ready() -> MockTransport {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    mock
}

/// Two PT-P710BT: `A1` on device 7 and `000F1Z401370` on device 8.
fn two_printers() -> (MockDiscovery, MockTransport, MockTransport) {
    let (first, second) = (ready(), ready());
    let discovery = MockDiscovery::new()
        .with_device(usb("PT-P710BT", 7, Some("A1")), first.clone())
        .with_device(usb("PT-P710BT", 8, Some("000F1Z401370")), second.clone());
    (discovery, first, second)
}

#[test]
fn fr_usb_01_found_line_names_the_serial() {
    let (discovery, _, _) = two_printers();
    let outcome = CliRunner::new().discovery(discovery).invoke(["--info"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(
        outcome.stderr,
        "PT-P710BT found on USB bus 1, device 7, serial A1\n"
    );
}

#[test]
fn fr_ext_02_selects_the_printer_by_serial() {
    for option in ["--usb-serial", "--serial"] {
        let (discovery, first, second) = two_printers();
        let outcome =
            CliRunner::new()
                .discovery(discovery)
                .invoke([option, "000F1Z401370", "--info"]);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        // As C: every checked printer gets its line (Q-112 (4)).
        assert_eq!(
            outcome.stderr,
            "PT-P710BT found on USB bus 1, device 7, serial A1\n\
             PT-P710BT found on USB bus 1, device 8, serial 000F1Z401370\n"
        );
        assert!(!used(&first));
        assert!(used(&second));
    }
}

#[test]
fn fr_ext_02_case_is_ignored() {
    let (discovery, _, second) = two_printers();
    let outcome =
        CliRunner::new()
            .discovery(discovery)
            .invoke(["--usb-serial", "000f1z401370", "--info"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(used(&second));
}

#[test]
fn fr_ext_02_no_printer_with_this_serial() {
    let (discovery, first, second) = two_printers();
    let outcome = CliRunner::new()
        .discovery(discovery.with_device(usb("PT-P700", 9, None), ready()))
        .invoke(["--usb-serial", "XYZ", "-t", "x"]);
    assert_eq!(outcome.code, 5, "{outcome:?}");
    assert!(
        outcome.stderr.ends_with(
            "PT-P700 found on USB bus 1, device 9, serial -\n\
             No P-Touch printer with serial XYZ found\n"
        ),
        "{outcome:?}"
    );
    assert!(!used(&first) && !used(&second));
}

#[test]
fn fr_ext_02_serial_checked_before_plite() {
    // Q-112 (3): another printer in P-Lite mode does not end the search.
    let wanted = ready();
    let discovery = MockDiscovery::new()
        .with_device(
            usb("PT-P700 (PLite Mode)", 6, Some("P1")),
            MockTransport::new(),
        )
        .with_device(usb("PT-P710BT", 7, Some("S2")), wanted.clone());
    let outcome =
        CliRunner::new()
            .discovery(discovery.clone())
            .invoke(["--usb-serial", "S2", "--info"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(used(&wanted));
    // The matching printer in P-Lite mode is an error as in FR-USB-01.
    let outcome = CliRunner::new()
        .discovery(discovery)
        .invoke(["--usb-serial", "P1", "--info"]);
    assert_eq!(outcome.code, 5, "{outcome:?}");
    assert!(
        outcome
            .stderr
            .contains("Printer is in P-Lite Mode, which is unsupported"),
        "{outcome:?}"
    );
}

#[test]
fn fr_ext_02_png_with_the_tape_width_of_the_selected_printer() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("x.png");
    let (discovery, first, second) = two_printers();
    let outcome = CliRunner::new().discovery(discovery).invoke([
        "--usb-serial",
        "000F1Z401370",
        "-w",
        file.to_str().unwrap(),
        "-t",
        "x",
    ]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(!used(&first) && used(&second));
}

#[test]
fn fr_ext_02_list_connected() {
    let discovery = MockDiscovery::new()
        .with_device(usb("PT-P710BT", 7, Some("000F1Z401370")), ready())
        .with_device(
            UsbDeviceInfo {
                vendor_id: 0x1234,
                product_id: 1,
                bus: 1,
                address: 3,
                serial: Some("other".into()),
                access: None,
            },
            MockTransport::new(),
        )
        .with_device(usb("PT-P700", 8, None), ready())
        .with_device(usb("PT-P700 (PLite Mode)", 9, Some("P1")), ready())
        .with_device(usb("PT-E550W", 10, Some("E1")), ready());
    let outcome =
        CliRunner::new()
            .discovery(discovery)
            .invoke(["--list-connected", "-t", "ignored"]); // the alias (Q-124)
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(outcome.stderr, "");
    assert_eq!(
        outcome.stdout,
        "PT-P710BT\tserial 000F1Z401370\t(USB bus 1, device 7)\n\
         PT-P700\tserial -\t(USB bus 1, device 8)\n\
         PT-P700 (PLite Mode)\tserial P1\t(USB bus 1, device 9) - in P-Lite mode, unsupported\n\
         PT-E550W\tserial E1\t(USB bus 1, device 10) - unsupported\n"
    );
}

/// FR-EXT-19: with `-v` the USB ID and, where it was checked (Linux), the access.
#[test]
fn fr_ext_19_list_connected_verbose() {
    let discovery = MockDiscovery::new()
        .with_device(usb("PT-P710BT", 7, Some("S1")).with_access(true), ready())
        .with_device(usb("PT-P700", 8, None).with_access(false), ready())
        .with_device(usb("PT-E550W", 10, None), ready());
    let outcome = CliRunner::new()
        .discovery(discovery)
        .invoke(["--list-connected-usb", "-v"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (0, ""),
        "{outcome:?}"
    );
    assert_eq!(
        outcome.stdout,
        "PT-P710BT\tserial S1\t(USB bus 1, device 7)\t04f9:20af\taccess ok\n\
         PT-P700\tserial -\t(USB bus 1, device 8)\t04f9:2061\tno access, see the udev rule in \
         the README\n\
         PT-E550W\tserial -\t(USB bus 1, device 10) - unsupported\t04f9:2060\n"
    );
    // -q with -v (V58)
    CliRunner::new()
        .invoke(["--list-connected-usb", "-q", "-v"])
        .assert_einval("Options --quiet and --verbose can't be used together");
}

#[test]
fn fr_ext_02_list_connected_on_windows() {
    let mut info = usb("PT-P710BT", 1, Some("000f1z401370"));
    info.bus = 0;
    let discovery = MockDiscovery::new().with_device(info, ready());
    let runner = || CliRunner::new().platform(Platform::Windows);
    let outcome = runner()
        .discovery(discovery.clone())
        .invoke(["--list-connected-usb"]);
    assert_eq!(
        outcome.stdout, "PT-P710BT\tserial 000f1z401370\t(USB)\n",
        "{outcome:?}"
    );
    let outcome = runner().discovery(discovery).invoke(["--info"]);
    assert_eq!(
        outcome.stderr,
        "PT-P710BT found on USB, serial 000f1z401370\n"
    );
}

#[test]
fn fr_ext_02_list_connected_without_printer() {
    let outcome = CliRunner::new().invoke(["--list-connected-usb"]);
    assert_eq!(
        (
            outcome.code,
            outcome.stdout.as_str(),
            outcome.stderr.as_str()
        ),
        (
            5,
            "",
            "No P-Touch printer found on USB (remember to put switch to position E)\n"
        )
    );
    let outcome = CliRunner::new()
        .discovery(MockDiscovery::new().failing(TransportError::Io("no usbfs".into())))
        .invoke(["--list-connected-usb"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (5, "cannot list USB devices: no usbfs\n"),
        "{outcome:?}"
    );
}

#[test]
fn v28_only_with_usb() {
    let message = "Option --usb-serial can only be used with --usb";
    let run = |args: &[&str]| CliRunner::new().invoke(args.iter().copied());
    run(&["--usb-serial", "A1", "-L", "-t", "x"]).assert_einval(message);
    run(&["--usb-serial", "A1", "-B", "EC:79:49:12:34:56", "-t", "x"]).assert_einval(message);
    run(&[
        "--usb-serial",
        "A1",
        "--force-tape-width",
        "76",
        "-w",
        "x.png",
        "-t",
        "x",
    ])
    .assert_einval(message);
    CliRunner::new()
        .platform(Platform::Windows)
        .invoke(["--usb-serial", "A1", "--bt-port", "COM5", "-t", "x"])
        .assert_einval(message);
    // -U and --usb-serial together are fine.
    let (discovery, _, _) = two_printers();
    let outcome =
        CliRunner::new()
            .discovery(discovery)
            .invoke(["-U", "--usb-serial", "A1", "--info"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fr_ext_02_empty_serial() {
    let outcome = CliRunner::new().invoke(["--usb-serial", "", "-t", "x"]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome
            .stderr
            .contains("invalid value for --usb-serial: ''"),
        "{outcome:?}"
    );
}

fn config(text: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

#[test]
fn fr_cfg_02_usb_serial_key() {
    let (_dir, path) = config("usb-serial = \"000F1Z401370\"\n");
    let (discovery, first, second) = two_printers();
    let outcome = CliRunner::new()
        .config_path(&path)
        .discovery(discovery)
        .invoke(["--info"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(!used(&first) && used(&second));
    // The command line wins.
    let (discovery, first, _) = two_printers();
    let outcome = CliRunner::new()
        .config_path(&path)
        .discovery(discovery)
        .invoke(["--usb-serial", "A1", "--info"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(used(&first));
}

#[test]
fn fr_cfg_04_usb_serial_from_the_file_is_ignored_with_lp() {
    let (_dir, path) = config("usb-serial = \"A1\"\n");
    let runner = CliRunner::new().config_path(&path);
    let outcome = runner.invoke(["-L", "-t", "x"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(runner.spooler().jobs().len(), 1);
}

#[test]
fn fr_ext_02_auto_replaces_the_serial_of_the_file() {
    // Q-207: the first printer, as without the option
    let (_dir, path) = config("usb-serial = \"000F1Z401370\"\n");
    let (discovery, first, second) = two_printers();
    let outcome = CliRunner::new()
        .config_path(&path)
        .discovery(discovery)
        .invoke(["--usb-serial", "auto", "--info"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(used(&first) && !used(&second));

    let (_dir, path) = config("usb-serial = \"auto\"\n");
    let (discovery, first, second) = two_printers();
    let outcome = CliRunner::new()
        .config_path(&path)
        .discovery(discovery)
        .invoke(["--info"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(used(&first) && !used(&second));
}

#[test]
fn fr_ext_02_only_the_whole_word_auto() {
    // Q-207: no abbreviation, and AUTO is a serial number
    for serial in ["a", "AUTO"] {
        let (discovery, first, second) = two_printers();
        let outcome =
            CliRunner::new()
                .discovery(discovery)
                .invoke(["--usb-serial", serial, "--info"]);
        assert_eq!(outcome.code, 5, "{outcome:?}");
        assert!(!used(&first) && !used(&second));
    }
}

#[test]
fn v28_also_with_auto() {
    CliRunner::new()
        .invoke(["--usb-serial", "auto", "-L", "-t", "x"])
        .assert_einval("Option --usb-serial can only be used with --usb");
}
