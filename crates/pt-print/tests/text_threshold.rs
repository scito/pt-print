// SPDX-License-Identifier: GPL-3.0-only
//! FR-TXT-06 (M9.10, Q-126): `--text-threshold <1-100>` and the configuration key
//! `text-threshold` set the coverage from which a dot of text is black; only the default depends
//! on the resolution (44, with `--high-resolution` 36).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};

use common::{CliRunner, Outcome};

/// Renders "Hallo" with `args` into `dir/out.png` and returns the outcome and the PNG.
fn png(runner: &CliRunner, dir: &Path, args: &[&str]) -> (Outcome, Option<Vec<u8>>) {
    let out = dir.join("out.png");
    let _ = std::fs::remove_file(&out);
    let outcome = runner.invoke(
        ["--force-tape-width", "76", "-w", out.to_str().unwrap()]
            .iter()
            .chain(args)
            .chain(&["-t", "Hallo"])
            .copied(),
    );
    (outcome, std::fs::read(&out).ok())
}

fn config(dir: &Path, text: &str) -> PathBuf {
    let path = dir.join("config.toml");
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn fr_txt_06_option_values() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CliRunner::new();
    for value in ["1", "44", "100"] {
        let (outcome, image) = png(&runner, dir.path(), &["--text-threshold", value]);
        assert_eq!(outcome.code, 0, "{value}: {outcome:?}");
        assert!(image.is_some(), "{value}");
    }
    for value in ["0", "101", "256", "x", "+5", "-1", "44.5", " 44"] {
        let (outcome, image) = png(&runner, dir.path(), &["--text-threshold", value]);
        assert_eq!(
            (outcome.code, outcome.stderr.as_str()),
            (
                1,
                format!("pt-print: invalid value for --text-threshold: '{value}'\n").as_str()
            ),
            "{value}"
        );
        assert!(image.is_none(), "{value}");
    }
}

#[test]
fn fr_txt_06_default_44_and_the_option_changes_the_weight() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CliRunner::new();
    let (_, default) = png(&runner, dir.path(), &[]);
    let (_, explicit) = png(&runner, dir.path(), &["--text-threshold", "44"]);
    let (_, heavy) = png(&runner, dir.path(), &["--text-threshold", "20"]);
    assert_eq!(default, explicit);
    assert_ne!(default, heavy);
}

#[test]
fn fr_cfg_02_text_threshold_key() {
    let dir = tempfile::tempdir().unwrap();
    let (_, heavy) = png(&CliRunner::new(), dir.path(), &["--text-threshold", "20"]);
    let (_, default) = png(&CliRunner::new(), dir.path(), &[]);
    let path = config(dir.path(), "text-threshold = 20\n");
    let from_file = CliRunner::new().config_path(&path);
    let (outcome, image) = png(&from_file, dir.path(), &[]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(image, heavy);
    // The command line wins (FR-CFG-03).
    let (_, image) = png(&from_file, dir.path(), &["--text-threshold", "44"]);
    assert_eq!(image, default);
    for value in ["0", "101", "\"44\""] {
        let path = config(dir.path(), &format!("text-threshold = {value}\n"));
        let (outcome, image) = png(&CliRunner::new().config_path(&path), dir.path(), &[]);
        assert_eq!(
            (outcome.code, outcome.stderr),
            (
                1,
                format!(
                    "config file '{}': invalid value for 'text-threshold'\n",
                    path.display()
                )
            ),
            "{value}"
        );
        assert!(image.is_none(), "{value}");
    }
}

#[test]
fn fr_txt_06_high_resolution_changes_only_the_default() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CliRunner::new();
    let (outcome, default) = png(&runner, dir.path(), &["-H"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    // The default is 36 with --high-resolution ...
    let (_, thirty_six) = png(&runner, dir.path(), &["-H", "--text-threshold", "36"]);
    assert_eq!(default, thirty_six);
    // ... a given value applies unchanged, also from the configuration file.
    let (_, given) = png(&runner, dir.path(), &["-H", "--text-threshold", "44"]);
    assert_ne!(default, given);
    let path = config(dir.path(), "text-threshold = 44\n");
    let (_, from_file) = png(&CliRunner::new().config_path(&path), dir.path(), &["-H"]);
    assert_eq!(from_file, given);
}
