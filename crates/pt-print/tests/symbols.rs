// SPDX-License-Identifier: GPL-3.0-only
//! The overview of the built-in symbols, `docs/symbols.md` with the pictures in `docs/symbols/`
//! (NFR-07, Q-220): from `data/symbols.tsv`, drawn as they print.
//! `UPDATE_GOLDEN=1 cargo test -p pt-print --test symbols` rewrites them.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pt_print_render::{Bitmap, SymbolGroup, escape_unicode, symbol_grid, symbol_groups};

/// Symbols per row in the lines to copy, as in the pictures.
const COLUMNS: usize = 16;

/// File name and anchor of a group.
fn slug(group: &SymbolGroup) -> String {
    group.name.to_lowercase().replace(' ', "-")
}

fn root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn page(groups: &[SymbolGroup]) -> String {
    let count: usize = groups.iter().map(|group| group.symbols.len()).sum();
    let mut page = format!(
        "<!-- Generated from data/symbols.tsv by crates/pt-print/tests/symbols.rs, do not edit. -->\n\
         # Built-in symbols\n\n\
         {count} symbols and emoji that `pt-print` prints without an installed font. The pictures \
         show them as they print with the default font; the lines below them have the same symbols \
         in the same order, to copy. They work with every font, but one that has a symbol itself \
         prints its own. More symbols are built in, e.g. for mathematics, games and Braille.\n\n\
         To find a symbol, open the names of a group and search the page (Ctrl+F), e.g. for \
         `water` or `tool`, or let `pt-print --list-symbols water` find it. The code works in every shell:\n\n\
         ```sh\npt-print '🔋 Battery'\npt-print '\\u{{1F50B}} Battery'\n```\n\n\
         Flags are written with the two letters of their country code as regional indicators, \
         e.g. 🇨🇭 as `\\u{{1F1E8}}\\u{{1F1ED}}`.\n\n"
    );
    for group in groups {
        let _ = writeln!(
            page,
            "- [{}](#{}) ({})",
            group.name,
            slug(group),
            group.symbols.len()
        );
    }
    for group in groups {
        let _ = write!(
            page,
            "\n## {}\n\n![{}](symbols/{}.png)\n\n```text\n",
            group.name,
            group.name,
            slug(group)
        );
        for row in group.symbols.chunks(COLUMNS) {
            let row: Vec<String> = row.iter().map(|s| s.character.to_string()).collect();
            let _ = writeln!(page, "{}", row.join(" "));
        }
        page.push_str(
            "```\n\n<details>\n<summary>Names and codes</summary>\n\n\
             | Symbol | Code | Name | Search words |\n|---|---|---|---|\n",
        );
        for symbol in &group.symbols {
            let _ = writeln!(
                page,
                "| {} | `{}` | {} | {} |",
                symbol.character,
                escape_unicode(symbol.character),
                symbol.name,
                symbol.words
            );
        }
        page.push_str("\n</details>\n");
    }
    page
}

fn assert_same(same: bool, path: &Path) {
    assert!(
        same,
        "{} is out of date: run UPDATE_GOLDEN=1 cargo test -p pt-print --test symbols",
        path.display()
    );
}

#[test]
fn nfr_07_overview_of_the_built_in_symbols() {
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let docs = root().join("docs");
    let groups = symbol_groups();
    let mut seen = HashSet::new();
    for symbol in groups.iter().flat_map(|group| &group.symbols) {
        assert!(seen.insert(symbol.character), "{} twice", symbol.character);
        assert!(!symbol.name.contains('|') && !symbol.words.contains('|'));
    }

    let mut files = HashSet::new();
    for group in groups {
        let path = docs.join(format!("symbols/{}.png", slug(group)));
        let picture = symbol_grid(&group.symbols);
        if update {
            std::fs::create_dir_all(docs.join("symbols")).unwrap();
            std::fs::write(&path, picture.to_png().unwrap()).unwrap();
        }
        let actual = std::fs::read(&path).unwrap_or_default();
        assert_same(
            Bitmap::from_png(&actual).is_ok_and(|actual| actual == picture),
            &path,
        );
        files.insert(path.file_name().unwrap().to_owned());
    }
    for file in std::fs::read_dir(docs.join("symbols")).unwrap() {
        let name = file.unwrap().file_name();
        assert!(
            files.contains(&name),
            "docs/symbols/{} is unused",
            name.display()
        );
    }

    let path = docs.join("symbols.md");
    let page = page(groups);
    if update {
        std::fs::write(&path, &page).unwrap();
    }
    assert_same(
        std::fs::read_to_string(&path).is_ok_and(|p| p == page),
        &path,
    );
}
