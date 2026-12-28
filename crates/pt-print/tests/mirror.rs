// SPDX-License-Identifier: GPL-3.0-only
//! FR-OUT-04 (M9.3, Q-117): `--mirror` mirrors every label along the tape in the rendering
//! layer, the same image for every output.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};

use common::CliRunner;
use pt_print_protocol::testing::{STATUS_REQUEST, annotated, fixtures};
use pt_print_render::Bitmap;
use pt_print_transport::mock::MockTransport;

/// Writes `args` with a forced width of 76 px to `<dir>/<name>`; the exit code must be 0.
fn png(runner: &CliRunner, dir: &Path, name: &str, args: &[&str]) -> PathBuf {
    let file = dir.join(name);
    let outcome = runner.invoke(
        ["--force-tape-width", "76", "-w", file.to_str().unwrap()]
            .iter()
            .chain(args)
            .copied(),
    );
    assert_eq!(outcome.code, 0, "{outcome:?}");
    file
}

fn read(path: &Path) -> Bitmap {
    Bitmap::from_png(&std::fs::read(path).unwrap()).unwrap()
}

const LABEL: &[&str] = &["-t", "Hallo", "-c", "-p", "3mm"];

#[test]
fn fr_out_04_png_mirrored() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CliRunner::new();
    let normal = read(&png(&runner, dir.path(), "normal.png", LABEL));
    let args: Vec<&str> = ["--mirror"].iter().chain(LABEL).copied().collect();
    let mirrored = read(&png(&runner, dir.path(), "mirrored.png", &args));
    assert_ne!(mirrored, normal);
    assert_eq!(mirrored, normal.mirror_along());
}

#[test]
fn fr_out_04_every_section_on_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CliRunner::new().multi_label();
    let sections = ["-t", "A1", "-C", "-t", "B22", "-p", "2mm"];
    png(&runner, dir.path(), "n.png", &sections);
    let args: Vec<&str> = ["--mirror"].iter().chain(&sections).copied().collect();
    png(&runner, dir.path(), "m.png", &args);
    for number in [1, 2] {
        let normal = read(&dir.path().join(format!("n-{number}.png")));
        let mirrored = read(&dir.path().join(format!("m-{number}.png")));
        assert_eq!(mirrored, normal.mirror_along(), "section {number}");
    }
}

/// The raster lines sent to a PT-P710BT for `args`.
fn raster_lines(args: &[&str]) -> Vec<String> {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
    let outcome = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .invoke(args.iter().copied());
    assert_eq!(outcome.code, 0, "{outcome:?}");
    annotated(&mock)
        .lines()
        .filter(|line| line.starts_with("47 "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn fr_out_04_printer_gets_the_mirrored_image() {
    let normal = raster_lines(LABEL);
    let args: Vec<&str> = ["--mirror"].iter().chain(LABEL).copied().collect();
    let mut mirrored = raster_lines(&args);
    assert_ne!(mirrored, normal);
    // No printer mirror bit: the raster lines come in the opposite order.
    mirrored.reverse();
    assert_eq!(mirrored, normal);
}

#[test]
fn fr_out_04_lp_mirrored_then_rotated() {
    let runner = CliRunner::new();
    assert_eq!(runner.invoke(["-L"].iter().chain(LABEL).copied()).code, 0);
    assert_eq!(
        runner
            .invoke(["-L", "--mirror"].iter().chain(LABEL).copied())
            .code,
        0
    );
    let jobs = runner.spooler().jobs();
    let normal = Bitmap::from_png(&jobs[0].png).unwrap();
    let mirrored = Bitmap::from_png(&jobs[1].png).unwrap();
    // Rotated by 90°: the label runs along y; mirroring along the tape flips the rows.
    assert_eq!(
        (mirrored.width(), mirrored.height()),
        (normal.width(), normal.height())
    );
    for y in 0..normal.height() {
        for x in 0..normal.width() {
            assert_eq!(mirrored.get(x, normal.height() - 1 - y), normal.get(x, y));
        }
    }
}

#[test]
fn fr_cfg_02_mirror_key_and_no_mirror() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "mirror = true\n").unwrap();
    let plain = CliRunner::new();
    let normal = read(&png(&plain, dir.path(), "n.png", LABEL));
    let runner = CliRunner::new().config_path(&config);
    let from_file = read(&png(&runner, dir.path(), "f.png", LABEL));
    assert_eq!(from_file, normal.mirror_along());
    let args: Vec<&str> = ["--no-mirror"].iter().chain(LABEL).copied().collect();
    assert_eq!(read(&png(&runner, dir.path(), "o.png", &args)), normal);
}
