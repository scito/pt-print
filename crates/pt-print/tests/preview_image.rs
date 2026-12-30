// SPDX-License-Identifier: GPL-3.0-only
//! The image of `-P`: the piece from cut to cut with margins, blank tape and scales (FR-PRV-01,
//! M13.4, M13.7, Q-192, Q-193, Q-198). Goldens in `tests/golden/preview/`.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::CliRunner;
use pt_print_protocol::testing::{STATUS_REQUEST, StatusBuilder};
use pt_print_render::testing::{assert_golden_color, rgb};
use pt_print_transport::mock::MockTransport;

const TAPE: [&str; 3] = ["-P", "--tape-width", "12"];

/// The image that the viewer got.
fn shown_by(runner: CliRunner, args: &[&str]) -> Vec<u8> {
    let runner = runner.interactive().stdin("\n");
    let outcome = runner.invoke(args.iter().copied());
    assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    let opened = runner.viewer().opened();
    assert_eq!(opened.len(), 1);
    opened[0].clone()
}

/// The preview on 12 mm tape in the PT-P710BT.
fn shown(args: &[&str]) -> Vec<u8> {
    shown_by(CliRunner::new(), &[&TAPE, args].concat())
}

const HATCH: [u8; 3] = [0xa9, 0xb4, 0xbf];
const MARGIN: [u8; 3] = [0xe3, 0xee, 0xfb];
const VMARGIN: [u8; 3] = [0xe4, 0xf3, 0xe6];
const STRIP: [u8; 3] = [0xf6, 0xe3, 0xd3];
/// Around the magnified box: left and right, top and bottom.
const AROUND: (u32, u32) = (300, 375);
/// What the view in original size adds to that, without its box.
const AROUND_ORIGINAL: u32 = 200;

fn count(png: &[u8], color: [u8; 3]) -> usize {
    rgb(png).pixels().filter(|pixel| pixel.0 == color).count()
}

/// Size of the magnified box on a tape of `dots`; only if the header is not wider.
fn size_on(png: &[u8], dots: u32) -> (u32, u32) {
    let (width, height) = rgb(png).dimensions();
    (width - AROUND.0, height - AROUND.1 - AROUND_ORIGINAL - dots)
}

/// [`size_on`] 12 mm tape.
fn size(png: &[u8]) -> (u32, u32) {
    size_on(png, 84)
}

#[test]
fn fr_prv_01_short_label() {
    // auto cut: the rest up to 24.5 mm is blank
    assert_golden_color("fr-prv-01-short", &shown(&["-A", "K12"]));
}

#[test]
fn fr_prv_01_no_auto_cut() {
    assert_golden_color(
        "fr-prv-01-no-auto-cut",
        &shown(&[
            "-Q",
            "https://example.org/rack/3",
            "-p",
            "2",
            r"Server Rack 3\nRoom 2.14",
        ]),
    );
}

#[test]
fn fr_prv_01_two_labels() {
    let png = shown(&["--multi-label", "-A", "Cable 1", "-C", "Cable 2 / Backup"]);
    assert_golden_color("fr-prv-01-two-labels", &png);
    // -C cuts every page, so the blank tape at the start is cut off without -A too
    assert_eq!(count(&png, HATCH), 0);
    assert_eq!(
        shown(&["--multi-label", "Cable 1", "-C", "Cable 2 / Backup"]),
        png
    );
}

#[test]
fn fr_prv_01_chain() {
    assert_golden_color("fr-prv-01-chain", &shown(&["-A", "--chain", "Patch 07"]));
    // -C at the end cuts even with --chain
    assert_eq!(
        shown(&["-A", "--chain", "Patch 07", "-C"]),
        shown(&["-A", "Patch 07"])
    );
}

#[test]
fn fr_prv_01_margins() {
    assert_golden_color(
        "fr-prv-01-margins",
        &shown(&[
            "-A",
            "--margin",
            "3mm:10mm",
            "--vmargin",
            "1.5:2.5",
            "--frame=round",
            "Archive 2026",
        ]),
    );
}

#[test]
fn fr_prv_01_high_resolution() {
    assert_golden_color(
        "fr-prv-01-high-resolution",
        &shown(&["-A", "-H", "Sensor 4"]),
    );
}

const CLIPPED: [u8; 3] = [0xc6, 0x28, 0x28];
const LOST: [u8; 3] = [0x7b, 0x3f, 0x9e];

/// Columns and rows of the magnified box with this color, in dots.
fn dots_of(png: &[u8], color: [u8; 3]) -> (Vec<u32>, Vec<u32>) {
    let image = rgb(png);
    let scale = size(png).1 / 84;
    let (left, top) = (190, image.height() - 130 - 84 * scale);
    let inside = image.enumerate_pixels().filter(|(x, y, pixel)| {
        pixel.0 == color && *x >= left && (top..top + 84 * scale).contains(y)
    });
    let (mut columns, mut rows): (Vec<u32>, Vec<u32>) = inside
        .map(|(x, y, _)| ((x - left) / scale, (y - top) / scale))
        .unzip();
    for dots in [&mut columns, &mut rows] {
        dots.sort_unstable();
        dots.dedup();
    }
    (columns, rows)
}

#[test]
fn fr_prv_01_information() {
    let mock = MockTransport::new();
    let status = StatusBuilder::ready().media_width_mm(12);
    mock.respond_after(STATUS_REQUEST, status.tape_color(1).text_color(8).build());
    let runner = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .interactive()
        .stdin("n\n");
    let args = [
        "-P",
        "--copies",
        "3",
        "-t",
        r"Server Rack 3\nRoom 2.14",
        "-p",
        "3",
        "Cellar",
    ];
    runner.invoke(args);
    assert_golden_color("fr-prv-01-copies", &runner.viewer().opened()[0]);
    let args = [
        "-A",
        "--compensate-cut",
        "-Q",
        "https://example.org/rack/3",
        "-p",
        "2",
        "Rack 3",
    ];
    let png = shown(&args);
    assert_golden_color("fr-prv-01-qr-code", &png);
    assert_eq!(count(&png, LOST), 0);
    let png = shown(&["-A", "-f", "--font-size", "40", "Jogging"]);
    assert_golden_color("fr-prv-01-clipped", &png);
}

#[test]
fn q_201_sizes_above_narrow_and_overlaid_elements() {
    // narrow texts side by side, a text on a drawing, a QR code
    let png = shown(&[
        "-A",
        "--font-size",
        "9",
        "-t",
        "1",
        "-t",
        "2",
        "-t",
        "3",
        "-p",
        "5",
        "--draw-svg-path",
        "M10 0H50L60 10L50 20H10L0 10Z",
        "--overlay",
        "OFF",
        "-p",
        "3",
        "-Q",
        "https://example.org",
    ]);
    assert_golden_color("fr-prv-01-sizes", &png);
}

#[test]
fn fr_prv_01_lost_line() {
    // 161 dots after the cut, with any margin; the arrow points at it
    let column = |args: &[&str]| -> u32 {
        let png = shown(args);
        let image = rgb(&png);
        let scale = size(&png).1 / 84;
        let top = image.height() - 130 - 84 * scale;
        let tip = (0..image.width()).find(|&x| image.get_pixel(x, top - 4).0 == LOST);
        (tip.unwrap() - 190) / scale
    };
    assert_eq!(column(&["-A", "-p", "300px"]), 161);
    assert_eq!(column(&["-A", "--margin", "5", "-p", "300px"]), 161);
    // two lines in high resolution, drawn at half the scale
    assert_eq!(column(&["-A", "-H", "-p", "600px"]), 160);
    // labels that end before it, no auto cut, --chain without auto cut, another model
    for args in [
        &["-A", "-p", "147px"][..],
        &["-p", "300px"],
        &["--chain", "-p", "300px"],
        &["-A", "--model", "PT-P750W", "-p", "300px"],
    ] {
        assert_eq!(count(&shown(args), LOST), 0, "{args:?}");
    }
    assert!(count(&shown(&["-A", "-p", "148px"]), LOST) > 0);
    // each label that is long enough
    let both = ["--multi-label", "-p", "300px", "-C", "-p", "300px"];
    let one = ["--multi-label", "-p", "300px", "-C", "-p", "30px"];
    let (both, one) = (count(&shown(&both), LOST), count(&shown(&one), LOST));
    assert!(both > one && one > 0);
}

#[test]
fn fr_prv_01_clipped_where_dots_are_missing() {
    // the label starts at the dot 14, its 76 rows at the dot 4
    let marks = |args: &[&str]| dots_of(&shown(&[&["-A", "-f"], args].concat()), CLIPPED);
    // a line across an area half as high as it: above and below, not at the ends
    let line = ["--draw-viewbox", "0 0 40 10", "--draw-stroke", "4px"];
    let cross = [&line[..], &["--draw-svg-path", "M20 -5V15"]].concat();
    let (columns, rows) = marks(&cross);
    assert!(columns.len() <= 5, "{columns:?}");
    assert!(rows.iter().all(|row| *row < 4 || *row >= 80), "{rows:?}");
    assert!(rows.contains(&3) && rows.contains(&80));
    // below only if the block stays at the top
    let (_, rows) = marks(&["--valign", "top", "--font-size", "40", "Jogging"]);
    assert!(rows.iter().all(|row| *row >= 80), "{rows:?}");
    // the end of a text that is too long, with -a right the start
    let long = ["--font-size", "20", "--max-length", "100px", "____________"];
    let (columns, _) = marks(&long);
    assert!(
        !columns.is_empty() && columns.iter().all(|column| *column >= 114),
        "{columns:?}"
    );
    let (columns, _) = marks(&[&["-a", "right"], &long[..]].concat());
    assert!(
        !columns.is_empty() && columns.iter().all(|column| *column < 14),
        "{columns:?}"
    );
    // the same with --mirror, --invert and as an overlay on something longer
    let (columns, _) = marks(&[&["--mirror"], &long[..]].concat());
    assert!(
        !columns.is_empty() && columns.iter().all(|column| *column < 14),
        "{columns:?}"
    );
    let (columns, _) = marks(&[&["--invert"], &long[..]].concat());
    assert!(
        !columns.is_empty() && columns.iter().all(|column| *column >= 114),
        "{columns:?}"
    );
    let (columns, _) = marks(&[&["-p", "300px", "--overlay"], &long[..]].concat());
    assert_eq!(columns, [214, 215], "centered on 300 px");
    // turned: --valign top keeps the first line, which is at the start with 90 degrees
    let turned = [
        "-r",
        "--valign",
        "top",
        "--font-size",
        "12",
        "--max-length",
        "20px",
    ];
    let lines = ["HHH\nHHH"];
    let (columns, _) = marks(&[&turned[..], &lines].concat());
    assert!(!columns.is_empty() && columns.iter().all(|column| *column >= 34));
    let (columns, _) = marks(&[&turned[..], &["--angle", "270"], &lines].concat());
    assert!(!columns.is_empty() && columns.iter().all(|column| *column < 14));
    // nothing is cut off
    assert_eq!(marks(&["Jogging"]).0, Vec::<u32>::new());
}

#[test]
fn fr_prv_01_same_with_the_printer() {
    let printer = |args: &[&str]| {
        let mock = MockTransport::new();
        // colors without a name are not in the header, as with --tape-width
        let status = StatusBuilder::ready().media_width_mm(12);
        mock.respond_after(STATUS_REQUEST, status.tape_color(0).text_color(0).build());
        let runner = CliRunner::new()
            .usb("PT-P710BT", &mock)
            .interactive()
            .stdin("n\n");
        let outcome = runner.invoke([&["-P"], args].concat());
        assert_eq!(outcome.stderr.lines().last(), Some("aborted"));
        runner.viewer().opened()[0].clone()
    };
    for args in [
        &["Hallo"][..],
        &["-A", "Hallo"],
        &["--full-width", "--vline=5"],
        &["--mirror", "--margin", "3:10", "--vmargin", "1", "Hallo"],
        &["--copies", "3", "--cut-every", "0", "x"],
    ] {
        assert_eq!(printer(args), shown(args), "{args:?}");
    }
}

#[test]
fn q_198_blank_tape() {
    // 5 mm without auto cut: 22 mm blank at the start, none at the end:
    // 156 + 14 + 35 + 14 px, 8 px per dot
    let png = shown(&["-p", "35px"]);
    assert_eq!(size(&png), (219 * 8, 84 * 8));
    // with auto cut 174 px = 24.5 mm
    assert_eq!(size(&shown(&["-A", "-p", "35px"])).0, 174 * 8);
    // long enough: nothing is blank
    assert_eq!(count(&shown(&["-A", "-p", "146px"]), HATCH), 0);
    // the copies of a strip count together
    let strip = ["-A", "--copies", "4", "--cut-every", "0", "-p", "35px"];
    assert_eq!(count(&shown(&strip), HATCH), 0);
    // --chain does not cut, so nothing follows
    assert_eq!(count(&shown(&["-A", "--chain", "-p", "35px"]), HATCH), 0);
    // not measured for other models: only the minimum length, from the Brother reference
    let model = |name| shown(&["--model", name, "-p", "35px"]);
    assert_eq!(size(&model("PT-P750W")).0, 174 * 8);
    assert_eq!(count(&model("PT-D600"), HATCH), 0);
}

#[test]
fn q_193_unknown_tape_and_margins() {
    // width in px of a known tape: strip at the edges, margins of an unknown printer not shown
    let forced = |args: &[&str]| shown_by(CliRunner::new(), &[&["-P"], args].concat());
    let png = forced(&["--force-tape-width", "76", "-p", "300px"]);
    assert_eq!(size(&png), (300 * 8, 84 * 8));
    assert_eq!((count(&png, MARGIN), count(&png, HATCH)), (0, 0));
    assert!(count(&png, STRIP) > 0);
    // --margin is known
    let png = forced(&[
        "--force-tape-width",
        "76",
        "--margin",
        "20px:30px",
        "-p",
        "250px",
    ]);
    assert_eq!(size(&png).0, 300 * 8);
    assert!(count(&png, MARGIN) > 0);
    // any other width and lp: only the print width
    for png in [
        forced(&["--force-tape-width", "100", "-p", "300px"]),
        forced(&["-L", "--lp-width-px", "100", "-p", "300px"]),
    ] {
        assert_eq!(size_on(&png, 100), (300 * 8, 100 * 8));
        assert_eq!((count(&png, MARGIN), count(&png, STRIP)), (0, 0));
    }
}

#[test]
fn q_193_magnification() {
    let scale = |length: u32| {
        let length = format!("--fixed-length={length}px");
        let png = shown(&["-A", &length, "x"]);
        size(&png).1 / 84
    };
    assert_eq!(scale(200), 8);
    assert_eq!(scale(372), 6);
    // at least 4
    assert_eq!(scale(2000), 4);
    // as long as the image stays below 16,000 px
    assert_eq!(scale(5000), 3);
    assert_eq!(scale(7000), 2);
    let (width, _) = rgb(&shown(&["-A", "--fixed-length=7000px", "x"])).dimensions();
    assert!(width < 16_000, "{width}");
}

#[test]
fn fr_out_06_vmargin_in_the_preview() {
    // edge of 4 px, so 6 px of 10 at the top of the first 200 px, none after them
    let png = shown(&[
        "--multi-label",
        "-A",
        "--vmargin",
        "10px:0",
        "-p",
        "200px",
        "--vmargin",
        "0",
        "-p",
        "100px",
    ]);
    let (_, height) = size(&png);
    let scale = usize::try_from(height / 84).unwrap();
    let area = count(&png, VMARGIN);
    // magnified and in original size
    assert_eq!(area, 6 * 200 * (scale * scale + 1));
}

#[test]
fn fr_prv_01_original_size() {
    // above the magnified view: 219 x 84 dots, one pixel each, from the same column on
    let png = shown(&["--multi-label", "--invert", "-p", "35px"]);
    let image = rgb(&png);
    let top = 190;
    assert_eq!(size(&png), (219 * 8, 84 * 8));
    let black = |y: u32| -> Vec<u32> {
        (0..image.width())
            .filter(|&x| image.get_pixel(x, y).0 == [0; 3])
            .collect()
    };
    // 156 px blank tape, 14 px margin, 35 px label
    assert_eq!(black(top + 40), (360..395).collect::<Vec<_>>());
    // 4 px at the edges of the tape are not printed
    let rows = (top..top + 84).filter(|&y| image.get_pixel(370, y).0 == [0; 3]);
    assert_eq!(
        rows.collect::<Vec<_>>(),
        (top + 4..top + 80).collect::<Vec<_>>()
    );
    // neither the margins nor the blank tape have a measure there
    let measure = [0xb0, 0x71, 0x3c];
    let measured = image.enumerate_pixels().filter(|(_, _, p)| p.0 == measure);
    assert!(measured.map(|(_, y, _)| y).min() > Some(top + 84 + 130));
    // high resolution: as large as at normal resolution, two dots along the tape in one pixel,
    // gray if only one of them is black: 14 px margin at 360 dpi, 21 black dots
    let png = shown(&[
        "--multi-label",
        "-A",
        "-H",
        "--invert",
        "-p",
        "21px",
        "--no-invert",
        "-p",
        "400px",
    ]);
    let image = rgb(&png);
    let start = 190 + 7;
    let row: Vec<u8> = (start - 1..start + 12)
        .map(|x| image.get_pixel(x, top + 40).0[0])
        .collect();
    let mut expected = vec![0xe3];
    expected.extend([0; 10]);
    expected.extend([127, 255]);
    assert_eq!(row, expected);
    // not again if the piece is so long that it is not magnified: 990 mm at 360 x 720 dpi
    let png = shown_by(
        CliRunner::new().multi_label(),
        &[
            "-P",
            "--tape-width",
            "36",
            "--model",
            "PT-P900",
            "-H",
            "--fixed-length=990",
            "x",
        ],
    );
    assert!(rgb(&png).height() < 375 + 2 * 510 + 200);
    let box_height = rgb(&png).height() - 375;
    assert!((400..600).contains(&box_height), "{box_height}");
}

/// The length of a strip of all copies does not overflow.
#[test]
fn fr_prv_01_most_copies() {
    let png = shown(&["--copies", "4294967295", "--cut-every", "0", "x"]);
    assert!(rgb(&png).width() > 0);
}
