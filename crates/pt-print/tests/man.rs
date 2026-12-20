// SPDX-License-Identifier: GPL-3.0-only
//! The man pages `man/pt-print.1` (Linux) and `man/macos/pt-print.1` (FR-DOC-01, FR-INS-01,
//! FR-PLT-05): generated from the `clap` definition of the platform and `man/sections.roff`; this
//! test fails if a committed file is out of date.
//! `UPDATE_GOLDEN=1 cargo test -p pt-print --test man` rewrites them.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;

use pt_print_core::Platform;

/// The platforms with a man page and the page's path below `man/`.
const PAGES: [(Platform, &str, &str); 2] = [
    (Platform::Linux, "linux", "pt-print.1"),
    (Platform::MacOs, "macos", "macos/pt-print.1"),
];

fn man_dir() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../man"))
}

/// `sections.roff` for one platform: blocks between `.\" {<platform>}` and `.\" {end}` of other
/// platforms are dropped, and so are all comment lines.
fn sections(platform: &str) -> String {
    let text = std::fs::read_to_string(man_dir().join("sections.roff")).unwrap();
    let mut block: Option<String> = None;
    let mut out = String::new();
    for line in text.lines() {
        if let Some(marker) = line
            .strip_prefix(".\\\" {")
            .and_then(|rest| rest.strip_suffix('}'))
        {
            block = (marker != "end").then(|| marker.to_owned());
            continue;
        }
        if line.starts_with(".\\\"") {
            continue;
        }
        if block.as_deref().is_none_or(|name| name == platform) {
            out.push_str(line);
            out.push('\n');
        }
    }
    assert!(block.is_none(), "unterminated platform block");
    out
}

fn man_page(platform: Platform, name: &str) -> String {
    // The package version, not `git describe`: the page changes only with a release.
    let version = env!("CARGO_PKG_VERSION");
    let command = pt_print::args::command_for(platform).version(version);
    let man = clap_mangen::Man::new(command)
        .manual("User Commands")
        .source(format!("pt-print {version}"));
    let mut page = Vec::new();
    man.render_title(&mut page).unwrap();
    man.render_name_section(&mut page).unwrap();
    man.render_synopsis_section(&mut page).unwrap();
    man.render_description_section(&mut page).unwrap();
    let mut page = String::from_utf8(page).unwrap();
    // The groups of `--help` as subsections of OPTIONS (FR-CLI-05), not as sections of their own.
    let mut options = Vec::new();
    man.render_options_section(&mut options).unwrap();
    let options = String::from_utf8(options).unwrap();
    page.push_str(".SH OPTIONS\n");
    page.push_str(&options.replace("\n.SH ", "\n.SS "));
    page.push_str(&sections(name));
    page
}

#[test]
fn fr_doc_01_man_pages_are_up_to_date() {
    for (platform, name, file) in PAGES {
        let path = man_dir().join(file);
        let page = man_page(platform, name);
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &page).unwrap();
        }
        let committed = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            committed == page,
            "man/{file} is out of date: run UPDATE_GOLDEN=1 cargo test -p pt-print --test man"
        );
    }
}

#[test]
fn fr_doc_01_man_pages_describe_every_option() {
    for (platform, name, _) in PAGES {
        let page = man_page(platform, name);
        for arg in pt_print::args::command_for(platform).get_arguments() {
            if let Some(long) = arg.get_long() {
                let roff = format!("\\-\\-{}", long.replace('-', "\\-"));
                assert_eq!(
                    page.contains(&roff),
                    !arg.is_hide_set(),
                    "{name}: --{long} shown although hidden or missing"
                );
            }
        }
        for section in ["CONFIGURATION", "EXAMPLES", "\"EXIT STATUS\"", "FILES"] {
            assert!(
                page.contains(&format!(".SH {section}")),
                "{name}: {section}"
            );
        }
    }
}

#[test]
fn fr_plt_05_platform_blocks() {
    let linux = man_page(Platform::Linux, "linux");
    let macos = man_page(Platform::MacOs, "macos");
    assert!(linux.contains("udev") && !macos.contains("udev"));
    assert!(macos.contains("Library/Application Support") && !linux.contains("Library/"));
    assert!(!linux.contains(".\\\" {") && !macos.contains(".\\\" {"));
}
