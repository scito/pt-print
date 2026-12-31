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

/// The file has the range of the command line; before, more copies than that printed one label.
#[test]
fn fr_cfg_02_range_of_numbers() {
    for (key, last) in [
        ("copies", 4_294_967_295_u64),
        ("timeout", 4_294_967_295),
        // Q-249
        ("lp-dpi", 2400),
        ("lp-width-px", 2400),
    ] {
        let (_dir, file) = config(&format!("{key} = {last}\n"));
        let largest = CliRunner::new()
            .config_path(&file)
            .invoke(["--show-config"]);
        assert_eq!(largest.code, 0, "{largest:?}");

        let beyond = (last + 1).to_string();
        let (_dir, file) = config(&format!("{key} = {beyond}\n"));
        let runner = CliRunner::new().config_path(&file);
        let outcome = runner.invoke(["-L", "A"]);
        assert_eq!(outcome.code, 1, "{outcome:?}");
        let message = format!("invalid value for '{key}'");
        assert!(outcome.stderr.contains(&message), "{outcome:?}");
        assert_eq!(runner.spooler().jobs().len(), 0);

        let option = format!("--{key}");
        let outcome = CliRunner::new().invoke([&option, beyond.as_str(), "-L", "A"]);
        assert_eq!(
            outcome.stderr,
            format!("pt-print: invalid value for --{key}: '{beyond}'\n")
        );
    }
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
        .collect::<Vec<_>>();
    // every key of FR-CFG-02
    let mut keys: Vec<_> = enabled
        .iter()
        .filter_map(|line| Some(line.split_once(" = ")?.0))
        .collect();
    let mut known: Vec<_> = pt_print_core::OptionId::keys()
        .map(pt_print_core::OptionId::long)
        .collect();
    keys.sort_unstable();
    known.sort_unstable();
    assert_eq!(keys, known);
    let enabled = enabled.join("\n");
    let values =
        pt_print_core::parse_config(file, &enabled, pt_print_core::Platform::Linux).unwrap();
    assert_eq!(
        values.global.lp_options.as_deref(),
        Some("-d Label_Printer -o media=Custom.24x100mm")
    );
    // only the keys that the platform ignores stay unset
    assert_eq!(values.global.bt_port, None);
    let values =
        pt_print_core::parse_config(file, &enabled, pt_print_core::Platform::MacOs).unwrap();
    assert_eq!(values.global.bt_address, None);
    assert_eq!(values.global.bt_channel, None);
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

/// FR-EXT-19: `--show-config` shows the values of the file and of the command line and prints
/// nothing; settings after the first print command do not count.
#[test]
fn fr_ext_19_show_config() {
    let (_dir, path) = config("font = \"Roboto:bold\"\nmarkdown = true\ncopies = 2\n");
    let outcome = CliRunner::new().config_path(&path).invoke([
        "--show-config",
        "-a",
        "r",
        "--no-markdown",
        "--feed",
        "20",
        "-t",
        "x",
        "-a",
        "c",
        "--copies",
        "3",
    ]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (0, ""),
        "{outcome:?}"
    );
    assert_eq!(
        outcome.stdout,
        format!(
            "# config file '{}'\n\
             font = \"Roboto:bold\"  # config file\n\
             align = \"right\"  # command line\n\
             copies = 3  # command line\n\
             markdown = false  # command line\n\
             margin = \"20px\"  # command line\n",
            path.display()
        )
    );
    // the output can be used as the file
    let (_dir2, copy) = config(&outcome.stdout);
    let again = CliRunner::new()
        .config_path(&copy)
        .invoke(["--show-config"]);
    assert_eq!(again.code, 0, "{again:?}");
    assert!(
        again.stdout.contains("\nmarkdown = false  # config file\n"),
        "{again:?}"
    );
    // every switch is a boolean, also the order-dependent ones
    let switches = CliRunner::new().invoke([
        "--show-config",
        "--no-config",
        "--tight-lines",
        "-W",
        "-r",
        "--no-rotate",
        "-m",
        "--dither",
    ]);
    assert_eq!(
        switches.stdout,
        "# no config file\n\
         dither = \"pairs\"  # command line\n\
         tight-lines = true  # command line\n\
         wrap = true  # command line\n\
         rotate = false  # command line\n\
         markdown = true  # command line\n"
    );
    // -v: all keys; the rules of FR-CLI-06 are not checked
    let all = CliRunner::new().invoke(["--show-config", "-v", "--no-config", "-a", "c", "-a", "r"]);
    assert_eq!(all.code, 0, "{all:?}");
    assert!(
        all.stdout
            .starts_with("# no config file\nfont = \"auto\"  # default\n")
    );
    // without a print command the last value counts
    assert!(
        all.stdout.contains("\nalign = \"right\"  # command line\n"),
        "{all:?}"
    );
    assert!(!all.stdout.contains("bt-port"), "{all:?}");
    // a file with an error is reported
    let (_dir3, bad) = config("colour = 1\n");
    let outcome = CliRunner::new().config_path(&bad).invoke(["--show-config"]);
    assert_eq!(outcome.code, 1, "{outcome:?}");
}

/// FR-EXT-19: `--show-config` knows every key of the README.
#[test]
fn fr_ext_19_keys_of_the_readme() {
    let readme = include_str!("../../../README.md");
    let line = readme
        .lines()
        .find(|line| line.starts_with("The keys are the long option names without `--`: "))
        .unwrap();
    let list = line
        .split(": ")
        .nth(1)
        .unwrap()
        .split(". Keys of")
        .next()
        .unwrap();
    let keys: Vec<&str> = list
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|word| !word.starts_with('"'))
        .collect();
    let known: Vec<&str> = pt_print_core::OptionId::keys()
        .map(pt_print_core::OptionId::long)
        .collect();
    assert_eq!(keys, known);
}

/// FR-CFG-05: a switch of the command line that switches off the other one of the file (FR-CLI-12)
/// also does so in the output, which stays a valid file.
#[test]
fn fr_cfg_05_debug_and_quiet_as_in_effect() {
    for (file, option, shown) in [
        (
            "quiet = true\n",
            "--debug",
            "debug = true  # command line\nquiet = false  # command line\n",
        ),
        ("quiet = true\n", "-v", "\nquiet = false  # command line\n"),
        (
            "debug = true\n",
            "-q",
            "debug = false  # command line\nquiet = true  # command line\n",
        ),
        (
            "quiet = true\n",
            "--chain",
            "\nquiet = true  # config file\n",
        ),
        (
            "quiet = false\n",
            "--debug",
            "\nquiet = false  # config file\n",
        ),
    ] {
        let (_dir, path) = config(file);
        let outcome = CliRunner::new()
            .config_path(&path)
            .invoke(["--show-config", option]);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        assert!(
            outcome.stdout.contains(shown),
            "{file}{option}: {outcome:?}"
        );
        let (_dir, copied) = config(&outcome.stdout);
        let again = CliRunner::new()
            .config_path(&copied)
            .invoke(["--show-config"]);
        assert_eq!(again.code, 0, "{again:?}");
    }
}
