// SPDX-License-Identifier: GPL-3.0-only
//! The built-in symbols by group, with names and search words (`--list-symbols`, FR-INF-03,
//! NFR-07): `data/symbols.tsv`, compressed by `build.rs`. A selection of what the embedded fonts
//! have.

use std::cmp::Reverse;
use std::io::Read;
use std::sync::OnceLock;

use flate2::read::ZlibDecoder;

/// A symbol of the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Symbol {
    /// The character.
    pub character: char,
    /// Its English name.
    pub name: &'static str,
    /// Further English search words, separated by commas; may be empty.
    pub words: &'static str,
    /// The name of its group.
    pub group: &'static str,
}

/// A group of symbols.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolGroup {
    /// Its name.
    pub name: &'static str,
    /// Its symbols, in the order of the overview.
    pub symbols: Vec<Symbol>,
}

/// The groups of the overview.
pub fn symbol_groups() -> &'static [SymbolGroup] {
    static GROUPS: OnceLock<Vec<SymbolGroup>> = OnceLock::new();
    GROUPS.get_or_init(|| parse(data()))
}

fn data() -> &'static str {
    static DATA: OnceLock<String> = OnceLock::new();
    DATA.get_or_init(|| {
        let compressed: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/symbols.tsv.zz"));
        let mut text = String::new();
        // cannot fail: written by build.rs
        let _ = ZlibDecoder::new(compressed).read_to_string(&mut text);
        text
    })
}

fn parse(text: &'static str) -> Vec<SymbolGroup> {
    let mut groups: Vec<SymbolGroup> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("## ") {
            groups.push(SymbolGroup {
                name,
                symbols: Vec::new(),
            });
            continue;
        }
        let mut fields = line.split('\t');
        if let (Some(character), Some(name), Some(words), Some(group)) = (
            fields.next().and_then(|field| field.chars().next()),
            fields.next(),
            fields.next(),
            groups.last_mut(),
        ) {
            group.symbols.push(Symbol {
                character,
                name,
                words,
                group: group.name,
            });
        }
    }
    groups
}

/// The symbols of the group `query`, otherwise those with a word starting with each word of
/// `query` in their name or search words, regardless of case: first the symbols with all of them
/// as whole words, then the others, both in the order of the overview (Q-221).
///
/// ```
/// use pt_print_render::find_symbols;
///
/// let found: String = find_symbols("Lock").iter().map(|s| s.character).collect();
/// assert_eq!(found, "🔒🔓🔏🔐🔑🗝🛅");
/// ```
pub fn find_symbols(query: &str) -> Vec<Symbol> {
    let query = query.trim().to_lowercase();
    let groups = symbol_groups();
    if let Some(group) = groups.iter().find(|g| g.name.to_lowercase() == query) {
        return group.symbols.clone();
    }
    let wanted: Vec<&str> = words(&query).collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(bool, Symbol)> = groups
        .iter()
        .flat_map(|group| &group.symbols)
        .filter_map(|symbol| {
            let text = format!("{} {}", symbol.name, symbol.words).to_lowercase();
            let has = |matches: &dyn Fn(&str, &str) -> bool| {
                wanted
                    .iter()
                    .all(|wanted| words(&text).any(|word| matches(word, wanted)))
            };
            has(&|word, wanted| word.starts_with(wanted))
                .then(|| (has(&|word, wanted| word == wanted), *symbol))
        })
        .collect();
    // stable: the order of the overview stays
    found.sort_by_key(|(whole, _)| Reverse(*whole));
    found.into_iter().map(|(_, symbol)| symbol).collect()
}

/// The words of a text: letters and digits.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(query: &str) -> String {
        find_symbols(query).iter().map(|s| s.character).collect()
    }

    #[test]
    fn fr_inf_03_search() {
        // Q-221: start of a word, whole words first, every word given
        assert_eq!(found("battery"), "🔋🪫");
        assert_eq!(found("BATT"), "🔋🪫");
        assert!(!found("lock").contains('↻'), "clockwise");
        let cars = found("car");
        assert!(cars.find('🚗').unwrap() < cars.find('📇').unwrap());
        assert_eq!(found("low battery"), "🪫");
        assert_eq!(found("battery, low"), "🪫");
        assert!(found("water").contains('💧') && found("water").contains('🚿'));
        for nothing in ["", "  ", "-", "xyzzy", "battery xyzzy"] {
            assert_eq!(found(nothing), "", "{nothing}");
        }
    }

    #[test]
    fn fr_inf_03_groups() {
        assert_eq!(symbol_groups().len(), 17);
        for group in symbol_groups() {
            assert_ne!(group.symbols.len(), 0);
            assert_eq!(find_symbols(&group.name.to_uppercase()), group.symbols);
        }
    }
}
