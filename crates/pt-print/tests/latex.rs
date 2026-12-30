// SPDX-License-Identifier: GPL-3.0-only
//! FR-TEX (M12.5, Q-157): `--latex`, `--no-latex` and the configuration key `latex` set `$…$` in
//! texts as LaTeX formulas, also together with `-m`.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::Path;

use common::{CliRunner, Outcome};
use pt_print_render::Bitmap;

/// Renders with `args` into `dir/out.png` and returns the outcome and the PNG.
fn png(runner: &CliRunner, dir: &Path, args: &[&str]) -> (Outcome, Option<Vec<u8>>) {
    let out = dir.join("out.png");
    let _ = std::fs::remove_file(&out);
    let output = ["--force-tape-width", "76", "-w", out.to_str().unwrap()];
    let outcome = runner.invoke(output.iter().chain(args).copied());
    (outcome, std::fs::read(&out).ok())
}

fn image(args: &[&str]) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    let (outcome, image) = png(&CliRunner::new(), dir.path(), args);
    assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    image.unwrap()
}

#[test]
fn fr_tex_01_only_with_the_option() {
    let formula = image(&["--latex", "-t", "$x$"]);
    assert_ne!(formula, image(&["-t", "$x$"]));
    // the position does not matter, the last one of the pair wins
    assert_eq!(formula, image(&["-t", "$x$", "--latex"]));
    assert_eq!(formula, image(&["--no-latex", "-t", "$x$", "--latex"]));
    assert_eq!(
        image(&["-t", "$x$"]),
        image(&["--latex", "-t", "$x$", "--no-latex"])
    );
    // -m alone does not switch formulas on (Q-157 (1))
    assert_eq!(image(&["-m", "-t", "$x$"]), image(&["-m", "-t", r"\$x\$"]));
    assert_ne!(
        image(&["-m", "-t", "$x$"]),
        image(&["-m", "--latex", "-t", "$x$"])
    );
}

#[test]
fn fr_tex_01_line_breaks() {
    // \nu and \neq do not split, \n outside a formula does
    let (one, two) = (
        image(&["--latex", "-t", r"$\nu \neq 1$"]),
        image(&["--latex", "-t", r"a\n$\nu \neq 1$"]),
    );
    assert_ne!(one, two);
    assert_eq!(two, image(&["--latex", "-t", "a", "-n", r"$\nu \neq 1$"]));
    assert_eq!(two, image(&["--latex", "-t", "a\n$\\nu \\neq 1$"]));
    // the option after the text decides too
    assert_eq!(two, image(&["-t", r"a\n$\nu \neq 1$", "--latex"]));
}

#[test]
fn fr_cfg_02_latex_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "latex = true\n").unwrap();
    let from_file = CliRunner::new().config_path(&path);
    let text = ["-t", r"$\nu$"];
    let (outcome, with_key) = png(&from_file, dir.path(), &text);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    assert_eq!(with_key.unwrap(), image(&["--latex", "-t", r"$\nu$"]));
    let (_, off) = png(&from_file, dir.path(), &["--no-latex", "-t", r"$\nu$"]);
    assert_eq!(off.unwrap(), image(&text));
}

#[test]
fn fr_tex_02_errors_also_with_force() {
    let dir = tempfile::tempdir().unwrap();
    for (tex, message) in [
        (
            r"$\foo$",
            r"invalid formula '\foo': Undefined control sequence: \foo",
        ),
        (r"$\color{red}x$", "colors are not supported in formulas"),
        (r"$\text{字}$", r"no glyph for '字' in formula '\text{字}'"),
    ] {
        for force in [&[][..], &["-f"]] {
            let args = [force, &["--latex", "-t", tex]].concat();
            let (outcome, image) = png(&CliRunner::new(), dir.path(), &args);
            assert_eq!(outcome.code, 1, "{outcome:?}");
            assert!(outcome.stderr.contains(message), "{outcome:?}");
            assert!(image.is_none());
        }
    }
}

#[test]
fn v39_latex_with_wrap() {
    let run = |args: &[&str]| {
        let dir = tempfile::tempdir().unwrap();
        png(&CliRunner::new().multi_label(), dir.path(), args).0
    };
    run(&["--multi-label", "--latex", "-W", "--max-length", "30", "x"])
        .assert_einval("Option --latex can't be combined with --wrap");
    run(&[
        "--multi-label",
        "-m",
        "--latex",
        "-W",
        "--max-length",
        "30",
        "x",
    ])
    .assert_einval("Option --markdown can't be combined with --wrap");
    // only for a text block to which -W applies
    let outcome = run(&["--multi-label", "--latex", "-W", "--no-wrap", "x"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
}

#[test]
fn fr_tex_03_with_other_options() {
    for option in [
        &["--mirror"][..],
        &["--invert"],
        &["-r"],
        &["--rotate-repeat", "--fixed-length", "40"],
        &["-F", "--fixed-length", "40"],
        &["--max-length", "3"],
        &["--fixed-length", "40"],
        &["-H"],
    ] {
        let with = image(&[option, &["--latex", "-t", r"$\frac{a}{b}$"]].concat());
        assert_ne!(
            with,
            image(&["--latex", "-t", r"$\frac{a}{b}$"]),
            "{option:?}"
        );
    }
}

/// The first and the last row with a black dot.
fn inked_rows(args: &[&str]) -> (u32, u32) {
    let image = Bitmap::from_png(&image(args)).unwrap();
    let rows = || image.black().map(|(_, y)| y);
    (rows().min().unwrap(), rows().max().unwrap())
}

/// FR-TXT-07, D16: a formula that only consists of space has no ink, so it moves nothing.
#[test]
fn fr_tex_03_formula_without_ink() {
    for mode in [&["--latex"][..], &["-m", "--latex"]] {
        for size in ["auto", "20"] {
            let rows = |text: &str| inked_rows(&[mode, &["-s", size, "-t", text]].concat());
            for space in [r"$\,$", r"$\quad$"] {
                assert_eq!(rows(&format!("-{space}")), rows("-"), "{mode:?} {space}");
                let (alone, beside) = (rows(r"-\n="), rows(&format!(r"-{space}\n=")));
                assert_eq!(beside, alone, "{mode:?} {space}, two lines");
            }
        }
    }
}
