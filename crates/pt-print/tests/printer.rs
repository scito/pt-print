// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests with a mocked USB printer (M3, NFR-14): `--info`, `--cut`, printing,
//! `-w` with the printer's tape width; messages, exit codes and annotated byte streams.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{CliRunner, Outcome};
use pt_print_protocol::status::error_bit;
use pt_print_protocol::testing::{STATUS_REQUEST, StatusBuilder, annotated, fixtures};
use pt_print_transport::mock::{MockDiscovery, MockTransport};
use pt_print_transport::{Clock, TransportError};

const NOT_FOUND: &str = "No P-Touch printer found on USB (remember to put switch to position E)\n";

fn ready(mock: &MockTransport, width_mm: u8) {
    mock.respond_after(STATUS_REQUEST, fixtures::ready(width_mm));
}

fn page_completes(mock: &MockTransport) {
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
}

fn p710bt(mock: &MockTransport) -> CliRunner {
    CliRunner::new().usb("PT-P710BT", mock)
}

#[track_caller]
fn assert_ok(outcome: &Outcome) {
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fr_inf_01_info() {
    let mock = MockTransport::new();
    mock.respond_after(
        STATUS_REQUEST,
        StatusBuilder::ready().media_width_mm(24).build(),
    );
    let outcome = p710bt(&mock).invoke(["--info"]);
    assert_ok(&outcome);
    assert_eq!(
        outcome.stderr,
        "PT-P710BT found on USB bus 1, device 7, serial -\n"
    );
    assert_eq!(
        outcome.stdout,
        "printer has 180 dpi, maximum printing width is 128 px\n\
         maximum printing width for this tape is 128px\n\
         minimum label length = 20.6 mm (146 px) (the printer feeds at least 24.5 mm of tape, \
         margins included)\n\
         media type = 0x01 (Laminated tape)\n\
         media width = 24 mm\n\
         tape color = 0x01 (White)\n\
         text color = 0x08 (Black)\n\
         error = 0x0000\n"
    );
    mock.finish().unwrap();
    insta::assert_snapshot!(annotated(&mock));
}

#[test]
fn q_97_info_minimum_label_length() {
    let info = |model: &str, args: &[&str]| {
        let mock = MockTransport::new();
        ready(&mock, 12);
        let outcome = CliRunner::new()
            .usb(model, &mock)
            .invoke(args.iter().copied());
        assert_ok(&outcome);
        outcome.stdout
    };
    // --margin 5: 174 - 2 * 35 dots
    assert!(
        info("PT-P710BT", &["--info", "--margin", "5"])
            .contains("\nminimum label length = 14.7 mm (104 px) (")
    );
    // Q-103: minimum tape length from the device table; --margin only for reference models,
    // the PT-P700 keeps the printer default of 14 dots
    assert!(info("PT-P700", &["--info", "--margin", "5"]).contains(
        "\nminimum label length = 20.6 mm (146 px) (the printer feeds at least 24.5 mm of tape, \
         margins included)\n"
    ));
    // no minimum tape length in the device table: no line
    assert!(!info("PT-D600", &["--info"]).contains("minimum label length"));
}

#[test]
fn q_95_info_names_the_error_bits() {
    let mock = MockTransport::new();
    mock.respond_after(
        STATUS_REQUEST,
        StatusBuilder::ready()
            .errors(error_bit::WEAK_BATTERIES | error_bit::COVER_OPEN)
            .build(),
    );
    let outcome = p710bt(&mock).invoke(["--info"]);
    assert_ok(&outcome);
    assert!(
        outcome
            .stdout
            .ends_with("error = 0x1008 (weak batteries, cover open)\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_inf_01_info_debug_raw_bytes() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    let outcome = p710bt(&mock).invoke(["--info", "--debug"]);
    assert_ok(&outcome);
    assert!(
        outcome
            .stdout
            .contains("error = 0x0000\n0x80 0x20 0x42 0x30 0x76 "),
        "{outcome:?}"
    );
    assert!(
        outcome.stdout.contains("debug: 1B 69 53   ESC i S"),
        "{outcome:?}"
    );
}

#[test]
fn fr_usb_01_no_printer_exit_5() {
    let outcome = CliRunner::new().invoke(["--info"]);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (5, NOT_FOUND));
    // other USB devices are skipped
    let other = pt_print_transport::UsbDeviceInfo {
        vendor_id: 0x1234,
        product_id: 1,
        bus: 1,
        address: 2,
        serial: None,
        access: None,
    };
    let outcome = CliRunner::new()
        .discovery(MockDiscovery::new().with_device(other, MockTransport::new()))
        .invoke(["-t", "x"]);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (5, NOT_FOUND));
}

#[test]
fn fr_usb_01_plite_and_unsupported_raster() {
    let outcome = CliRunner::new()
        .usb("PT-P700 (PLite Mode)", &MockTransport::new())
        .invoke(["--info"]);
    assert_eq!(outcome.code, 5);
    assert!(outcome.stderr.starts_with(
        "PT-P700 (PLite Mode) found on USB bus 1, device 7, serial -\nPrinter is in P-Lite Mode, which is unsupported\n\n"
    ), "{outcome:?}");
    let outcome = CliRunner::new()
        .usb("PT-E550W", &MockTransport::new())
        .invoke(["--info"]);
    assert_eq!(outcome.code, 5);
    assert!(
        outcome
            .stderr
            .ends_with("(it has a different raster data transfer)\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_usb_01_open_error_exit_5() {
    let info = MockDiscovery::brother(0x20af, 3);
    let discovery = MockDiscovery::new().with_failing_device(
        info,
        TransportError::PermissionDenied("/dev/bus/usb/001/003".into()),
    );
    let outcome = CliRunner::new().discovery(discovery).invoke(["--info"]);
    assert_eq!(outcome.code, 5);
    assert!(
        outcome
            .stderr
            .ends_with("cannot open PT-P710BT: permission denied: /dev/bus/usb/001/003\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_usb_03_status_timeout_exit_1() {
    let mock = MockTransport::new();
    let outcome = p710bt(&mock).invoke(["--info", "--timeout", "1"]);
    assert_eq!(outcome.code, 1);
    assert!(
        outcome.stderr.ends_with(
            "timeout (1 sec) while waiting for status response\nptouch_getstatus() failed\n"
        ),
        "{outcome:?}"
    );
    assert!(mock.is_closed());
}

#[test]
fn q_110_device_minimum_timeout() {
    // The PT-E560BT stays busy after a label; without --timeout it gets 10 s (appendix A).
    let timeout_of = |args: &[&str]| {
        let mock = MockTransport::new();
        let mut all = vec!["--info"];
        all.extend_from_slice(args);
        let outcome = CliRunner::new().usb("PT-E560BT", &mock).invoke(all);
        assert_eq!(outcome.code, 1, "{outcome:?}");
        outcome
            .stderr
            .lines()
            .find(|line| line.starts_with("timeout ("))
            .map(str::to_owned)
    };
    let message = |seconds: u32| {
        Some(format!(
            "timeout ({seconds} sec) while waiting for status response"
        ))
    };
    assert_eq!(timeout_of(&[]), message(10));
    // An explicit value always wins, also a smaller one.
    assert_eq!(timeout_of(&["--timeout", "2"]), message(2));
    // Models without a minimum keep the default of 1 s.
    let mock = MockTransport::new();
    let outcome = p710bt(&mock).invoke(["--info"]);
    assert!(
        outcome
            .stderr
            .contains("timeout (1 sec) while waiting for status response"),
        "{outcome:?}"
    );
}

#[test]
fn fr_usb_02_init_failure_is_only_reported() {
    let mock = MockTransport::new();
    mock.fail_next_write(TransportError::Io("broken pipe".into()));
    ready(&mock, 12);
    let outcome = p710bt(&mock).invoke(["--info"]);
    assert_ok(&outcome);
    assert!(
        outcome.stderr.ends_with("ptouch_init() failed\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_usb_03_unknown_tape_width() {
    let mock = MockTransport::new();
    ready(&mock, 5);
    let outcome = p710bt(&mock).invoke(["--info"]);
    assert_ok(&outcome);
    assert!(
        outcome
            .stderr
            .ends_with("unknown tape width of 5mm, please report this.\n")
    );
    assert!(
        outcome
            .stdout
            .contains("maximum printing width for this tape is 0px\n")
    );
}

#[test]
fn fr_sts_01_error_before_printing_exit_1() {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::error(error_bit::COVER_OPEN));
    let outcome = p710bt(&mock).invoke(["-t", "Hallo"]);
    assert_eq!(outcome.code, 1);
    assert!(outcome.stderr.ends_with("\ncover open\n"), "{outcome:?}");
    // error bits in a normal reply stop printing too (Ref. 1 (3))
    let mock = MockTransport::new();
    mock.respond_after(
        STATUS_REQUEST,
        StatusBuilder::ready().errors(error_bit::NO_MEDIA).build(),
    );
    let outcome = p710bt(&mock).invoke(["-t", "Hallo"]);
    assert_eq!(outcome.code, 1);
    assert!(
        outcome
            .stderr
            .ends_with("\nno media (no tape or cover open); close the cover, and if the error remains, switch the printer off and on\n"),
        "{outcome:?}"
    );
}

#[test]
fn q_151_info_with_an_error_status() {
    // Device test I2: the PT-P710BT answers with status type 02 if the cover is open.
    let mock = MockTransport::new();
    mock.respond_after(
        STATUS_REQUEST,
        StatusBuilder::ready()
            .status_type(0x02)
            .media_width_mm(0)
            .errors(error_bit::NO_MEDIA)
            .build(),
    );
    let outcome = p710bt(&mock).invoke(["--info"]);
    assert_ok(&outcome);
    assert!(
        outcome.stdout.contains("media width = 0 mm\n")
            && outcome.stdout.ends_with("error = 0x0001 (no media)\n"),
        "{outcome:?}"
    );
    // No tape, so no unknown tape width either (device test I3).
    assert_eq!(
        outcome.stderr,
        "PT-P710BT found on USB bus 1, device 7, serial -\n"
    );
    // Width 0 without "no media" is still reported.
    let mock = MockTransport::new();
    mock.respond_after(
        STATUS_REQUEST,
        StatusBuilder::ready().media_width_mm(0).build(),
    );
    let outcome = p710bt(&mock).invoke(["--info"]);
    assert!(
        outcome
            .stderr
            .ends_with("unknown tape width of 0mm, please report this.\n"),
        "{outcome:?}"
    );
    // Without an error bit there is nothing to show.
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::error(0));
    let outcome = p710bt(&mock).invoke(["--info"]);
    assert_eq!((outcome.code, outcome.stdout.as_str()), (1, ""));
    assert!(
        outcome.stderr.ends_with("\nunknown printer error 0x0000\n"),
        "{outcome:?}"
    );
}

#[test]
fn q_151_write_png_with_an_error_status() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.png");
    let file = path.to_str().unwrap();
    let write = |width: u8| {
        let mock = MockTransport::new();
        mock.respond_after(
            STATUS_REQUEST,
            StatusBuilder::ready()
                .status_type(0x02)
                .media_width_mm(width)
                .errors(error_bit::NO_MEDIA)
                .build(),
        );
        p710bt(&mock).invoke(["-U", "-w", file, "-t", "x"])
    };
    let outcome = write(0);
    assert_eq!(outcome.code, 1);
    assert!(
        outcome
            .stderr
            .ends_with("\nno media (no tape or cover open); close the cover, and if the error remains, switch the printer off and on\n"),
        "{outcome:?}"
    );
    assert!(!path.exists());
    assert_ok(&write(12));
    assert!(path.exists());
}

#[test]
fn q_151_print_and_cut_stop_on_an_error_status() {
    for args in [&["-t", "x"][..], &["--cut"]] {
        let mock = MockTransport::new();
        mock.respond_after(STATUS_REQUEST, fixtures::error(error_bit::NO_MEDIA));
        let outcome = p710bt(&mock).invoke(args.iter().copied());
        assert_eq!(outcome.code, 1, "{outcome:?}");
        assert!(!annotated(&mock).contains("raster line"));
    }
}

#[test]
fn fr_sts_01_turned_off_exit_2() {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::turned_off());
    let outcome = p710bt(&mock).invoke(["--info"]);
    assert_eq!(outcome.code, 2);
    assert!(outcome.stderr.ends_with("printer turned off\n"));
}

#[test]
fn fr_out_03_print_one_page() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    page_completes(&mock);
    let outcome = p710bt(&mock).invoke(["-p", "4px", "-c"]);
    assert_ok(&outcome);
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
fn fr_out_03_three_copies() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    for _ in 0..3 {
        page_completes(&mock);
    }
    let outcome = p710bt(&mock).invoke(["--copies", "3", "-p", "2px"]);
    assert_ok(&outcome);
    assert_eq!(outcome.stdout.matches("image size").count(), 3);
    mock.finish().unwrap();
    insta::assert_snapshot!(annotated(&mock));
}

#[test]
fn fr_out_03_chain_precut_margin() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    page_completes(&mock);
    let outcome = p710bt(&mock).invoke(["--chain", "--auto-cut", "--margin", "3", "-p", "2px"]);
    assert_ok(&outcome);
    // The last page ends with 1A (E20, Q-255); reference models wait for it too (FR-STS-02).
    mock.finish().unwrap();
    insta::assert_snapshot!(annotated(&mock));
}

#[test]
fn fr_prn_05_margin_in_mm_and_px() {
    // 3 mm at 180 dpi = 21.3 → 21 dots; 2.95 mm = 20.9 → 21 dots.
    let bytes = |margin: &str| {
        let mock = MockTransport::new();
        ready(&mock, 12);
        page_completes(&mock);
        assert_ok(&p710bt(&mock).invoke(["--margin", margin, "-p", "2px"]));
        mock.finish().unwrap();
        annotated(&mock)
    };
    let three = bytes("3");
    assert!(three.contains("1B 69 64 15 00"), "{three}");
    assert_eq!(bytes("21px"), three);
    assert_eq!(bytes("2,95mm"), three);
}

#[test]
fn q_142_margin_with_two_values() {
    // ESC i d gets the smaller value, the rest are white raster lines at that end
    let bytes = |margin: &str| {
        let mock = MockTransport::new();
        ready(&mock, 12);
        page_completes(&mock);
        assert_ok(&p710bt(&mock).invoke(["--margin", margin, "-p", "2px"]));
        mock.finish().unwrap();
        annotated(&mock)
    };
    let two = bytes("14px:21px");
    assert!(two.contains("1B 69 64 0E 00"), "{two}");
    let same = bytes("14px");
    assert!(same.contains("1B 69 64 0E 00"), "{same}");
    // 2 lines of padding plus 7 white lines
    let lines = |text: &str| {
        text.lines()
            .filter(|line| line.contains("raster line"))
            .count()
    };
    assert_eq!(lines(&two), lines(&same) + 7, "{two}");
    assert_eq!(lines(&bytes("21px:14px")), lines(&two));
}

#[test]
fn fr_prn_05_feed_is_margin_in_px() {
    // M9.2, Q-107: --feed <n> ≡ --margin <n>px; the last of both wins.
    let bytes = |args: &[&str]| {
        let mock = MockTransport::new();
        ready(&mock, 12);
        page_completes(&mock);
        let outcome = p710bt(&mock).invoke(args.iter().copied().chain(["-p", "2px"]));
        assert_ok(&outcome);
        mock.finish().unwrap();
        annotated(&mock)
    };
    let feed = bytes(&["--feed", "21"]);
    assert!(feed.contains("1B 69 64 15 00"), "{feed}");
    assert_eq!(bytes(&["--margin", "21px"]), feed);
    assert_eq!(bytes(&["--margin", "5", "--feed", "21"]), feed);
    assert_eq!(bytes(&["--feed", "30", "--margin", "21px"]), feed);
    // In high resolution the dots count at 360 dpi (FR-PRN-07).
    assert!(bytes(&["--hires", "--feed", "1800"]).contains("1B 69 64 08 07"));
}

#[test]
fn fr_prn_05_feed_checks_as_margin() {
    let run = |args: &[&str]| CliRunner::new().invoke(args.iter().copied());
    for dots in ["0", "13", "901"] {
        run(&["--feed", dots, "-t", "x"])
            .assert_einval("Option --margin must be between 2 and 127 mm or 14 and 900 px");
    }
    for value in ["2mm", "20px", "-5", "+20", "1.5"] {
        let outcome = run(&["--feed", value, "-t", "x"]);
        assert_eq!(outcome.code, 1, "{outcome:?}");
        assert!(
            outcome
                .stderr
                .contains(&format!("invalid value for --feed: '{value}'")),
            "{outcome:?}"
        );
    }
}

#[test]
fn fr_prn_05_margin_ignored_without_reference() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    let outcome = CliRunner::new()
        .usb("PT-P700", &mock)
        .invoke(["--margin", "3", "-p", "2px"]);
    assert_ok(&outcome);
    assert!(
        outcome
            .stdout
            .starts_with("--margin is not supported for PT-P700, ignored\n")
    );
    assert!(!annotated(&mock).contains("ESC i d"));
}

#[test]
fn fr_sts_02_error_while_printing_exit_2() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::error(error_bit::NO_MEDIA));
    let outcome = p710bt(&mock).invoke(["-p", "2px"]);
    assert_eq!(
        (
            outcome.code,
            outcome
                .stderr
                .ends_with("\nno media (no tape or cover open); close the cover, and if the error remains, switch the printer off and on\n")
        ),
        (2, true),
        "{outcome:?}"
    );
    assert!(mock.is_closed());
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
        let outcome = p710bt(&mock).invoke(["-p", "2px"]);
        assert_eq!(outcome.code, 2, "{outcome:?}");
        let end = format!("\n{message}\n");
        assert!(outcome.stderr.ends_with(&end), "{outcome:?}");
    }
}

#[test]
fn fr_sts_02_timeout_exit_2() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    let runner = p710bt(&mock);
    let outcome = runner.invoke(["-p", "2px"]);
    assert_eq!(outcome.code, 2);
    assert!(
        outcome
            .stderr
            .ends_with("timeout while waiting for printing to complete\n")
    );
    assert!(runner.clock().now().as_secs() >= 30);
}

#[test]
fn fr_sts_02_chain_waits_on_reference_models() {
    // Q-118 (2), device test S2: the next command can only follow "printing completed".
    for copies in [1, 2] {
        let mock = MockTransport::new();
        ready(&mock, 12);
        for _ in 0..copies {
            page_completes(&mock);
        }
        let copies = copies.to_string();
        assert_ok(&p710bt(&mock).invoke(["--chain", "--copies", &copies, "-p", "2px"]));
        mock.finish().unwrap();
    }
    // Error and timeout after the last page as without --chain.
    let mock = MockTransport::new();
    ready(&mock, 12);
    mock.respond(fixtures::phase_printing());
    let outcome = p710bt(&mock).invoke(["--chain", "-p", "2px"]);
    assert_eq!(outcome.code, 2, "{outcome:?}");
    assert!(
        outcome
            .stderr
            .ends_with("timeout while waiting for printing to complete\n"),
        "{outcome:?}"
    );
}

#[test]
fn q_118_chain_does_not_wait_without_reference() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    let outcome = CliRunner::new()
        .usb("PT-P700", &mock)
        .invoke(["--chain", "-p", "2px"]);
    assert_ok(&outcome);
    mock.finish().unwrap();
}

#[test]
fn e12_models_without_reference_do_not_wait() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    let outcome = CliRunner::new().usb("PT-P700", &mock).invoke(["-p", "2px"]);
    assert_ok(&outcome);
    mock.finish().unwrap();
}

#[test]
fn e5_image_too_large_exit_1() {
    // FR-IMG-01 (M11.4): an image higher than the tape fails before printing, nothing is sent
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tall.png");
    let tall = image_png(4, 100);
    std::fs::write(&path, tall).unwrap();
    let mock = MockTransport::new();
    ready(&mock, 12);
    let outcome = p710bt(&mock).invoke(["-i", path.to_str().unwrap()]);
    assert_eq!(outcome.code, 1);
    assert!(
        outcome.stderr.ends_with(&format!(
            "image '{}' is higher than the tape: 100 px, tape 76 px\n",
            path.display()
        )),
        "{outcome:?}"
    );
}

#[test]
fn fr_cli_14_force_clips_the_image() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tall.png");
    std::fs::write(&path, image_png(4, 100)).unwrap();
    let mock = MockTransport::new();
    ready(&mock, 12);
    page_completes(&mock);
    let outcome = p710bt(&mock).invoke(["-f", "-i", path.to_str().unwrap()]);
    assert_ok(&outcome);
    assert!(
        outcome.stdout.contains(&format!(
            "warning: image '{}' is higher than the tape: 100 px, tape 76 px, clipped\n",
            path.display()
        )),
        "{outcome:?}"
    );
    mock.finish().unwrap();
}

#[test]
fn fr_cut() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    page_completes(&mock);
    let outcome = p710bt(&mock).invoke(["--cut"]);
    assert_ok(&outcome);
    assert_eq!(outcome.stdout, "image size (1px x 76px)\n");
    mock.finish().unwrap();
    insta::assert_snapshot!(annotated(&mock));
}

#[test]
fn fr_cut_failed_exit_2() {
    let mock = MockTransport::new();
    ready(&mock, 12);
    mock.respond(fixtures::error(error_bit::CUTTER_JAM));
    let outcome = p710bt(&mock).invoke(["--cut"]);
    assert_eq!(outcome.code, 2);
    assert!(
        outcome.stderr.ends_with("\ncutter jam\ncut failed\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_out_02_png_with_tape_width_of_the_printer() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("label.png");
    let mock = MockTransport::new();
    ready(&mock, 24);
    let outcome = p710bt(&mock).invoke(["-w", out.to_str().unwrap(), "-p", "10px"]);
    assert_ok(&outcome);
    let label = pt_print_render::Bitmap::from_png(&std::fs::read(&out).unwrap()).unwrap();
    assert_eq!((label.width(), label.height()), (10, 128));
    // only invalidate, initialize and the status request were sent
    assert_eq!(mock.writes().len(), 2);
    assert!(mock.is_closed());
}

/// A black PNG of the given size.
fn image_png(width: u32, height: u32) -> Vec<u8> {
    let mut bitmap = pt_print_render::Bitmap::new(width, height);
    for x in 0..width {
        for y in 0..height {
            bitmap.set(x, y, true);
        }
    }
    bitmap.to_png().unwrap()
}

/// Chapter 10, Q-267: a message that cannot be written changes neither the error nor its exit code.
#[test]
fn q_267_stdout_that_cannot_be_written() {
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("out.png");
    let write = ["--tape-width", "12", "-w", png.to_str().unwrap(), "A"];
    let outcome = CliRunner::new().stdout_full().invoke(write);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    assert!(png.exists());
    let missing = write.into_iter().chain(["-i", "missing.png"]);
    let shown = CliRunner::new().invoke(missing.clone());
    let outcome = CliRunner::new().stdout_full().invoke(missing);
    assert_eq!(outcome.stderr, "failed to load image file\n");
    assert_eq!((outcome.code, outcome.stderr), (1, shown.stderr));
    // an error of the printer keeps its exit code 2
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    mock.respond(fixtures::error(error_bit::CUTTER_JAM));
    let runner = CliRunner::new().usb("PT-P710BT", &mock).stdout_full();
    let outcome = runner.invoke(["A"]);
    assert_eq!(outcome.code, 2, "{outcome:?}");
    assert!(outcome.stderr.ends_with("cutter jam\n"), "{outcome:?}");
    // output that was asked for
    for args in [&["--list-supported"][..], &["--show-config"]] {
        assert_eq!(CliRunner::new().stdout_full().invoke(args).code, 1);
    }
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    let runner = CliRunner::new().usb("PT-P710BT", &mock).stdout_full();
    assert_eq!(runner.invoke(["--info"]).code, 1);
}

/// Chapter 10, Q-267: also the notice of the configuration file, and a list with its picture.
#[test]
fn q_267_debug_and_lists_to_a_full_stdout() {
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("out.png");
    let args = [
        "--debug",
        "--tape-width",
        "12",
        "-w",
        png.to_str().unwrap(),
        "A",
    ];
    assert_eq!(CliRunner::new().stdout_full().invoke(args).code, 0);
    assert!(png.exists());
    let list = ["--list-symbols", "water", "-P"];
    assert_eq!(CliRunner::new().interactive().invoke(list).code, 0);
    assert_eq!(
        CliRunner::new()
            .interactive()
            .stdout_full()
            .invoke(list)
            .code,
        1
    );
}

/// Chapter 10, Q-267: the exit code does not depend on whether the error can be written.
#[test]
fn q_267_stderr_that_cannot_be_written() {
    for (args, code) in [
        (&["--nonsense"][..], 64),
        (&["--list-connected-usb"], 5),
        (
            &["--tape-width", "12", "-w", "x.png", "-i", "missing.png"],
            1,
        ),
        (&["--info"], 5),
    ] {
        assert_eq!(CliRunner::new().invoke(args).code, code, "{args:?}");
        let outcome = CliRunner::new().stderr_full().invoke(args);
        assert_eq!(
            (outcome.code, outcome.stderr.as_str()),
            (code, ""),
            "{args:?}"
        );
    }
}
