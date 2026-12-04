//! The man page `man/pt-print.1` (FA-DOC-01, FA-INS-01): generated from the `clap` definition and
//! `man/sections.roff`; this test fails if the committed file is out of date.
//! `UPDATE_GOLDEN=1 cargo test -p pt-print --test man` rewrites it.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;

fn man_dir() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../man"))
}

fn man_page() -> String {
    // The package version, not `git describe`: the page changes only with a release.
    let version = env!("CARGO_PKG_VERSION");
    let command = pt_print::args::command().version(version);
    let man = clap_mangen::Man::new(command)
        .manual("User Commands")
        .source(format!("pt-print {version}"));
    let mut page = Vec::new();
    man.render_title(&mut page).unwrap();
    man.render_name_section(&mut page).unwrap();
    man.render_synopsis_section(&mut page).unwrap();
    man.render_description_section(&mut page).unwrap();
    man.render_options_section(&mut page).unwrap();
    page.extend(std::fs::read(man_dir().join("sections.roff")).unwrap());
    String::from_utf8(page).unwrap()
}

#[test]
fn fa_doc_01_man_page_is_up_to_date() {
    let path = man_dir().join("pt-print.1");
    let page = man_page();
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &page).unwrap();
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == page,
        "man/pt-print.1 is out of date: run UPDATE_GOLDEN=1 cargo test -p pt-print --test man"
    );
}

#[test]
fn fa_doc_01_man_page_describes_every_option() {
    let page = man_page();
    for arg in pt_print::args::command().get_arguments() {
        if let Some(long) = arg.get_long() {
            let roff = format!("\\-\\-{}", long.replace('-', "\\-"));
            assert!(page.contains(&roff), "--{long} missing");
        }
    }
    for section in ["CONFIGURATION", "EXAMPLES", "\"EXIT STATUS\"", "FILES"] {
        assert!(page.contains(&format!(".SH {section}")), "{section}");
    }
}
