// SPDX-License-Identifier: GPL-3.0-only
//! The overview of the built-in symbols, `docs/symbols.md` with the pictures in `docs/symbols/`
//! (NFR-07, Q-220): from `data/symbols.tsv`, drawn as they print.
//! `UPDATE_GOLDEN=1 cargo test -p pt-print --test symbols` rewrites them.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pt_print_render::{
    Align, Bitmap, FileImageSource, FontSize, Job, LabelStyle, QrEcc, Resolution, SymbolFonts,
    SymbolGroup, SystemFonts, Vertical, escape_unicode, render_label, symbol_groups,
};

/// Symbols per row, in the pictures and in the lines to copy.
const COLUMNS: u32 = 16;
/// Size of the field of a symbol in dots.
const FIELD: (u32, u32) = (64, 72);
/// Font size of the pictures in pt: 45 dots.
const SIZE: u32 = 18;

/// File name and anchor of a group.
fn slug(group: &SymbolGroup) -> String {
    group.name.to_lowercase().replace(' ', "-")
}

fn root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// A single symbol on a tape as high as its field; an error if no built-in font has it.
fn draw(character: char, fonts: &mut SystemFonts) -> Bitmap {
    let style = LabelStyle {
        print_width: FIELD.1,
        overlap: 0,
        edge: 0,
        full_width_helps: false,
        resolution: Resolution::square(180),
        font: "Roboto".into(),
        code_font: "Roboto Mono".into(),
        symbol_fonts: SymbolFonts::default(),
        markdown: false,
        latex: false,
        font_size: FontSize::points(SIZE),
        text_threshold: None,
        align: Align::Left,
        vertical: Vertical::default(),
        measure_extra: String::new(),
        middlemark: false,
        mirror: false,
        qr_ecc: QrEcc::default(),
        force: false,
    };
    let job = Job::Text(vec![character.to_string()].into());
    let mut images = FileImageSource::new(std::io::empty());
    render_label(&[job], &style, fonts, &mut images, &mut Vec::new())
        .unwrap_or_else(|error| panic!("{character} (U+{:04X}): {error}", u32::from(character)))
        .unwrap_or_else(|| panic!("{character}: empty"))
}

/// All symbols of a group in rows, each in the middle of its field.
fn picture(group: &SymbolGroup, fonts: &mut SystemFonts) -> Bitmap {
    let rows = u32::try_from(group.symbols.len())
        .unwrap()
        .div_ceil(COLUMNS);
    let mut picture = Bitmap::new(COLUMNS * FIELD.0, rows * FIELD.1);
    for (index, symbol) in (0..).zip(&group.symbols) {
        let label = draw(symbol.character, fonts);
        let ink: Vec<(u32, u32)> = (0..label.width())
            .flat_map(|x| (0..label.height()).map(move |y| (x, y)))
            .filter(|&(x, y)| label.get(x, y))
            .collect();
        let left = ink.iter().map(|&(x, _)| x).min().unwrap_or(0);
        let right = ink.iter().map(|&(x, _)| x + 1).max().unwrap_or(0);
        assert!(right > left, "{} has no dots", symbol.character);
        let width = right - left;
        for (x, y) in ink {
            // the few symbols wider than the field are cut at both ends
            let x = (x - left + FIELD.0 / 2).checked_sub(width / 2);
            if let Some(x) = x.filter(|&x| x < FIELD.0) {
                let (column, row) = (index % COLUMNS, index / COLUMNS);
                picture.set(column * FIELD.0 + x, row * FIELD.1 + y, true);
            }
        }
    }
    picture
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
        for row in group.symbols.chunks(COLUMNS as usize) {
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

    let mut fonts = SystemFonts::from_paths([root().join("tests/fonts")]);
    let mut files = HashSet::new();
    for group in groups {
        let path = docs.join(format!("symbols/{}.png", slug(group)));
        let picture = picture(group, &mut fonts);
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
