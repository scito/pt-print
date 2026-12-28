// SPDX-License-Identifier: GPL-3.0-only
//! FR-OUT-08 (M12.3, Q-154): `--full-width` uses the whole width of the tape; lines and black
//! areas go 2 dots beyond its edges when printing.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::Path;

use common::{CliRunner, Outcome};
use pt_print_protocol::testing::{STATUS_REQUEST, StatusBuilder, annotated, fixtures};
use pt_print_render::Bitmap;
use pt_print_render::testing::rgb;
use pt_print_transport::mock::MockTransport;

/// Heat shrink tube (ref. 4 "status", media type).
const HEAT_SHRINK: u8 = 0x11;

fn printer(status: Vec<u8>) -> MockTransport {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, status);
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
    mock
}

/// The pins (bits) set in each raster line.
fn pins(mock: &MockTransport) -> Vec<Vec<usize>> {
    annotated(mock)
        .lines()
        .filter(|line| line.starts_with("47 "))
        .map(|line| {
            // 47 <len> 00 <PackBits run length> <16 bytes>
            let bytes: Vec<u8> = line
                .split("  ")
                .next()
                .unwrap()
                .split(' ')
                .skip(4)
                .map(|byte| u8::from_str_radix(byte, 16).unwrap())
                .collect();
            assert_eq!(bytes.len(), 16, "{line}");
            (0..128)
                .filter(|pin| bytes[15 - pin / 8] >> (pin % 8) & 1 == 1)
                .collect()
        })
        .collect()
}

fn print(model: &str, status: Vec<u8>, args: &[&str]) -> (Outcome, Vec<Vec<usize>>) {
    let mock = printer(status);
    let outcome = CliRunner::new()
        .usb(model, &mock)
        .invoke(args.iter().copied());
    assert_eq!(outcome.code, 0, "{outcome:?}");
    (outcome, pins(&mock))
}

fn range(from: usize, to: usize) -> Vec<usize> {
    (from..to).collect()
}

/// The PNG of `args` with `--force-tape-width <px>`.
fn png(dir: &Path, px: &str, args: &[&str]) -> Bitmap {
    let file = dir.join("out.png");
    let fixed = ["-w", file.to_str().unwrap(), "--force-tape-width", px];
    let outcome = CliRunner::new().invoke(fixed.iter().chain(args).copied());
    assert_eq!(outcome.code, 0, "{outcome:?}");
    Bitmap::from_png(&std::fs::read(&file).unwrap()).unwrap()
}

#[test]
fn fr_out_08_line_beyond_the_edges() {
    let print12 = |args: &[&str]| print("PT-P710BT", fixtures::ready(12), args);
    // 76 pins, centred
    assert_eq!(print12(&["--vline"]).1, [range(26, 102)]);
    // 84 pins and 2 more at each edge
    let (outcome, pins) = print12(&["--full-width", "--vline"]);
    assert_eq!(pins, [range(20, 108)]);
    assert!(
        outcome.stdout.contains("image size (1px x 88px)"),
        "{outcome:?}"
    );
    // --vmargin counts from the edge of the tape; 10 px at the top only
    let (_, pins) = print12(&["--full-width", "--vmargin", "10px:0", "--vline"]);
    assert_eq!(pins, [range(20, 96)]);
    // black ground with a white line
    let (_, pins) = print12(&["--full-width", "--invert", "-p", "1px", "--vline"]);
    assert_eq!(pins, [range(20, 108), vec![]]);
}

#[test]
fn fr_out_06_from_the_edge_of_the_tape() {
    // Q-167: the same margins with and without --full-width; the tape covers the pins 22 to 105
    let line = |model: &str, status: Vec<u8>, args: &[&str]| {
        let args: Vec<&str> = args.iter().copied().chain(["--vline"]).collect();
        print(model, status, &args).1
    };
    for full in ["--full-width", "--no-full-width"] {
        let args = [full, "--vmargin", "10px:1mm"];
        let pins = line("PT-P710BT", fixtures::ready(12), &args);
        assert_eq!(pins, [range(29, 96)], "{full}");
        // the print head is narrower than the tape by 21 pins at each edge
        let args = [full, "--vmargin", "3mm:25px"];
        let pins = line("PT-P710BT", fixtures::ready(24), &args);
        assert_eq!(pins, [range(4, 128)], "{full}");
    }
    // up to the edge of the print area without effect
    for margin in ["0", "4px", "0.5"] {
        let pins = line("PT-P710BT", fixtures::ready(12), &["--vmargin", margin]);
        assert_eq!(pins, [range(26, 102)], "{margin}");
    }
    // the width of the tape in dots is not known: from the print area
    let heat_shrink = StatusBuilder::ready()
        .media_width_mm(12)
        .media_type(HEAT_SHRINK)
        .build();
    let pins = line("PT-P710BT", heat_shrink, &["--vmargin", "10px"]);
    assert_eq!(pins, [range(36, 92)]);
    // the same image without a printer
    let dir = tempfile::tempdir().unwrap();
    for (px, rows) in [("76", 34), ("128", 120), ("100", 50)] {
        let label = png(dir.path(), px, &["--vmargin", "25px", "--vline"]);
        assert_eq!(label.count_black(), rows, "{px}");
    }
}

#[test]
fn fr_out_06_margin_without_effect() {
    // Q-168: an error, with -f a warning (FR-CLI-14)
    let run = |model: &str, status: Vec<u8>, args: &[&str]| {
        let mock = printer(status);
        let outcome = CliRunner::new()
            .multi_label()
            .usb(model, &mock)
            .invoke(args.iter().copied());
        (outcome, pins(&mock))
    };
    let narrow = "--vmargin of 2 px has no effect: 4 px (0.6 mm) at the edge of the tape are not \
                  printed";
    let wide = "--vmargin of 14 px has no effect: 21 px (3.0 mm) at the edge of the tape are not \
                printed";
    let hint = ", use --full-width";
    for (model, mm, margin, message, hint) in [
        ("PT-P710BT", 12, "0.3", narrow, hint),
        ("PT-P710BT", 12, "0:2px", narrow, hint),
        // no hint: not supported there, or the print head is too narrow
        ("PT-D600", 12, "2px", narrow, ""),
        ("PT-P710BT", 24, "2", wide, ""),
    ] {
        let args = ["--vmargin", margin, "--vline"];
        let (outcome, lines) = run(model, fixtures::ready(mm), &args);
        assert_eq!(outcome.code, 1, "{outcome:?}");
        assert!(
            outcome.stderr.ends_with(&format!("{message}{hint}\n")),
            "{outcome:?}"
        );
        assert!(lines.is_empty(), "nothing is printed");
        // once, also with a second section
        let args = ["-f", "--vmargin", margin, "--vline", "-C", "--vline"];
        let (outcome, _) = run(model, fixtures::ready(mm), &args);
        let warning = format!("warning: {message}{hint}\n");
        assert_eq!(outcome.stdout.matches(&warning).count(), 1, "{outcome:?}");
    }
    let args = ["-f", "--vmargin", "0.3", "--vline"];
    let (outcome, lines) = run("PT-P710BT", fixtures::ready(12), &args);
    assert_eq!((outcome.code, lines), (0, vec![range(26, 102)]));
    let args = ["-q", "-f", "--vmargin", "0.3", "--vline"];
    let (outcome, _) = run("PT-P710BT", fixtures::ready(12), &args);
    assert_eq!((outcome.code, outcome.stdout.as_str()), (0, ""));
    // --full-width: effective on 12 mm, not on 24 mm
    let args = ["--full-width", "--vmargin", "0.3", "--vline"];
    let (outcome, lines) = run("PT-P710BT", fixtures::ready(12), &args);
    assert_eq!((outcome.code, lines), (0, vec![range(24, 104)]));
    let args = ["--full-width", "--vmargin", "2", "--vline"];
    let (outcome, _) = run("PT-P710BT", fixtures::ready(24), &args);
    assert!(
        outcome.stderr.ends_with(&format!("{wide}\n")),
        "{outcome:?}"
    );
    // not used by any job, replaced before the first one
    let args = ["--vmargin", "0.3", "--vmargin", "0", "--vline"];
    assert_eq!(run("PT-P710BT", fixtures::ready(12), &args).0.code, 0);

    // without a printer; the configuration key applies to all tapes and gives no message
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("out.png");
    let fixed = ["-w", file.to_str().unwrap(), "--force-tape-width", "76"];
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "vmargin = 0.3\n").unwrap();
    let png = |runner: CliRunner, args: &[&str]| {
        runner.invoke(fixed.iter().chain(args).copied().chain(["--vline"]))
    };
    let outcome = png(CliRunner::new().multi_label(), &["--vmargin", "0.3"]);
    assert_eq!(
        (outcome.code, outcome.stderr),
        (1, format!("{narrow}{hint}\n"))
    );
    let outcome = png(CliRunner::new().multi_label().config_path(&config), &[]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(!outcome.stdout.contains("--vmargin"), "{outcome:?}");
}

#[test]
fn fr_out_08_other_tapes() {
    for (mm, from, to) in [(6, 41, 87), (9, 30, 98), (18, 0, 128), (24, 0, 128)] {
        let (outcome, pins) = print(
            "PT-P710BT",
            fixtures::ready(mm),
            &["--full-width", "--vline"],
        );
        assert_eq!(pins, [range(from, to)], "{mm} mm");
        assert!(!outcome.stdout.contains("--full-width"), "{outcome:?}");
    }
}

#[test]
fn fr_out_08_image_without_overlap() {
    // An image of 84 rows fits; it ends at the edges of the tape.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("black.png");
    let black = Bitmap::new(1, 84).inverted(84);
    std::fs::write(&file, black.to_png().unwrap()).unwrap();
    let args = ["--full-width", "-i", file.to_str().unwrap()];
    let (_, pins) = print("PT-P710BT", fixtures::ready(12), &args);
    assert_eq!(pins, [range(22, 106)]);
}

#[test]
fn fr_out_08_png_shows_the_tape() {
    let dir = tempfile::tempdir().unwrap();
    for (px, rows) in [("76", 84), ("120", 128), ("128", 128), ("100", 100)] {
        let label = png(dir.path(), px, &["--full-width", "A", "--vline"]);
        assert_eq!(label.height(), rows, "{px}");
        let last = label.width() - 1;
        assert!((0..rows).all(|y| label.get(last, y)), "{px}");
    }
    assert_eq!(png(dir.path(), "76", &["A"]).height(), 76);
    // the same image as with the width of the tape
    assert_eq!(
        png(dir.path(), "76", &["--full-width", "A", "--invert", "B"]),
        png(dir.path(), "84", &["A", "--invert", "B"])
    );
    // the tape width from the printer
    let file = dir.path().join("printer.png");
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    let outcome = CliRunner::new().usb("PT-P710BT", &mock).invoke([
        "-w",
        file.to_str().unwrap(),
        "--full-width",
        "--vline",
    ]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    let label = Bitmap::from_png(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!((label.height(), label.count_black()), (84, 84));
}

#[test]
fn fr_out_08_preview_without_overlap() {
    let mock = printer(fixtures::ready(12));
    let runner = CliRunner::new()
        .interactive()
        .stdin("y\n")
        .usb("PT-P710BT", &mock);
    let outcome = runner.invoke(["-P", "--full-width", "--vline"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    let shown = runner.viewer().opened();
    // 84 px of the tape, 8 px per dot, all black, without the 2 px beyond each edge
    let image = rgb(&shown[0]);
    assert_eq!(image.height(), 84 * 9 + 375 + 200);
    let black = image.pixels().filter(|pixel| pixel.0 == [0; 3]).count();
    // the lines of the box cover 1 row at the top and at the bottom
    // in the magnified view, not in original size
    assert_eq!(black, 8 * (84 * 8 - 3) + 84);
    assert_eq!(pins(&mock), [range(20, 108)]);
}

#[test]
fn fr_out_08_warnings() {
    let heat_shrink = StatusBuilder::ready()
        .media_width_mm(12)
        .media_type(HEAT_SHRINK)
        .build();
    let tape = "--full-width is not supported for this tape, ignored\n";
    for (status, message) in [(heat_shrink, tape), (fixtures::ready(21), tape)] {
        let mock = printer(status.clone());
        let outcome = CliRunner::new()
            .usb("PT-P710BT", &mock)
            .invoke(["--full-width", "--vline"]);
        assert!(outcome.stdout.starts_with(message), "{outcome:?}");
        let (outcome, _) = print("PT-P710BT", status, &["-q", "--full-width", "--vline"]);
        assert_eq!(outcome.stdout, "");
    }
    // a model without a Brother reference
    let mock = printer(fixtures::ready(12));
    let outcome = CliRunner::new()
        .usb("PT-D600", &mock)
        .invoke(["--full-width", "--vline"]);
    assert!(
        outcome
            .stdout
            .starts_with("--full-width is not supported for PT-D600, ignored\n"),
        "{outcome:?}"
    );
    assert!(
        outcome.stdout.contains("image size (1px x 76px)"),
        "{outcome:?}"
    );
}

#[test]
fn v10_full_width_not_with_lp() {
    CliRunner::new()
        .invoke(["-L", "--full-width", "-t", "x"])
        .assert_einval("Option --full-width can't be used with --lp");
}

#[test]
fn fr_cfg_02_full_width_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "full-width = true\n").unwrap();
    let rows = |args: &[&str]| {
        let mock = printer(fixtures::ready(12));
        let outcome = CliRunner::new()
            .config_path(&path)
            .usb("PT-P710BT", &mock)
            .invoke(args.iter().copied().chain(["--vline"]));
        assert_eq!(outcome.code, 0, "{outcome:?}");
        pins(&mock)[0].len()
    };
    assert_eq!(rows(&[]), 88);
    assert_eq!(rows(&["--no-full-width"]), 76);
    // No effect with -L (FR-CFG-04).
    let runner = CliRunner::new().config_path(&path);
    assert_eq!(runner.invoke(["-L", "-t", "x"]).code, 0);
    let plain = CliRunner::new();
    assert_eq!(plain.invoke(["-L", "-t", "x"]).code, 0);
    assert_eq!(
        runner.spooler().jobs()[0].png,
        plain.spooler().jobs()[0].png
    );
}
