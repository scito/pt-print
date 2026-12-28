// SPDX-License-Identifier: GPL-3.0-only
//! The image of `-P`: the piece from cut to cut with margins, blank tape and scales (FR-PRV-01,
//! M13.4, Q-192, Q-193, Q-198). Goldens in `tests/golden/preview/`.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::CliRunner;
use pt_print_protocol::testing::{STATUS_REQUEST, fixtures};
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
/// Around the box: left and right, top and bottom.
const AROUND: (u32, u32) = (300, 345);

fn count(png: &[u8], color: [u8; 3]) -> usize {
    rgb(png).pixels().filter(|pixel| pixel.0 == color).count()
}

/// Size of the box; only if the header is not wider.
fn size(png: &[u8]) -> (u32, u32) {
    let (width, height) = rgb(png).dimensions();
    (width - AROUND.0, height - AROUND.1)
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
    let png = shown(&["-A", "Cable 1", "-C", "Cable 2 / Backup"]);
    assert_golden_color("fr-prv-01-two-labels", &png);
    // -C cuts every page, so the blank tape at the start is cut off without -A too
    assert_eq!(count(&png, HATCH), 0);
    assert_eq!(shown(&["Cable 1", "-C", "Cable 2 / Backup"]), png);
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

#[test]
fn fr_prv_01_same_with_the_printer() {
    let printer = |args: &[&str]| {
        let mock = MockTransport::new();
        mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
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
        assert_eq!(size(&png), (300 * 8, 100 * 8));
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
    assert_eq!(area, 6 * 200 * scale * scale);
}
