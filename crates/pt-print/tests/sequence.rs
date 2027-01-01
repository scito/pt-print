// SPDX-License-Identifier: GPL-3.0-only
//! Series of numbers `--sequence` (FR-EXT-08, V53, V54, V55, Q-223, Q-224).

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::Path;

use common::{CliRunner, Outcome, fonts_dir};
use pt_print_core::SpoolError;
use pt_print_protocol::status::error_bit;
use pt_print_protocol::testing::{STATUS_REQUEST, fixtures};
use pt_print_render::Bitmap;
use pt_print_render::testing::rgb;
use pt_print_transport::mock::MockTransport;

/// Writes the labels on 12 mm tape; the images of all files in their order.
fn write(runner: &CliRunner, args: &[&str]) -> (Outcome, Vec<Bitmap>) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("label.png");
    let output = ["--tape-width", "12", "-w", file.to_str().unwrap()];
    let outcome = runner.invoke([args, &output].concat());
    let read = |path: &Path| Bitmap::from_png(&std::fs::read(path).ok()?).ok();
    let numbered = (1..).map_while(|n| read(&dir.path().join(format!("label-{n}.png"))));
    let labels = read(&file).into_iter().chain(numbered).collect();
    (outcome, labels)
}

fn labels(args: &[&str]) -> Vec<Bitmap> {
    let (outcome, labels) = write(&CliRunner::new(), args);
    assert_eq!(outcome.code, 0, "{args:?}: {outcome:?}");
    labels
}

/// Each of `args` as a label of its own with the same options.
fn single(options: &[&str], args: &[&str]) -> Vec<Bitmap> {
    args.iter()
        .flat_map(|arg| labels(&[options, &[*arg]].concat()))
        .collect()
}

fn assert_error(args: &[&str], message: &str) {
    let (outcome, files) = write(&CliRunner::new(), args);
    assert_eq!(
        (outcome.code, outcome.stderr, files.len()),
        (1, format!("pt-print: {message}\n"), 0),
        "{args:?}"
    );
}

#[test]
fn fr_ext_08_one_label_per_number() {
    let options = ["-s", "12"];
    let series = |range: &str, text: &str| labels(&["-s", "12", "--sequence", range, text]);
    assert_eq!(
        series("9:11", "Port {n}"),
        single(&options, &["Port 9", "Port 10", "Port 11"])
    );
    assert_eq!(series("02:1", "{n}"), single(&options, &["02", "01"]));
    assert_eq!(
        series("0:20:10", r"{n}\n{{{n}}}"),
        single(&options, &[r"0\n{0}", r"10\n{10}", r"20\n{20}"])
    );
    // one label: the file keeps its name
    assert_eq!(series("5:5", "{n}"), single(&options, &["5"]));
}

#[test]
fn fr_ext_08_braces_are_text_without_a_series() {
    // the same characters, written with the braces of a series
    assert_eq!(
        labels(&["{n} {{x}} 1"]),
        labels(&["--sequence", "1:1", "{{n}} {{{{x}}}} {n}"])
    );
}

#[test]
fn fr_ext_08_where_placeholders_are_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name).to_str().unwrap().to_owned();
    for n in 1..=2 {
        let image = Bitmap::new(n * 10, 20).encode_png(None).unwrap();
        std::fs::write(path(&format!("logo{n}.png")), image).unwrap();
    }
    std::fs::write(path("text.txt"), "Rack {n}\r\n\\u{41}\n").unwrap();
    std::fs::write(path("rack.txt"), "Rack 2\n\\u{41}\n").unwrap();
    let second =
        |args: &[&str]| labels(&[&["-s", "9", "--sequence", "1:2"], args].concat())[1].clone();
    let only = |args: &[&str]| labels(&[&["-s", "9"], args].concat())[0].clone();
    assert_eq!(
        second(&["-t", "a", "-n", "{n}"]),
        only(&["-t", "a", "-n", "2"])
    );
    assert_eq!(
        second(&["-Q", "https://x.ch/{n}"]),
        only(&["-Q", "https://x.ch/2"])
    );
    assert_eq!(
        second(&["-I", &path("logo{n}.png")]),
        only(&["-I", &path("logo2.png")])
    );
    assert_eq!(second(&[&path("logo{n}.png")]).width(), 20);
    assert_eq!(
        second(&["--text-file", &path("text.txt")]),
        only(&["--text-file", &path("rack.txt")])
    );
    assert_eq!(second(&["-m", "**{n}**"]), only(&["-m", "**2**"]));
    assert_eq!(
        second(&["--latex", "$x_{n}$ {n}"]),
        only(&["--latex", "$x_{n}$ 2"])
    );
    assert_eq!(second(&[r"\u{41}{n}"]), only(&["A2"]));
    // stdin is read once
    let runner = CliRunner::new().stdin(std::fs::read(path("logo1.png")).unwrap());
    let (outcome, files) = write(&runner, &["--sequence", "1:3", "-I", "-", "{n}"]);
    assert_eq!((outcome.code, files.len()), (0, 3), "{outcome:?}");
}

#[test]
fn fr_ext_08_same_automatic_font_size() {
    let options = ["--fixed-length", "20"];
    let texts = ["Port 9", "Port 10", "Port 1000"];
    let (outcome, series) = write(
        &CliRunner::new(),
        &[
            "--fixed-length",
            "20",
            "--sequence",
            "9:1000:991",
            "Port {n}",
        ],
    );
    let (smallest, _) = write(&CliRunner::new(), &["--fixed-length", "20", "Port 1000"]);
    let size = smallest.stdout.lines().next().unwrap();
    // the size is named once
    assert_eq!(
        outcome.stdout.matches("font size").count(),
        1,
        "{outcome:?}"
    );
    assert!(outcome.stdout.starts_with(size), "{outcome:?}");
    let fixed = size.strip_prefix("choosing font size=").unwrap();
    assert_eq!(
        series,
        single(
            &["--fixed-length", "20", "-s", fixed],
            &["Port 9", "Port 1000"]
        )
    );
    assert_ne!(series, single(&options, &[texts[0], texts[2]]));

    // also if the first number needs the smallest size
    let down = labels(&[
        "--fixed-length",
        "20",
        "--sequence",
        "1000:9:991",
        "Port {n}",
    ]);
    assert_eq!(
        down.iter().rev().collect::<Vec<_>>(),
        series.iter().collect::<Vec<_>>()
    );

    // every text block on its own: the title keeps its size
    let blocks = labels(&[
        "--fixed-length",
        "20",
        "--sequence",
        "9:1000:991",
        "Rack",
        "{n}{n}",
    ]);
    let title = single(&["--fixed-length", "20"], &["Rack"]);
    for label in &blocks {
        assert!(
            (0..title[0].width()).all(|x| (0..76).all(|y| label.get(x, y) == title[0].get(x, y)))
        );
    }
}

#[test]
fn fr_ext_08_several_labels_per_record() {
    let args = ["--multi-label", "-s", "12"];
    let series = labels(&[&args[..], &["--sequence", "1:2", "A{n}", "-C", "B"]].concat());
    assert_eq!(series, single(&args, &["A1", "B", "A2", "B"]));
}

#[test]
fn v53_series_without_a_placeholder() {
    let message = "Option --sequence requires {n} in a text, a QR code or the path of an image: \
                   Invalid argument";
    for args in [
        &["Port"][..],
        &["{{n}}"],
        &["--latex", "$x_{n}$"],
        &["--draw-svg-path", "M0 0 {n}"],
        &["-p", "3"],
    ] {
        assert_error(&[&["--sequence", "1:3"], args].concat(), message);
    }
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.txt");
    std::fs::write(&file, "Port").unwrap();
    assert_error(
        &["--sequence", "1:3", "--text-file", file.to_str().unwrap()],
        message,
    );
}

#[test]
fn v54_unknown_placeholder() {
    for (text, name) in [
        ("{x} {n}", "x"),
        ("{N}", "N"),
        (r#"{"id": 1}"#, r#""id": 1"#),
    ] {
        let message = format!(
            "unknown placeholder '{{{name}}}', use {{n}}, or {{{{ and }}}} for braces: Invalid argument"
        );
        assert_error(&["--sequence", "1:3", text], &message);
    }
}

#[test]
fn v55_too_many_numbers() {
    let message = |count: u64| {
        format!(
            "--sequence has {count} numbers, more than 1000 only with --force: Invalid argument"
        )
    };
    assert_error(&["--sequence", "0:1000", "{n}"], &message(1001));
    let last = "999999999999999999";
    assert_error(
        &["--sequence", &format!("0:{last}"), "{n}"],
        &message(1_000_000_000_000_000_000),
    );
    // with -f only the other rules apply
    let without = "Option --sequence requires {n} in a text, a QR code or the path of an image";
    assert_error(
        &["-f", "--sequence", "0:1000", "x"],
        &format!("{without}: Invalid argument"),
    );
}

#[test]
fn fr_ext_08_invalid_range() {
    for value in ["1", "1:5:0", "a:f", "-1:5", "1-5"] {
        assert_error(
            &["--sequence", value, "{n}"],
            &format!("invalid value for --sequence: '{value}'"),
        );
    }
}

#[test]
fn fr_ext_08_render_error_names_the_number() {
    let fonts = fonts_dir();
    let missing = fonts.join("none{n}.png");
    let (outcome, files) = write(
        &CliRunner::new(),
        &["--sequence", "07:9", "-i", missing.to_str().unwrap()],
    );
    assert_eq!(
        (outcome.code, outcome.stderr.as_str(), files.len()),
        (
            1,
            "failed to load image file\nstopped at {n} = 07 (1 of 3)\n",
            0
        )
    );
}

fn page_completes(mock: &MockTransport) {
    mock.respond(fixtures::phase_printing());
    mock.respond(fixtures::printing_completed());
    mock.respond(fixtures::phase_receiving());
}

/// Prints on the PT-P710BT; the bytes sent.
fn print(args: &[&str], pages: usize) -> (Outcome, Vec<u8>) {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    (0..pages).for_each(|_| page_completes(&mock));
    let outcome = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .invoke(args.iter().copied());
    (outcome, mock.written())
}

#[test]
fn fr_ext_08_printed_like_sections() {
    for options in [
        &[][..],
        &["--copies", "2"],
        &["--copies", "2", "--cut-every", "2"],
        &["--chain"],
        &["--auto-cut", "--margin", "3"],
    ] {
        let pages = if options.contains(&"--copies") { 6 } else { 3 };
        let options = [&["-s", "12"], options].concat();
        let series = [&options[..], &["--sequence", "1:3", "P{n}"]].concat();
        let sections = [
            &["--multi-label"],
            &options[..],
            &["P1", "-C", "P2", "-C", "P3"],
        ]
        .concat();
        let (outcome, sent) = print(&series, pages);
        assert_eq!(outcome.code, 0, "{outcome:?}");
        assert_eq!(sent, print(&sections, pages).1, "{options:?}");
    }
    // the lengths in one line, also without --preview
    let (outcome, _) = print(&["-s", "12", "--sequence", "1:3", "P{n}"], 3);
    let line = outcome
        .stdout
        .lines()
        .find(|line| line.starts_with("3 labels, length: "));
    assert!(
        line.is_some_and(|line| line.contains(" mm (") && line.contains(" px) to ")),
        "{outcome:?}"
    );
    assert!(
        outcome
            .stdout
            .contains("note: 3 of 3 labels are shorter than the minimum of 20.6 mm"),
        "{outcome:?}"
    );
}

#[test]
fn fr_ext_08_print_error_names_the_number() {
    let stopped = |args: &[&str], completed: usize| {
        let mock = MockTransport::new();
        mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
        (0..completed).for_each(|_| page_completes(&mock));
        mock.respond(fixtures::error(error_bit::NO_MEDIA));
        let outcome = CliRunner::new()
            .usb("PT-P710BT", &mock)
            .invoke(args.iter().copied());
        assert_eq!(outcome.code, 2, "{outcome:?}");
        outcome.stderr.lines().last().unwrap().to_owned()
    };
    let series = ["--sequence", "08:12", "{n}"];
    assert_eq!(stopped(&series, 2), "stopped at {n} = 10 (3 of 5)");
    assert_eq!(
        stopped(&[&series[..], &["--copies", "3"]].concat(), 6),
        "stopped at {n} = 09 (2 of 5, copy 2 of 3)"
    );
    // without a series there is nothing to name
    assert!(!stopped(&["--copies", "3", "x"], 1).contains("stopped"));
}

/// FR-EXT-19: with `-v` a line after every printed label, as `stopped at` names it.
#[test]
fn fr_ext_19_line_per_label() {
    let lines = |args: &[&str], pages: usize, model: &str| {
        let mock = MockTransport::new();
        mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
        (0..pages).for_each(|_| page_completes(&mock));
        let outcome = CliRunner::new()
            .usb(model, &mock)
            .invoke([args, &["-v"]].concat());
        assert_eq!(outcome.code, 0, "{outcome:?}");
        let done = outcome.stdout.lines();
        done.filter(|line| line.starts_with("printed ") || line.starts_with("sent "))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let series = ["--sequence", "08:10", "{n}"];
    assert_eq!(
        lines(&series, 3, "PT-P710BT"),
        [
            "printed {n} = 08 (1 of 3)",
            "printed {n} = 09 (2 of 3)",
            "printed {n} = 10 (3 of 3)"
        ]
    );
    assert_eq!(
        lines(
            &[&series[..2], &["{n}", "--copies", "2"]].concat(),
            6,
            "PT-P710BT"
        )[2..4],
        [
            "printed {n} = 10 (3 of 3, copy 1 of 2)",
            "printed {n} = 08 (1 of 3, copy 2 of 2)"
        ]
    );
    // copies without a series, and several sections of one record with --multi-label
    assert_eq!(
        lines(&["--copies", "3", "x"], 3, "PT-P710BT"),
        [
            "printed copy 1 of 3",
            "printed copy 2 of 3",
            "printed copy 3 of 3"
        ]
    );
    assert_eq!(
        lines(
            &["--multi-label", "--sequence", "1:2", "a{n}", "-C", "b{n}"],
            4,
            "PT-P710BT"
        ),
        ["printed {n} = 1 (1 of 2)", "printed {n} = 2 (2 of 2)"]
    );
    // a model without a reference is not waited for over USB
    assert_eq!(lines(&series, 0, "PT-P700")[0], "sent {n} = 08 (1 of 3)");
    // a single label, and without -v: no line
    assert_eq!(lines(&["x"], 1, "PT-P710BT"), Vec::<String>::new());
    let (outcome, _) = print(&series, 3);
    assert!(!outcome.stdout.contains("printed {n}"), "{outcome:?}");
}

#[test]
fn fr_prn_06_too_long_label_of_a_series() {
    let args = [
        "-s",
        "100",
        "--sequence",
        "1:100000000000000000:99999999999999999",
        "-f",
        "WWWWWWWWWWWWWW{n}{n}",
    ];
    let (outcome, _) = print(&args, 0);
    assert_eq!(outcome.code, 1, "{outcome:?}");
    let mut lines = outcome.stderr.lines().rev();
    assert_eq!(
        lines.next(),
        Some("stopped at {n} = 100000000000000000 (2 of 2)")
    );
    assert!(
        lines.next().unwrap().starts_with("label 2 is too long: "),
        "{outcome:?}"
    );
}

#[test]
fn fr_ext_08_lp() {
    let runner = CliRunner::new();
    let args = [
        "-L",
        "-s",
        "12",
        "--sequence",
        "1:2",
        "{n}",
        "--copies",
        "2",
    ];
    assert_eq!(runner.invoke(args).code, 0);
    let jobs = runner.spooler().jobs();
    assert_eq!(jobs.len(), 4);
    assert!(jobs[0] == jobs[2] && jobs[1] == jobs[3] && jobs[0] != jobs[1]);
    let outcome = CliRunner::new()
        .lp_result(Err(SpoolError::NotFound))
        .invoke(args);
    assert_eq!(
        (outcome.code, outcome.stderr.as_str()),
        (
            1,
            "lp command not found\nstopped at {n} = 1 (1 of 2, copy 1 of 2)\n"
        )
    );
}

#[test]
fn fr_ext_08_preview_shows_the_first_labels() {
    let width = |args: &[&str]| {
        let runner = CliRunner::new().interactive().stdin("\n");
        let outcome = runner.invoke([&["-P", "--tape-width", "12", "-s", "12"], args].concat());
        assert_eq!(outcome.code, 0, "{outcome:?}");
        let png = runner.viewer().opened()[0].clone();
        (outcome.stdout, rgb(&png).width())
    };
    let (text, many) = width(&["--sequence", "10:99", "{n}"]);
    assert!(
        text.starts_with("setting font size=12\n90 labels, length: "),
        "{text}"
    );
    let (_, five) = width(&["--sequence", "10:14", "{n}"]);
    let (_, four) = width(&["--sequence", "10:13", "{n}"]);
    // as wide as five labels, give or take the last digit
    assert!(
        many.abs_diff(five) < five.abs_diff(four) / 2,
        "{many} {five} {four}"
    );
}

/// Empty labels are left out; they do not make room for those of the next records.
#[test]
fn fr_ext_08_preview_counts_records_not_labels() {
    let dir = tempfile::tempdir().unwrap();
    let rows_tsv = dir.path().join("rows.tsv");
    let table = |rows: &[&str]| std::fs::write(&rows_tsv, rows.join("\n")).unwrap();
    let table_path = rows_tsv.to_str().unwrap();
    // a width given, and the tape of a printer
    for surface in [
        &["--force-tape-width", "76"][..],
        &["--tape-width", "12"],
        &["--tape-width", "24", "--model", "PT-P750W"],
    ] {
        let width = |args: &[&str]| {
            let runner = CliRunner::new().interactive().stdin("\n");
            let outcome = runner.invoke([&["-P", "-s", "12"], surface, args].concat());
            assert_eq!(outcome.code, 0, "{outcome:?}");
            rgb(&runner.viewer().opened()[0]).width()
        };
        let label = ["--multi-label", "Port {n}", "-C", " "];
        let five = width(&[&["--sequence", "11:15"], &label[..]].concat());
        assert_eq!(
            width(&[&["--sequence", "11:30"], &label[..]].concat()),
            five,
            "{surface:?}"
        );
        // a record without a label is none of the five
        table(&["a", "Port 11", "Port 12", "Port 13", "Port 14", "Port 15"]);
        let five = width(&["--data", table_path, "{a}"]);
        table(&[
            "a", "Port 11", " ", "Port 12", "Port 13", "Port 14", "Port 15", "Port 16",
        ]);
        assert_eq!(width(&["--data", table_path, "{a}"]), five, "{surface:?}");
        table(&["a", "Port 11", "Port 12", " ", "Port 13"]);
        assert!(width(&["--data", table_path, "{a}"]) < five, "{surface:?}");
    }
}

#[test]
fn fr_ext_08_without_a_label() {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    let info = CliRunner::new()
        .usb("PT-P710BT", &mock)
        .invoke(["--info", "--sequence", "1:3"]);
    assert_eq!(info.code, 0, "{info:?}");
}

/// FR-EXT-08, Q-265: an error of a page that was not waited for is read before the next page; the
/// series can be continued from the label that failed.
#[test]
fn fr_ext_08_late_error_names_the_label_before() {
    let raster_mode = [0x1B, 0x69, 0x61, 0x01];
    let print = |errors: u16, bluetooth: bool| {
        let mock = MockTransport::new();
        mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
        mock.respond_after(&raster_mode, fixtures::ready(12));
        if bluetooth {
            mock.respond(fixtures::printing_completed());
            mock.respond(fixtures::phase_receiving());
        } else {
            mock.respond(fixtures::phase_printing());
        }
        mock.respond(fixtures::error(errors));
        let series = ["--sequence", "7:9", "-p", "2px", "-t", "{n}"];
        let outcome = if bluetooth {
            let connection = ["-B", "EC:79:49:12:34:56", "-N", "1", "--model", "PT-P700"];
            let runner = CliRunner::new().bluetooth(&mock);
            runner.invoke(connection.into_iter().chain(series))
        } else {
            CliRunner::new().usb("PT-P700", &mock).invoke(series)
        };
        mock.finish().unwrap();
        assert_eq!(outcome.code, 2, "{outcome:?}");
        outcome.stderr
    };
    let usb = print(error_bit::CUTTER_JAM, false);
    assert!(
        usb.ends_with("cutter jam\nstopped at {n} = 7 (1 of 3)\n"),
        "{usb}"
    );
    // label 7 was reported as printed
    let bluetooth = print(error_bit::CUTTER_JAM, true);
    assert!(
        bluetooth.ends_with("cutter jam\nstopped at {n} = 8 (2 of 3)\n"),
        "{bluetooth}"
    );
}
