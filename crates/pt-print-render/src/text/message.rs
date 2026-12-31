// SPDX-License-Identifier: GPL-3.0-only
//! Events and errors of text, with their texts (FR-TXT, FR-CLI-14).

use std::fmt;

use crate::font_size::FontSize;
use crate::layout_option::LayoutOption;
use crate::length::{Length, px_to_mm};
use crate::max_len::label_px;

/// What happened while rendering text; the CLI turns it into output (FR-TXT-04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextEvent {
    /// `setting font size=N`.
    SettingFontSize(FontSize),
    /// `choosing font size=N`.
    ChoosingFontSize(FontSize),
    /// `--valign top`/`bottom` ignores `--line-distribution evenly`/`between` for a block
    /// (FR-TXT-07, Q-138).
    DistributionIgnored {
        /// The ignored distribution.
        distribution: crate::vertical::LineDistribution,
        /// The `--valign` that applies.
        valign: crate::vertical::VAlign,
    },
    /// Hebrew vowel points in this line may be misplaced (FR-EXT-18).
    VowelPoints(String),
}

/// Errors when rendering a text block.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TextError {
    /// FR-TXT-03 (Q-210): neither the font nor the embedded fonts for symbols have a character.
    #[error("no glyph for '{}' (U+{:04X}) in font '{font}'", shown(*character), u32::from(*character))]
    NoGlyph {
        /// The character.
        character: char,
        /// The font as chosen, with its style.
        font: String,
    },
    /// FR-EXT-18: `--vertical` sets every letter on its own.
    #[error("letters of '{line}' are not joined with --vertical")]
    NotJoined {
        /// The line as given.
        line: String,
    },
    /// FR-EXT-18: the parts of Markdown and of texts with formulas are set from left to right.
    #[error("right-to-left text '{text}' is not supported with --{option}")]
    RightToLeft {
        /// The part of the text.
        text: String,
        /// `--markdown` or `--latex`.
        option: LayoutOption,
    },
    /// As [`TextError::RightToLeft`] for `--direction rtl`.
    #[error("--direction rtl is not supported with --{option}")]
    DirectionRtl {
        /// `--markdown` or `--latex`.
        option: LayoutOption,
    },
    /// FR-TXT-04.
    #[error("could not estimate needed font size")]
    FontSizeNotFound,
    /// FR-TXT-04 (M11.1, Q-135): several lines that do not fit even at the smallest size.
    #[error("{lines} lines do not fit on a tape of {print_width} px")]
    LinesDoNotFit {
        /// Number of text lines.
        lines: usize,
        /// Tape width in pixels.
        print_width: u32,
    },
    /// FR-TXT-07: a pixel is inked by two lines (1-based line numbers).
    #[error("lines {first} and {second} overlap")]
    LinesOverlap {
        /// The earlier line.
        first: usize,
        /// The later line.
        second: usize,
    },
    /// FR-LAY-09 (M12.4, Q-155): with `--vertical` a pixel is inked by two letters of a column
    /// (1-based numbers of the letters).
    #[error("letters {first} and {second} of '{line}' overlap")]
    LettersOverlap {
        /// The line of the column as given.
        line: String,
        /// The earlier letter.
        first: usize,
        /// The later letter.
        second: usize,
    },
    /// FR-TXT-07, Q-140: a pixel of a Markdown horizontal rule is inked by a text line
    /// (1-based number of the text line).
    #[error("horizontal rule overlaps line {line}")]
    RuleOverlaps {
        /// The text line.
        line: usize,
    },
    /// FR-LAY-02, FR-LAY-04, FR-LAY-08 (M11.7, M11.8, M11.11, Q-144 (2), Q-145 (2), Q-148 (3)):
    /// a text block is too long.
    #[error("text '{line}' is longer than {excess}")]
    TooLong {
        /// The first line of the block as given.
        line: String,
        /// How long it is and may be.
        excess: Excess,
    },
    /// FR-LAY-05, FR-LAY-08 (M11.9, Q-146 (2), Q-250): with `-W` a word is too long.
    #[error("word '{word}' is longer than {excess}")]
    WordTooLong {
        /// The first word that is too long.
        word: String,
        /// How long it is and may be.
        excess: Excess,
    },
    /// FR-LAY-08 (M11.11, Q-148 (2)): no text space is left in the halves of a flag label.
    #[error(
        "flag label of {} mm ({length} px) is too short for a wrap area of {} mm ({wrap} px)",
        mm(*length, *dpi),
        mm(*wrap, *dpi)
    )]
    FlagTooShort {
        /// Length W of the flag in px.
        length: u32,
        /// Wrap area in px.
        wrap: u32,
        /// The dpi along the tape.
        dpi: u32,
    },
    /// FR-TXT-05.
    #[error("Font size {size} too large for {lines} lines")]
    TooLarge {
        /// Font size.
        size: FontSize,
        /// Number of lines.
        lines: usize,
    },
}

/// What limits the length of a text block (FR-LAY-02, FR-LAY-04, FR-LAY-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LengthLimit {
    /// `--max-length`.
    MaxLen,
    /// `--fixed-length`.
    FixedLen,
    /// The text space in each half of a flag label.
    HalfFlag,
}

/// A length and the limit that it exceeds; `Display` is the end of the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Excess {
    /// The length in px.
    pub length: u32,
    /// What limits it.
    pub limit: LengthLimit,
    /// The longest length allowed, as given.
    pub max: Length,
    /// The dpi along the tape.
    pub dpi: u32,
}

impl fmt::Display for Excess {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (limit, short) = match self.limit {
            LengthLimit::MaxLen => ("--max-length", "--max-length"),
            LengthLimit::FixedLen => ("--fixed-length", "--fixed-length"),
            LengthLimit::HalfFlag => ("half of the flag", "half"),
        };
        write!(
            formatter,
            "{limit}: {} mm ({} px), {short} {} mm ({} px)",
            mm(self.length, self.dpi),
            self.length,
            max_len_mm(self.max, self.dpi),
            label_px(self.max, self.dpi)
        )
    }
}

/// `px` along the tape in mm with one decimal place (FR-LAY-02).
fn mm(px: u32, dpi: u32) -> String {
    format!("{:.1}", px_to_mm(px, dpi))
}

/// The longest length in mm with one decimal place: as given, or from px.
fn max_len_mm(max_len: Length, dpi: u32) -> String {
    match max_len {
        Length::CentiMm(centi) => format!("{:.1}", f64::from(centi) / 100.0),
        Length::Px(px) => mm(px, dpi),
    }
}

/// `character` for a message; a control character as an escape, e.g. `\t`.
fn shown(character: char) -> String {
    if character.is_control() {
        character.escape_default().to_string()
    } else {
        character.to_string()
    }
}

impl TextError {
    /// No automatic font size fits `lines` lines on `print_width` px: with several lines the
    /// clearer message of M11.1 (FR-TXT-04, Q-135).
    pub fn not_found(lines: usize, print_width: u32) -> Self {
        if lines > 1 {
            Self::LinesDoNotFit { lines, print_width }
        } else {
            Self::FontSizeNotFound
        }
    }
}
