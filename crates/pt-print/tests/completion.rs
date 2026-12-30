// SPDX-License-Identifier: GPL-3.0-only
//! Shell completion end to end (FR-EXT-12): the files of the packages in Bash, Zsh and Fish with
//! the real program. A shell that is not installed is skipped, unless `PT_PRINT_TEST_SHELLS` is
//! set, as in CI.

#![cfg(unix)]
// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::{Command, Output};

const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packaging/completions");

/// Files of the working directory of the shells.
const LABELS: [&str; 4] = ["label.png", "my label.png", "note.txt", "other.pdf"];

fn directory() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    for file in LABELS {
        std::fs::write(directory.path().join(file), "").unwrap();
    }
    // instead of the Bluetooth service of the computer
    let program = directory.path().join("bluetoothctl");
    let script = "#!/bin/sh\necho 'Device EC:79:49:00:11:22 PT-P710BT1234'\n";
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    directory
}

/// `program` in `directory`, where it finds `pt-print` and the `bluetoothctl` of the tests.
fn command(program: &str, directory: &Path) -> Command {
    let built = Path::new(env!("CARGO_BIN_EXE_pt-print")).parent().unwrap();
    let mut path = vec![directory.to_owned(), built.to_owned()];
    path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
    let mut command = Command::new(program);
    command
        .current_dir(directory)
        .env("PATH", std::env::join_paths(path).unwrap())
        .env("HOME", directory)
        .env("XDG_CONFIG_HOME", directory)
        .env_remove("COMPLETE");
    command
}

fn lines(output: &Output) -> Vec<String> {
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(errors, "", "the shell reports errors");
    let text = String::from_utf8(output.stdout.clone()).unwrap();
    text.lines().map(str::to_owned).collect()
}

/// Runs `script` in `shell`; `None` if it is not installed.
fn run(shell: &str, arguments: &[&str], script: &str) -> Option<Vec<String>> {
    let directory = directory();
    let mut command = command(shell, directory.path());
    match command.args(arguments).arg(script).output() {
        Ok(output) => Some(lines(&output)),
        Err(error) => {
            assert!(
                std::env::var_os("PT_PRINT_TEST_SHELLS").is_none(),
                "{shell}: {error}"
            );
            None
        }
    }
}

/// The words of Bash as at a Tab at the end of `line`.
fn bash(line: &str, words: &[&str], current: &str) -> Option<Vec<String>> {
    let script = format!(
        "source '{FILES}/pt-print.bash'\n\
         COMP_LINE=\"{line}\"; COMP_POINT=${{#COMP_LINE}}; COMP_WORDS=({}); \
         COMP_CWORD=$((${{#COMP_WORDS[@]}} - 1))\n\
         complete -p pt-print >/dev/null\n\
         _pt_print pt-print \"{current}\" ''\n\
         for reply in \"${{COMPREPLY[@]}}\"; do echo \"$reply\"; done",
        words.join(" ")
    );
    run("bash", &["--norc", "--noprofile", "-c"], &script)
}

#[test]
fn fr_ext_12_bash() {
    let check = |line, words: &[&str], current, expected: &[&str]| {
        if let Some(found) = bash(line, words, current) {
            assert_eq!(found, expected, "{line}");
        }
    };
    check(
        "pt-print --ali",
        &["pt-print", "--ali"],
        "--ali",
        &["--align"],
    );
    check(
        "pt-print --align ",
        &["pt-print", "--align", "''"],
        "",
        &["left", "center", "right"],
    );
    // Bash ends a word at `=`; a blank in a value is quoted
    check(
        "pt-print --frame=dou",
        &["pt-print", "--frame", "=", "dou"],
        "dou",
        &["double"],
    );
    check(
        "pt-print -i my",
        &["pt-print", "-i", "my"],
        "my",
        &[r"my\ label.png"],
    );
}

#[test]
#[cfg(all(target_os = "linux", feature = "bluetooth"))]
fn fr_ext_12_bash_bluetooth_address() {
    let words = ["pt-print", "-B", "EC", ":", "79", ":"];
    if let Some(found) = bash("pt-print -B EC:79:", &words, "") {
        assert_eq!(found, ["49:00:11:22"]);
    }
}

#[test]
fn fr_ext_12_zsh() {
    // `_describe` shows the suggestions; here it prints them.
    let zsh = |words: &str| {
        let script = format!(
            "fpath=('{FILES}' $fpath); autoload -Uz compinit; compinit -D -u\n\
             _describe() {{ print -l -- ${{(P)3}} }}\n\
             words=({words}); CURRENT=$#words\n\
             ${{_comps[pt-print]}}"
        );
        run("zsh", &["-f", "-c"], &script)
    };
    if let Some(found) = zsh("pt-print --ali") {
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("--align:Align the lines"), "{found:?}");
    }
    if let Some(found) = zsh("pt-print --frame=dou") {
        assert_eq!(found, ["--frame=double"]);
    }
    if let Some(found) = zsh(r"pt-print -i 'my\ l'") {
        assert_eq!(found, ["my label.png"]);
    }
}

#[test]
fn fr_ext_12_fish() {
    let fish = |line: &str| {
        let script = format!("source '{FILES}/pt-print.fish'; complete -C \"{line}\"");
        run("fish", &["--no-config", "-c"], &script)
    };
    if let Some(found) = fish("pt-print --ali") {
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("--align\tAlign the lines"),
            "{found:?}"
        );
    }
    if let Some(found) = fish("pt-print --align ") {
        assert_eq!(found, ["left", "center", "right"]);
    }
    if let Some(found) = fish("pt-print -i my") {
        assert_eq!(found, ["my label.png"]);
    }
}

/// The program itself: the script, an unknown shell, and no effect if the variable is empty.
#[test]
fn fr_ext_12_environment_variable() {
    let directory = directory();
    let program = |value: &str| {
        let mut command = command(env!("CARGO_BIN_EXE_pt-print"), directory.path());
        command.env("COMPLETE", value).output().unwrap()
    };
    for (shell, part) in [
        ("bash", "complete "),
        ("zsh", "compdef "),
        ("fish", "complete "),
        ("powershell", "Register-ArgumentCompleter "),
        ("pwsh", "Register-ArgumentCompleter "),
    ] {
        let output = program(shell);
        assert!(output.status.success(), "{shell}");
        assert!(
            lines(&output).iter().any(|line| line.contains(part)),
            "{shell}"
        );
    }
    let unknown = program("tcsh");
    assert_eq!(unknown.status.code(), Some(64));
    let message = String::from_utf8(unknown.stderr).unwrap();
    assert!(
        message.starts_with("pt-print: unknown shell `tcsh`"),
        "{message}"
    );
    assert!(
        message.ends_with("`bash`, `fish`, `powershell`, `zsh`\n"),
        "{message}"
    );
    let mut normal = command(env!("CARGO_BIN_EXE_pt-print"), directory.path());
    let normal = normal
        .env("COMPLETE", "")
        .arg("--version")
        .output()
        .unwrap();
    assert!(lines(&normal)[0].starts_with("pt-print "));
}
