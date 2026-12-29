// SPDX-License-Identifier: GPL-3.0-only
//! One label by default, several only with `--multi-label` (FR-CLI-03, FR-CUT, V44, V45, M13.5,
//! Q-194, Q-195).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use common::{CliRunner, Outcome};
use pt_print_render::Bitmap;

/// Writes a PNG on 12 mm tape; the image if there is one.
fn write(runner: &CliRunner, args: &[&str]) -> (Outcome, Option<Bitmap>) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("label.png");
    let output = ["--tape-width", "12", "-w", file.to_str().unwrap()];
    let outcome = runner.invoke([args, &output].concat());
    let png = std::fs::read(&file).ok();
    (outcome, png.map(|png| Bitmap::from_png(&png).unwrap()))
}

fn label_by(runner: &CliRunner, args: &[&str]) -> Bitmap {
    let (outcome, label) = write(runner, args);
    assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    label.unwrap()
}

fn label(args: &[&str]) -> Bitmap {
    label_by(&CliRunner::new(), args)
}

fn assert_error(args: &[&str], message: &str) {
    let (outcome, _) = write(&CliRunner::new(), args);
    let expected = format!("pt-print: {message}: Invalid argument\n");
    assert_eq!((outcome.code, outcome.stderr), (1, expected), "{args:?}");
}

#[test]
fn q_194_settings_apply_to_the_whole_label() {
    let text = r"A\nBBBB";
    for (after, before) in [
        (&[text, "-a", "c"][..], &["-a", "c", text][..]),
        (&["a", "-p", "2", "--invert"], &["--invert", "a", "-p", "2"]),
        (&["a", "--frame", "b"], &["--frame", "a", "b"]),
        // Q-212
        (&["a", "-s", "8", "b"], &["-s", "8", "a", "b"]),
        (
            &["a", "--font", "Roboto Mono"],
            &["--font", "Roboto Mono", "a"],
        ),
        (
            &["a", "--vmargin", "2", "-c", "b"],
            &["--vmargin", "2", "a", "-c", "b"],
        ),
        // -n continues the text block after a setting
        (&["A", "-a", "r", "-n", "BBBB"], &["-a", "r", r"A\nBBBB"]),
    ] {
        assert_eq!(label(after), label(before), "{after:?}");
    }
    assert_ne!(label(&[text, "-a", "c"]), label(&[text]));
    // with --multi-label a setting after the text has no effect on it
    assert_eq!(label(&["--multi-label", text, "-a", "c"]), label(&[text]));
}

#[test]
fn v44_different_values() {
    let error =
        |option: &str| format!("--{option} is given with different values, use --multi-label");
    for (args, option) in [
        (&["-a", "l", "x", "-a", "r"][..], "align"),
        (&["--invert", "x", "--no-invert"], "invert"),
        (&["--no-frame", "x", "--frame"], "frame"),
        (&["--frame", "x", "--frame=round"], "frame"),
        (
            &["--max-length", "30", "x", "--max-length", "none"],
            "max-length",
        ),
        (
            &["--draw-stroke", "2px", "x", "--draw-stroke", "3px"],
            "draw-stroke",
        ),
        (&["--font", "Roboto", "x", "--font", "Roboto Mono"], "font"),
        (&["--code-font", "A", "x", "--code-font", "B"], "code-font"),
        (&["-s", "10", "x", "--font-size", "20"], "font-size"),
        (
            &["--symbol-fonts", "A", "x", "--symbol-fonts", "auto"],
            "symbol-fonts",
        ),
        // also before a -C of its own
        (&["-a", "l", "-a", "r"], "align"),
    ] {
        assert_error(args, &error(option));
    }
    // the same value is no contradiction, also in another notation
    let twice = [
        "-a",
        "c",
        r"A\nBB",
        "-a",
        "center",
        "--vmargin",
        "1cm:0",
        "--no-invert",
    ];
    let once = ["-a", "c", r"A\nBB", "--vmargin", "10:0"];
    let args = |args: &[&str]| label(&[args, &["--font-size", "4", "-f"]].concat());
    assert_eq!(args(&twice), args(&once));
    // global options: the last one wins
    assert_eq!(
        label(&["--text-threshold", "10", "x", "--text-threshold", "80"]),
        label(&["--text-threshold", "80", "x"])
    );
}

#[test]
fn v45_cut_between_print_commands() {
    let message = "--cut between print commands needs --multi-label";
    assert_error(&["a", "-C", "b"], message);
    assert_error(&["-a", "l", "a", "-C", "-a", "r", "b"], message);
    assert_error(&["a", "-C", "-n", "b"], message);
    // before and after the only label (Q-195 (2)), also with settings around it
    let plain = label(&["-a", "r", "a", "b"]);
    for args in [
        &["-C", "-a", "r", "a", "b"][..],
        &["a", "b", "-C", "-a", "r"],
        &["-C", "-C", "a", "-a", "r", "b", "-a", "r", "-C"],
    ] {
        assert_eq!(label(args), plain, "{args:?}");
    }
}

#[test]
fn v26_only_with_multi_label() {
    assert_error(
        &["--multi-label", "a", "-a", "r", "-n", "b"],
        "Option --align can't be used between --text and --newline",
    );
}

#[test]
fn q_214_fonts_from_a_line_on() {
    let multi = |args: &[&str]| label(&[&["--multi-label"], args].concat());
    // no error, and the first line keeps the automatic size
    let title = multi(&["-t", "Title", "-s", "8", "-n", "Subtitle"]);
    assert_ne!(title, multi(&["-s", "8", "-t", "Title", "-n", "Subtitle"]));
    assert_ne!(title, multi(&["-t", "Title", "-n", "Subtitle"]));
    // `\n` lines inherit it, and so do the following blocks
    let lines = multi(&["-t", "Title", "-s", "8", "-n", "b", "-n", "c"]);
    assert_eq!(lines, multi(&["-t", "Title", "-s", "8", "-n", r"b\nc"]));
    assert_eq!(
        multi(&["-t", "Title", "-s", "8", "-n", "b", "-t", "c"]),
        multi(&["-t", "Title", "-s", "8", "-n", "b", "-s", "8", "-t", "c"])
    );
    let mono = ["-t", "Title", "--font", "Roboto Mono", "-n", "b"];
    assert_ne!(multi(&mono), multi(&["-t", "Title", "-n", "b"]));
    // Q-218
    let bold = ["--symbol-fonts", "Noto Emoji:bold"];
    let second = multi(&[&["-t", "🔋"], &bold[..], &["-n", "🔋"]].concat());
    assert_ne!(second, multi(&["-t", "🔋", "-n", "🔋"]));
    assert_ne!(
        second,
        multi(&[&bold[..], &["-t", "🔋", "-n", "🔋"]].concat())
    );
    // without --multi-label the whole label
    assert_eq!(
        label(&["-t", "Title", "-s", "8", "-n", "b"]),
        label(&["-s", "8", "-t", "Title", "-n", "b"])
    );
}

#[test]
fn fr_txt_01b_unicode_characters() {
    let omega = label(&["10 k\u{3a9}", "-n", "b"]);
    assert_eq!(label(&[r"10 k\u03a9", "-n", "b"]), omega);
    assert_eq!(label(&["-t", r"10 k\u{3A9}\nb"]), omega);
    assert_eq!(
        label(&["-t", "a", "-n", r"\u00b5"]),
        label(&["-t", "a", "-n", "µ"])
    );
    // -m: a character, no marker; not in code
    assert_eq!(label(&["-m", r"\u002aa\u002a"]), label(&["-m", r"\*a\*"]));
    assert_ne!(label(&["-m", r"`\u00b5`"]), label(&["-m", "`µ`"]));
    assert_ne!(label(&["-m", r"\u002aa\u002a"]), label(&["-m", "*a*"]));
    // --latex: no delimiter
    assert_eq!(label(&["--latex", r"\u0024x$"]), label(&["$x$"]));
    // not in files and QR codes
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.txt");
    std::fs::write(&file, r"\u00b5").unwrap();
    assert_eq!(label(&[file.to_str().unwrap()]), label(&[r"\u{5c}u00b5"]));
    assert_ne!(label(&["-Q", r"\u00b5"]), label(&["-Q", "µ"]));
}

#[test]
fn v49_invalid_character() {
    let outcome = CliRunner::new().invoke(["--force-tape-width", "76", "-w", "x.png", r"a\ud800"]);
    assert_eq!(outcome.code, 1);
    assert_eq!(outcome.stderr, "pt-print: invalid character '\\ud800'\n");
}

#[test]
fn q_194_files_keep_their_place() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("name.txt");
    std::fs::write(&file, "first\nC:\\new\n").unwrap();
    let file = file.to_str().unwrap();
    // the settings before and behind the file move, `\n` in the file stays
    let args = ["-p", "1", "-a", "r", file, "--invert", "-n", r"x\ny", "end"];
    let moved = ["-a", "r", "--invert", "-p", "1", file, "-n", r"x\ny", "end"];
    let after = ["--multi-label", "--no-markdown"];
    assert_eq!(label(&args), label(&[&after[..], &moved].concat()));
    // an image from stdin with a text after it
    let png = Bitmap::new(5, 20).to_png().unwrap();
    let stdin = || CliRunner::new().stdin(png.clone());
    assert_eq!(
        label_by(&stdin(), &["-", "--invert", "-n", "x", "y"]),
        label_by(
            &stdin(),
            &["--multi-label", "--invert", "-I", "-", "x", "y"]
        )
    );
}

#[test]
fn fr_cfg_02_multi_label_key() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(&config, "multi-label = true\nalign = \"center\"\n").unwrap();
    let runner = || CliRunner::new().config_path(&config);
    let args = ["-a", "l", r"A\nBBBB", "-a", "r", r"A\nBBBB"];
    assert_eq!(
        label_by(&runner(), &args),
        label(&[&["--multi-label"][..], &args].concat())
    );
    let (outcome, _) = write(&runner(), &[&["--no-multi-label"][..], &args].concat());
    assert_eq!(outcome.code, 1, "{outcome:?}");
    // a setting replaces the key for the whole label (Q-195 (7))
    let text = ["A\\nBBBB", "-a", "r"];
    assert_eq!(
        label_by(&runner(), &[&["--no-multi-label"][..], &text].concat()),
        label(&text)
    );
}
