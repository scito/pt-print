// SPDX-License-Identifier: GPL-3.0-only
//! What is sent for every kind of print job (FR-OUT-03, FR-OUT-05, FR-CUT, FR-PRN): labels, copies
//! and options that cut, on one model of each kind, over USB and Bluetooth. One line per call, so
//! that a change of the print flow shows every call that it changes. `compare.py` never prints and
//! does not see them.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::fmt::Write as _;

use common::{CliRunner, Outcome};
use pt_print_protocol::command::is_raster_line;
use pt_print_protocol::device::{DeviceFlags, find_by_name};
use pt_print_protocol::testing::{STATUS_REQUEST, fixtures};
use pt_print_transport::mock::{Exchange, MockTransport};

/// One model of each kind: with the reference profile and with and without `--auto-cut`; the
/// others with `--auto-cut`, with `ESC i A`, with the commands of the PT-D460BT family, with both,
/// and without any of them.
const MODELS: [&str; 7] = [
    "PT-P710BT",
    "PT-P750W",
    "PT-P700",
    "PT-P900",
    "PT-D460BT",
    "PT-E560BT",
    "PT-2730",
];

const COPIES: [&str; 4] = [
    "",
    "--copies 3",
    "--copies 3 --cut-every 2",
    "--copies 3 --cut-every 0",
];

const SWITCHES: [&str; 4] = ["", "--chain", "--auto-cut", "--chain --auto-cut"];

/// `LONG` is a label of 500 mm: three copies are too long for one page (FR-PRN-06).
const LABELS: [&str; 4] = ["-p 2px", "-p 2px -C -p 3px", "-C -p 2px -C", "LONG"];

/// How the pages are sent, with a label that has the place of the lost raster line.
const PAGES: [&str; 6] = [
    "--halfcut",
    "--halfcut --chain",
    "--high-resolution",
    "--compress",
    "--margin 5mm",
    "--compensate-cut",
];

const CUT_ALONE: [&str; 4] = ["-C", "-C --chain", "-C --auto-cut", "-C --halfcut"];

/// Runs `line` with a printer that reports every page as printed; the outcome and the pages sent.
fn print(model: &str, bluetooth: bool, line: &str) -> (Outcome, Vec<String>) {
    let mock = MockTransport::new();
    mock.respond_after(STATUS_REQUEST, fixtures::ready(12));
    let device = find_by_name(model).expect("a known model");
    // these models answer raster mode (FR-PRN-02 step 4)
    let answers = !device.profile.is_reference() && device.flags.contains(DeviceFlags::P700_INIT);
    for _ in 0..40 {
        if answers {
            mock.respond(fixtures::ready(12));
        }
        mock.respond(fixtures::phase_printing());
        mock.respond(fixtures::printing_completed());
        mock.respond(fixtures::phase_receiving());
    }
    let runner = CliRunner::new().multi_label();
    let connection = ["-B", "EC:79:49:12:34:56", "-N", "1", "--model", model];
    let (runner, connection) = if bluetooth {
        (runner.bluetooth(&mock), &connection[..])
    } else {
        (runner.usb(model, &mock), &[][..])
    };
    let line = line.replace("LONG", &["-p 100mm"; 5].join(" "));
    let outcome = runner.invoke(connection.iter().copied().chain(line.split_whitespace()));
    assert_eq!(outcome.code, 0, "{model} {line}: {outcome:?}");
    (outcome, pages(&mock))
}

/// What was sent after the status, for each page: `@` for invalidate and initialize, `M:40` for
/// `ESC i M 40`, other commands in hex, `×3` for three raster lines, `<` for every message read.
fn pages(mock: &MockTransport) -> Vec<String> {
    let transcript = mock.transcript();
    let after_status = transcript
        .iter()
        .position(|exchange| matches!(exchange, Exchange::Read(_)))
        .expect("a status");
    let mut pages: Vec<Vec<String>> = vec![Vec::new()];
    let (mut raster_lines, mut ended) = (0, false);
    for exchange in &transcript[after_status + 1..] {
        let bytes = match exchange {
            Exchange::Write(bytes) => bytes,
            Exchange::Read(_) => {
                pages.last_mut().unwrap().push("<".to_owned());
                continue;
            }
        };
        if std::mem::take(&mut ended) {
            pages.push(Vec::new());
        }
        if is_raster_line(bytes) {
            raster_lines += 1;
            continue;
        }
        let page = pages.last_mut().unwrap();
        if raster_lines > 0 {
            page.push(format!("×{raster_lines}"));
            raster_lines = 0;
        }
        page.push(command(bytes));
        ended = matches!(bytes[..], [0x0C | 0x1A]);
    }
    pages.iter().map(|page| page.join(" ")).collect()
}

/// The pages in one line, equal ones in a row once with their number.
fn line_of(pages: &[String]) -> String {
    let grouped = pages.chunk_by(|page, next| page == next);
    let texts = grouped.map(|group| match group {
        [page] => page.clone(),
        _ => format!("{} × {}", group.len(), group[0]),
    });
    texts.collect::<Vec<_>>().join(" | ")
}

fn command(bytes: &[u8]) -> String {
    let hex = |bytes: &[u8]| {
        bytes.iter().fold(String::new(), |mut text, byte| {
            let _ = write!(text, "{byte:02X}");
            text
        })
    };
    match bytes {
        [0, .., 0x1B, 0x40] => "@".to_owned(),
        [0x1B, 0x69, name, values @ ..] => format!("{}:{}", char::from(*name), hex(values)),
        _ => hex(bytes),
    }
}

#[test]
fn fr_out_05_what_every_print_job_sends() {
    let mut lines: Vec<String> = Vec::new();
    for label in LABELS {
        for copies in COPIES {
            for switches in SWITCHES {
                lines.push(format!("{switches} {copies} {label}"));
            }
        }
    }
    for page in PAGES {
        for copies in ["", "--copies 3", "--copies 3 --cut-every 2"] {
            lines.push(format!("{page} {copies} -p 40mm"));
        }
        lines.push(format!("{page} -C -p 40mm -C -p 30mm"));
    }
    lines.extend(CUT_ALONE.map(str::to_owned));
    for model in MODELS {
        let mut text = String::new();
        for line in &lines {
            let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
            let [usb, bluetooth] = [false, true].map(|bluetooth| print(model, bluetooth, &line).1);
            // the connection only decides whether the program waits (FR-STS-02)
            let sent = |pages: &[String]| pages.join("|").replace(['<', ' '], "");
            assert_eq!(sent(&usb), sent(&bluetooth), "{model} {line}");
            let _ = writeln!(text, "{line}\n  USB {}", line_of(&usb));
            if usb != bluetooth {
                let _ = writeln!(text, "  BT  {}", line_of(&bluetooth));
            }
        }
        insta::assert_snapshot!(model, text);
    }
}

/// The lines of `-v` (FR-EXT-19): after which pages, and `printed` or `sent`.
#[test]
fn fr_ext_19_the_progress_of_every_print_job() {
    let mut text = String::new();
    for model in ["PT-P710BT", "PT-P900", "PT-P700"] {
        for line in [
            "-p 2px",
            "--copies 3 -p 2px",
            "--copies 3 --cut-every 2 -p 2px",
            "--copies 3 --cut-every 2 LONG",
            "--copies 2 -p 2px -C -p 3px",
            "--sequence 1:3 {n}",
            "--sequence 1:3 --copies 2 {n}",
            "--sequence 1:3 {n} -C -p 2px",
            "--sequence 1:2 --copies 3 --cut-every 2 {n} -C -p 2px",
        ] {
            for (name, bluetooth) in [("USB", false), ("BT", true)] {
                let (outcome, _) = print(model, bluetooth, &format!("-v {line}"));
                let done = |line: &&str| line.starts_with("printed ") || line.starts_with("sent ");
                let done: Vec<&str> = outcome.stdout.lines().filter(done).collect();
                let _ = writeln!(text, "{model} {name} {line}: {}", done.join("; "));
            }
        }
    }
    insta::assert_snapshot!(text);
}
