// SPDX-License-Identifier: GPL-3.0-only
//! Text from right to left (FR-EXT-18, Q-237): the order of the parts of a line with
//! `unicode-bidi` (UAX #9) and what the shaper has to know about each of them.

use swash::text::{Codepoint, Script};
use unicode_bidi::{BidiClass, BidiInfo, Level, bidi_class, get_base_direction};

/// `--direction`: the base direction of the lines of a text (FR-EXT-18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    /// From the first letter of the line with a fixed direction; without one left to right.
    #[default]
    Auto,
    /// From left to right.
    Ltr,
    /// From right to left.
    Rtl,
}

impl Direction {
    /// Parses the value of `--direction` (case-sensitive); `None` for anything else.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "auto" => Some(Self::Auto),
            "ltr" => Some(Self::Ltr),
            "rtl" => Some(Self::Rtl),
            _ => None,
        }
    }

    /// The fixed direction of a line `text`, which its wrapped parts keep.
    pub(crate) fn resolved(self, text: &str) -> Self {
        match self {
            Self::Auto if first_letter(text) == Some(Self::Rtl) => Self::Rtl,
            Self::Auto => Self::Ltr,
            fixed => fixed,
        }
    }

    /// Whether a block of `lines` is one from right to left, so that it is aligned right without
    /// `-a`: by its first letter with a fixed direction.
    pub(crate) fn is_rtl_block<'a>(self, mut lines: impl Iterator<Item = &'a str>) -> bool {
        match self {
            Self::Auto => lines.find_map(first_letter) == Some(Self::Rtl),
            fixed => fixed == Self::Rtl,
        }
    }
}

/// The direction of the first letter of `text` with a fixed one.
fn first_letter(text: &str) -> Option<Direction> {
    match get_base_direction(text) {
        unicode_bidi::Direction::Ltr => Some(Direction::Ltr),
        unicode_bidi::Direction::Rtl => Some(Direction::Rtl),
        unicode_bidi::Direction::Mixed => None,
    }
}

/// A part of a line in one direction and script.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Run {
    /// In reading order, with mirrored brackets if it is from right to left.
    pub text: String,
    pub rtl: bool,
    pub script: Script,
}

/// Whether the parts of `text` have to be ordered; otherwise it is one part from left to right.
pub(crate) fn needs_order(text: &str, direction: Direction) -> bool {
    direction == Direction::Rtl
        || (!text.is_ascii()
            && text.chars().any(|c| {
                matches!(
                    bidi_class(c),
                    BidiClass::R
                        | BidiClass::AL
                        | BidiClass::AN
                        | BidiClass::RLE
                        | BidiClass::RLO
                        | BidiClass::RLI
                        | BidiClass::LRO
                )
            }))
}

/// The parts of `text` from left to right as they stand on the label.
pub(crate) fn visual_runs(text: &str, direction: Direction) -> Vec<Run> {
    let level = match direction {
        Direction::Auto => None,
        Direction::Ltr => Some(Level::ltr()),
        Direction::Rtl => Some(Level::rtl()),
    };
    let info = BidiInfo::new(text, level);
    let mut runs = Vec::new();
    for paragraph in &info.paragraphs {
        let (levels, ranges) = info.visual_runs(paragraph, paragraph.range.clone());
        for range in ranges {
            let rtl = levels.get(range.start).is_some_and(Level::is_rtl);
            let mut parts = by_script(text.get(range).unwrap_or_default(), rtl);
            if rtl {
                parts.reverse();
            }
            runs.append(&mut parts);
        }
    }
    runs
}

/// `text` in parts of one script each; characters without a script of their own belong to the
/// part before them. Marks that only steer the order are left out.
fn by_script(text: &str, rtl: bool) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    // whether the last part has a script of its own
    let mut fixed = false;
    for character in text.chars().filter(|&c| !is_control(c)) {
        let own = Some(character.script()).filter(|script| {
            !matches!(script, Script::Common | Script::Inherited | Script::Unknown)
        });
        let shown = if rtl {
            character.mirror().unwrap_or(character)
        } else {
            character
        };
        match (runs.last_mut(), own) {
            (Some(run), None) => run.text.push(shown),
            (Some(run), Some(script)) if !fixed || run.script == script => {
                run.script = script;
                run.text.push(shown);
                fixed = true;
            }
            (_, own) => {
                runs.push(Run {
                    text: shown.to_string(),
                    rtl,
                    script: own.unwrap_or(Script::Latin),
                });
                fixed = own.is_some();
            }
        }
    }
    runs
}

/// Characters that only steer the order (UAX #9).
fn is_control(character: char) -> bool {
    matches!(
        character,
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

/// Whether `text` has letters from right to left.
pub(crate) fn has_rtl_letters(text: &str) -> bool {
    let is_rtl = |c| matches!(bidi_class(c), BidiClass::R | BidiClass::AL);
    text.chars().any(|c| is_rtl(c) && !is_control(c))
}

/// Whether `character` is a letter whose form depends on its neighbours, as in Arabic; not the
/// mathematical letters, which stand alone.
pub(crate) fn is_joined(character: char) -> bool {
    !character.is_ascii()
        && character.script().is_joined()
        && !matches!(character, '\u{1ee00}'..='\u{1eeff}')
}

/// Whether `text` has vowel points or accents of Hebrew, which `swash` misplaces (Q-237 (5)).
pub(crate) fn has_vowel_points(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c,
            '\u{591}'
                ..='\u{5bd}'
                    | '\u{5bf}'
                    | '\u{5c1}'
                    | '\u{5c2}'
                    | '\u{5c4}'
                    | '\u{5c5}'
                    | '\u{5c7}'
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts of `text` in the order on the label; `<` marks those from right to left.
    fn order(text: &str, direction: Direction) -> Vec<String> {
        visual_runs(text, direction)
            .into_iter()
            .map(|run| format!("{}{}", if run.rtl { "<" } else { "" }, run.text))
            .collect()
    }

    #[test]
    fn fr_ext_18_direction_of_line_and_block() {
        let auto = Direction::Auto;
        assert_eq!(auto.resolved("سلام HP"), Direction::Rtl);
        assert_eq!(auto.resolved("HP سلام"), Direction::Ltr);
        assert_eq!(auto.resolved("(1) שלום"), Direction::Rtl);
        assert_eq!(auto.resolved("021 5555"), Direction::Ltr);
        assert_eq!(Direction::Rtl.resolved("HP"), Direction::Rtl);
        // the first letter of the block, not of every line
        let is_rtl =
            |direction: Direction, lines: &[&str]| direction.is_rtl_block(lines.iter().copied());
        assert!(is_rtl(auto, &["021 5555", "سلام", "HP"]));
        assert!(!is_rtl(auto, &["HP", "سلام"]));
        assert!(!is_rtl(auto, &["12", ""]));
        assert!(is_rtl(Direction::Rtl, &["HP"]));
        assert!(!is_rtl(Direction::Ltr, &["سلام"]));
    }

    #[test]
    fn fr_ext_18_order_of_mixed_lines() {
        let auto = Direction::Auto;
        // digits after Latin text belong to it
        assert_eq!(order("سلام HP ۱۲", auto), ["HP ", "۱۲", "<سلام "]);
        assert_eq!(order("HP شبکه ۱۲", Direction::Rtl)[0], "۱۲");
        assert_eq!(order("HP سلام 12", auto), ["HP ", "12", "<سلام "]);
        // brackets are mirrored, scripts are separate parts
        assert_eq!(order("(سلام)", auto), ["<)سلام("]);
        assert_eq!(order("سلام שלום", auto), ["<שלום", "<سلام "]);
        // groups of digits: swapped within the line, after Arabic letters also with a hyphen,
        // kept with a left-to-right mark or an isolate
        assert_eq!(order("سلام 021 5555", auto), ["5555", "< ", "021", "<سلام "]);
        assert_eq!(order("سلام 021-5555", auto).concat(), "5555<-021<سلام ");
        assert_eq!(order("שלום 021-5555", auto).concat(), "021-5555<שלום ");
        assert_eq!(
            order("سلام \u{200e}021 5555", auto).concat(),
            "021 5555<سلام "
        );
        assert_eq!(
            order("سلام \u{2066}021 5555\u{2069}", auto).concat(),
            "021 5555<سلام "
        );
        // the base direction
        assert_eq!(order("A-12!", Direction::Rtl), ["<!", "A-12"]);
        assert_eq!(order("A-12 (neu)", Direction::Rtl), ["A-12 (neu)"]);
        assert_eq!(order("سلام HP", Direction::Ltr), ["<سلام", " HP"]);
    }

    #[test]
    fn fr_ext_18_left_to_right_stays() {
        for text in ["HP 12 (x)", "Grüße Ωμέγα → ⚠️", "021 5555", "f\u{200c}i"] {
            assert!(!needs_order(text, Direction::Auto), "{text}");
            assert!(needs_order(text, Direction::Rtl), "{text}");
        }
        assert!(needs_order("a ש", Direction::Auto) && needs_order("a ש", Direction::Ltr));
    }

    #[test]
    fn fr_ext_18_kinds_of_letters() {
        assert!(has_rtl_letters("a ש") && !has_rtl_letters("a \u{200f}12"));
        assert!(is_joined('س') && !is_joined('ש') && !is_joined('،') && !is_joined('\u{1ee00}'));
        assert!(has_vowel_points("שָׁלוֹם") && !has_vowel_points("שלום") && !has_vowel_points("سَلام"));
    }
}
