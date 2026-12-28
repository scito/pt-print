// SPDX-License-Identifier: GPL-3.0-only
//! In-process CLI tests of the configuration file (M6, FR-CFG-01…04, FR-CLI-11): finding and
//! reading the file, precedence of the command line, `--no-<switch>`, messages and exit codes.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::{Path, PathBuf};

use common::{CliRunner, Outcome};

/// A temporary directory with `config.toml` containing `text`.
fn config(text: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

/// `-w` with a forced width: renders without a printer.
fn png(runner: &CliRunner, dir: &Path, args: &[&str]) -> Outcome {
    let out = dir.join("out.png");
    runner.invoke(
        ["--force-tape-width", "76", "-w", out.to_str().unwrap()]
            .iter()
            .chain(args)
            .copied(),
    )
}

#[test]
fn fr_cfg_01_default_file_is_read() {
    let (dir, path) = config("font-size = 20\n");
    let outcome = png(
        &CliRunner::new().config_path(&path),
        dir.path(),
        &["-t", "x"],
    );
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert!(
        outcome.stdout.starts_with("setting font size=20\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_cfg_01_missing_default_file_is_silent() {
    let dir = tempfile::tempdir().unwrap();
    let runner = CliRunner::new().config_path(dir.path().join("none.toml"));
    let outcome = png(&runner, dir.path(), &["-t", "x"]);
    assert_eq!((outcome.code, outcome.stderr.as_str()), (0, ""));
    assert!(outcome.stdout.starts_with("choosing font size="));
}

#[test]
fn fr_cfg_01_config_option() {
    let (dir, path) = config("font-size = 12\n");
    let outcome = png(
        &CliRunner::new(),
        dir.path(),
        &["--config", path.to_str().unwrap(), "-t", "x"],
    );
    assert!(
        outcome.stdout.starts_with("setting font size=12\n"),
        "{outcome:?}"
    );
    let missing = dir.path().join("missing.toml");
    let outcome = png(
        &CliRunner::new(),
        dir.path(),
        &["--config", missing.to_str().unwrap(), "-t", "x"],
    );
    // the operating system's text, e.g. "No such file or directory (os error 2)"
    let reason = std::fs::read_to_string(&missing).unwrap_err();
    assert_eq!(
        (outcome.code, outcome.stderr),
        (
            1,
            format!(
                "could not read config file '{}': {reason}\n",
                missing.display()
            )
        )
    );
}

#[test]
fn fr_cfg_01_no_config() {
    let (dir, path) = config("font-size = 20\n");
    let outcome = png(
        &CliRunner::new().config_path(&path),
        dir.path(),
        &["--no-config", "-t", "x"],
    );
    assert!(
        outcome.stdout.starts_with("choosing font size="),
        "{outcome:?}"
    );
}

#[test]
fn fr_cfg_01_debug_names_the_file() {
    let (dir, path) = config("font-size = 20\n");
    let outcome = png(
        &CliRunner::new().config_path(&path),
        dir.path(),
        &["--debug", "-p", "3px"],
    );
    assert!(
        outcome
            .stdout
            .starts_with(&format!("using config file '{}'\n", path.display())),
        "{outcome:?}"
    );
    // debug from the file counts too
    let (dir, path) = config("debug = true\n");
    let outcome = png(
        &CliRunner::new().config_path(&path),
        dir.path(),
        &["-p", "3px"],
    );
    assert!(
        outcome.stdout.starts_with("using config file"),
        "{outcome:?}"
    );
    let outcome = png(&CliRunner::new(), dir.path(), &["--debug", "-p", "3px"]);
    assert!(
        outcome.stdout.starts_with("no config file found\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_cfg_03_command_line_wins() {
    let (dir, path) = config("font-size = 20\n");
    let outcome = png(
        &CliRunner::new().config_path(&path),
        dir.path(),
        &["--font-size", "10", "-t", "x"],
    );
    assert!(
        outcome.stdout.starts_with("setting font size=10\n"),
        "{outcome:?}"
    );
}

#[test]
fn fr_cfg_03_no_switch_turns_off_the_file() {
    // markdown from the file makes a font file invalid (V4); --no-markdown switches it off
    let (dir, path) = config("markdown = true\n");
    let runner = CliRunner::new().config_path(&path);
    let outcome = png(&runner, dir.path(), &["--font", "x.ttf", "-p", "3px"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "pt-print: Option --markdown requires a font name, not a font file: Invalid argument\n"
        )
    );
    let outcome = png(
        &runner,
        dir.path(),
        &["--no-markdown", "--font", "x.ttf", "-p", "3px"],
    );
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fr_cfg_04_transport_from_file_counts_for_checks() {
    let (_dir, path) = config("transport = \"lp\"\n");
    let outcome = CliRunner::new().config_path(&path).invoke(["--info"]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome.stderr.contains("can't be used with --lp"),
        "{outcome:?}"
    );
    // a transport on the command line replaces the one of the file
    let outcome = CliRunner::new().config_path(&path).invoke(["-U", "--info"]);
    assert_eq!(outcome.code, 5, "{outcome:?}");
}

#[test]
fn fr_cfg_04_errors_exit_1() {
    let (dir, path) = config("colour = \"red\"\n");
    let outcome = png(
        &CliRunner::new().config_path(&path),
        dir.path(),
        &["-t", "x"],
    );
    assert_eq!(
        (outcome.code, outcome.stderr),
        (
            1,
            format!("config file '{}': unknown key 'colour'\n", path.display())
        )
    );
    assert!(!dir.path().join("out.png").exists());
}

#[test]
fn fr_cli_05_help_and_version_read_no_config() {
    let (_dir, path) = config("this is not toml");
    for args in [
        &["--help"][..],
        &["--version"],
        &["--list-supported"],
        &["--usage"],
    ] {
        let outcome = CliRunner::new()
            .config_path(&path)
            .invoke(args.iter().copied());
        assert_eq!(outcome.code, 0, "{args:?} {outcome:?}");
    }
}

/// The names of the fields that are `None`, from the `Debug` output, so that a new key cannot be
/// forgotten here.
fn unset_fields(values: &pt_print_core::ConfigValues) -> Vec<String> {
    format!("{values:#?}")
        .lines()
        .filter_map(|line| line.trim().strip_suffix(": None,"))
        .map(str::to_owned)
        .collect()
}

#[test]
fn fr_ins_03_example_config_is_valid() {
    let file = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/config.example.toml"
    ));
    let text = std::fs::read_to_string(file).unwrap();
    // as shipped (all commented out) and with every line switched on
    pt_print_core::parse_config(file, &text, pt_print_core::Platform::Linux).unwrap();
    let enabled = text
        .lines()
        .filter_map(|line| line.strip_prefix("# "))
        .filter(|line| {
            line.split_once(" = ")
                .is_some_and(|(key, _)| key.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
        })
        .collect::<Vec<_>>()
        .join("\n");
    let values =
        pt_print_core::parse_config(file, &enabled, pt_print_core::Platform::Linux).unwrap();
    assert_eq!(
        values.lp_options.as_deref(),
        Some("-d Label_Printer -o media=Custom.24x100mm")
    );
    // every key of FR-CFG-02: only the keys that the platform ignores stay unset
    assert_eq!(unset_fields(&values), ["bt_port"]);
    let values =
        pt_print_core::parse_config(file, &enabled, pt_print_core::Platform::MacOs).unwrap();
    assert_eq!(unset_fields(&values), ["bt_address", "bt_channel"]);
}

#[test]
fn fr_cfg_03_short_option_of_the_font_size_wins() {
    // Q-208: `-s auto` resets the size of the file
    let (dir, path) = config("font-size = 20\n");
    let runner = CliRunner::new().config_path(&path);
    for (size, message) in [
        ("8", "setting font size=8\n"),
        ("auto", "choosing font size="),
    ] {
        let outcome = png(&runner, dir.path(), &["-s", size, "x"]);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        assert!(outcome.stdout.starts_with(message), "{outcome:?}");
    }
    // messages name the long option
    let outcome = png(&runner, dir.path(), &["-s", "big", "x"]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    assert!(
        outcome
            .stderr
            .contains("invalid value for --font-size: 'big'"),
        "{outcome:?}"
    );
}
