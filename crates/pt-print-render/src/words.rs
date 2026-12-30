// SPDX-License-Identifier: GPL-3.0-only
//! The words that name the values of an option (FR-CLI-10, Q-187): one table per type, from which
//! reading, showing, abbreviating and completing them come.

/// `words!(Type { "word" => Variant, … })`: the words of a type in the order of the help, and
/// `Type::parse`.
macro_rules! words {
    ($type:ident { $($word:literal => $variant:ident),+ $(,)? }) => {
        impl $type {
            /// The words of the values in the order of the help.
            pub const WORDS: &'static [&'static str] = &[$($word),+];

            /// The value of a word, exactly as in [`Self::WORDS`]; `None` for anything else. The
            /// command line completes abbreviations before (FR-CLI-10, Q-187).
            pub fn parse(word: &str) -> Option<Self> {
                match word {
                    $($word => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

/// [`words!`] for a type with exactly one word for every value, and `Type::name`.
macro_rules! named {
    ($type:ident { $($word:literal => $variant:ident),+ $(,)? }) => {
        $crate::words::words!($type { $($word => $variant),+ });

        impl $type {
            /// The word of the value.
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $word,)+
                }
            }
        }
    };
}

pub(crate) use {named, words};

#[cfg(test)]
mod tests {
    use crate::{
        Align, Angle, Direction, Dither, FrameStyle, Ligatures, LineDistribution, Overlay, QrEcc,
        VAlign, VBox,
    };

    /// FR-CLI-10, Q-242: every word names its value and back; the case counts.
    #[test]
    fn fr_cli_10_words_there_and_back() {
        macro_rules! check {
            ($($type:ident),+) => {$(
                for word in $type::WORDS {
                    assert_eq!($type::parse(word).unwrap().name(), *word);
                    assert_eq!($type::parse(&word.to_uppercase()), None, "{word}");
                }
                assert_eq!($type::parse(""), None);
            )+};
        }
        check!(
            Align,
            Direction,
            FrameStyle,
            Ligatures,
            LineDistribution,
            Overlay,
            QrEcc,
            VAlign,
            VBox
        );
        // values without a word of their own
        assert_eq!(Dither::WORDS, ["pairs", "fine"]);
        assert!(
            Dither::WORDS
                .iter()
                .all(|word| Dither::parse(word).is_some())
        );
        assert_eq!(Dither::parse("off"), None);
        for word in Angle::WORDS {
            let degrees: i32 = word.parse().unwrap();
            let angle = Angle::parse(word).unwrap().degrees();
            assert_eq!(i64::from(angle), i64::from(degrees.rem_euclid(360)));
        }
    }
}
