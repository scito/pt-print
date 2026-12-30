// SPDX-License-Identifier: GPL-3.0-only
//! Labels from a table `--data` (FR-EXT-09, V56, Q-223, Q-225).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::Path;

use common::{CliRunner, Outcome};
use pt_print_protocol::testing::{STATUS_REQUEST, fixtures};
use pt_print_render::Bitmap;
use pt_print_transport::mock::MockTransport;

/// Writes the labels on 12 mm tape at 9 pt; the images of all files in their order.
fn write(runner: &CliRunner, args: &[&str]) -> (Outcome, Vec<Bitmap>) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("label.png");
    let output = [
        "-s",
        "9",
        "--tape-width",
        "12",
        "-w",
        file.to_str().unwrap(),
    ];
    let outcome = runner.invoke([&output[..], args].concat());
    let read = |path: &Path| Bitmap::from_png(&std::fs::read(path).ok()?).ok();
    let numbered = (1..).map_while(|n| read(&dir.path().join(format!("label-{n}.png"))));
    let labels = read(&file).into_iter().chain(numbered).collect();
    (outcome, labels)
}

/// The labels of `args` with `table` on stdin.
fn labels(table: &str, args: &[&str]) -> Vec<Bitmap> {
    let (outcome, labels) = write(
        &CliRunner::new().stdin(table),
        &[&["--data", "-"], args].concat(),
    );
    assert_eq!(outcome.code, 0, "{table:?} {args:?}: {outcome:?}");
    labels
}

fn label(args: &[&str]) -> Bitmap {
    let (outcome, labels) = write(&CliRunner::new(), args);
    assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    labels[0].clone()
}

/// The error with `table` on stdin.
fn error(table: &str, args: &[&str]) -> String {
    let runner = CliRunner::new().stdin(table);
    let (outcome, files) = write(&runner, &[&["--data", "-"], args].concat());
    assert_eq!((outcome.code, files.len()), (1, 0), "{outcome:?}");
    outcome.stderr
}

#[test]
fn fr_ext_09_one_label_per_row() {
    let table = "\u{feff}name\tIP address\r\nweb\t10.0.0.1\r\n\r\ndb\t10.0.0.2\r\n";
    let expected = [
        label(&["web", "-n", "10.0.0.1"]),
        label(&["db", "-n", "10.0.0.2"]),
    ];
    assert_eq!(labels(table, &[r"{name}\n{IP address}"]), expected);
    // from a file
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("devices.tsv");
    std::fs::write(&file, table).unwrap();
    let args = ["--data", file.to_str().unwrap(), r"{name}\n{IP address}"];
    assert_eq!(write(&CliRunner::new(), &args).1, expected);
    // a text file as template, a QR code
    let text = dir.path().join("text.txt");
    std::fs::write(&text, "{name}\n{IP address}").unwrap();
    assert_eq!(
        labels(table, &["--text-file", text.to_str().unwrap()]),
        expected
    );
    assert_eq!(
        labels(table, &["-Q", "http://{IP address}/"])[1],
        label(&["-Q", "http://10.0.0.2/"])
    );
}

#[test]
fn fr_ext_09_values_are_text() {
    // as it is, and written with the escapes of Markdown
    let values = [
        ("*a* _b_ **c**", r"\*a\* \_b\_ \*\*c\*\*"),
        ("`a` ~~b~~ ++c++", r"\`a\` \~\~b\~\~ \+\+c\+\+"),
        ("$x_1$ $5", r"\$x\_1\$ \$5"),
        ("![](a.png)", r"\!\[\](a.png)"),
        ("---", r"\-\-\-"),
        (r"a\nb \* C:\", r"a\nb \\\* C:\\"),
        (r"\u0041 \u{41}", r"\u0041 \u{41}"),
        ("{v} {{x}}", "{v} {{x}}"),
    ];
    for (value, escaped) in values {
        let table = format!("v\n{value}\n");
        let dir = tempfile::tempdir().unwrap();
        // `\n` and `\u` have no meaning in a text file
        let from_file = |options: &[&str], text: String| {
            let file = dir.path().join("a.txt");
            std::fs::write(&file, text).unwrap();
            label(&[options, &["--text-file", file.to_str().unwrap()]].concat())
        };
        let markdown = from_file(&["-m"], format!("x{escaped}x"));
        assert_eq!(labels(&table, &["-m", "x{v}x"]), [markdown], "{value}");
        let both = from_file(&["-m", "--latex"], format!("**{escaped}** $y^2$"));
        assert_eq!(
            labels(&table, &["-m", "--latex", "**{v}** $y^2$"]),
            [both],
            "{value}"
        );
        // without -m a text file keeps everything as it is
        let plain = from_file(&[], format!("x{value}x"));
        assert_eq!(
            labels(&table, &["x{v}x"]),
            std::slice::from_ref(&plain),
            "{value}"
        );
        // also with --latex, where a file could contain a formula
        assert_eq!(labels(&table, &["--latex", "x{v}x"]), [plain], "{value}");
    }
    // in a code span, also with backticks
    assert_eq!(
        labels("v\na*b*\n", &["-m", "`{v}`"]),
        [label(&["-m", "`a*b*`"])]
    );
    assert_eq!(
        labels("v\na`b\n", &["-m", "`{v}`"]),
        [label(&["-m", "``a`b``"])]
    );
    // next to a formula, which stays one
    assert_eq!(
        labels("v\n5\n", &["--latex", "$x$ {v}"]),
        [label(&["--latex", "$x$ 5"])]
    );
    // a value is a word: no emphasis inside of it
    assert_eq!(
        labels("v\n1\n", &["-m", "{v}_{v}_{v}"]),
        [label(&["-m", "1_1_1"])]
    );
}

#[test]
fn fr_ext_09_empty_cells() {
    let table = "a\tb\nx\t\n";
    assert_eq!(labels(table, &["{a}{b}"]), [label(&["x"])]);
    assert_eq!(
        labels(table, &["-m", r"{a}\n**{b}**"]),
        [label(&["-m", r"x\n"])]
    );
    assert_eq!(
        labels(table, &["-m", r"{a}\n{b}"]),
        [label(&["-m", r"x\n"])]
    );
    let message = "QR code content must not be empty\nstopped at line 3 (2 of 2)\n";
    assert_eq!(error("a\tb\nx\ty\nx\t\n", &["-Q", "{b}"]), message);
}

#[test]
fn fr_ext_09_errors() {
    assert_eq!(
        error("a\n", &["{a}"]),
        "data file '-' has no rows; its first line names the columns\n"
    );
    assert_eq!(
        error("a\tb\n1\n", &["{a}"]),
        "data file '-', line 2: number of cells is 1 instead of 2\n"
    );
    let outcome = CliRunner::new().invoke(["--data", "/nowhere/a.tsv", "{a}"]);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (1, "could not read data file '/nowhere/a.tsv'\n")
    );
    // V54, V53
    let invalid = |message: &str| format!("pt-print: {message}: Invalid argument\n");
    assert_eq!(
        error("a\tb c\n1\t2\n", &["{A}"]),
        invalid("unknown placeholder '{A}', use {a}, {b c}, or {{ and }} for braces")
    );
    assert_eq!(
        error("a\tb\n1\t2\n", &["x"]),
        invalid(
            "Option --data requires a placeholder such as {a} in a text, a QR code or the path of \
             an image"
        )
    );
    // V55
    let many = format!("a\n{}", "1\n".repeat(1001));
    assert_eq!(
        error(&many, &["{a}"]),
        invalid("--data has 1001 rows, more than 1000 only with --force")
    );
    // V40
    assert_eq!(
        error("a\n1\n", &["{a}", "-I", "-"]),
        CliRunner::new().invoke(["-i", "-", "-I", "-"]).stderr
    );
}

#[test]
fn v56_sequence_with_data() {
    let outcome = CliRunner::new().invoke(["--sequence", "1:3", "--data", "a.tsv", "{n}"]);
    outcome.assert_einval("Options --sequence and --data can't be used together");
}

#[test]
fn fr_ext_09_printed_like_sections() {
    let print = |args: &[&str]| {
        let mock = MockTransport::new();
        mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
        for _ in 0..4 {
            mock.respond(fixtures::phase_printing());
            mock.respond(fixtures::printing_completed());
            mock.respond(fixtures::phase_receiving());
        }
        let runner = CliRunner::new().stdin("a\nx\ny\n").usb("PT-P710BT", &mock);
        let outcome = runner.invoke([&["-s", "9", "--copies", "2"], args].concat());
        assert_eq!(outcome.code, 0, "{outcome:?}");
        mock.written()
    };
    assert_eq!(
        print(&["--data", "-", "{a}"]),
        print(&["--multi-label", "x", "-C", "y"])
    );
}

/// FR-EXT-19: with `-v` a line after every printed row, named by its line in the file.
#[test]
fn fr_ext_19_line_per_row() {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    for _ in 0..2 {
        mock.respond(fixtures::phase_printing());
        mock.respond(fixtures::printing_completed());
        mock.respond(fixtures::phase_receiving());
    }
    let runner = CliRunner::new()
        .stdin("a\nx\n\ny\n")
        .usb("PT-P710BT", &mock);
    let outcome = runner.invoke(["-s", "9", "-v", "--data", "-", "{a}"]);
    assert_eq!(outcome.code, 0, "{outcome:?}");
    let done: Vec<&str> = outcome
        .stdout
        .lines()
        .filter(|line| line.starts_with("printed "))
        .collect();
    assert_eq!(done, ["printed line 2 (1 of 2)", "printed line 4 (2 of 2)"]);
}

/// The file is not read if there is no label.
#[test]
fn fr_ext_09_without_a_label() {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    let info =
        CliRunner::new()
            .usb("PT-P710BT", &mock)
            .invoke(["--info", "--data", "/nowhere/a.tsv"]);
    assert_eq!(info.code, 0, "{info:?}");
}
