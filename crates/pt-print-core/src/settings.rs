// SPDX-License-Identifier: GPL-3.0-only
//! The order-dependent options as settings of a label (FR-CLI-03): from their value, for the
//! command line and the configuration file alike, and back to the option, for messages.

use pt_print_render::{
    Align, Angle, Direction, Dither, Ends, FontSetting, FontSize, FrameStyle, Job, Length,
    Ligatures, LineDistribution, LineSpacing, MAX_IMAGE_THRESHOLD, Setting, SymbolFonts, VAlign,
    VBox, ViewBox, cable_diameter_in_range, column_gap_in_range, draw_stroke_in_range,
    line_gap_in_range, max_len_in_range,
};

use crate::options::OptionId;

/// The word with which the program chooses, as without the option (Q-187).
pub const AUTO: &str = "auto";

/// The word for no limit (Q-144 (1)), of `--draw-viewbox` for the bounding box (Q-176 (2)).
pub const NONE: &str = "none";

/// The number of `text` in `min..=max`: digits only, no sign (FR-CLI-10, Q-96).
fn digits(text: &str, min: u8, max: u8) -> Option<u8> {
    let digits = text.bytes().all(|byte| byte.is_ascii_digit());
    let number = digits.then(|| text.parse().ok()).flatten();
    number.filter(|number| (min..=max).contains(number))
}

/// `--font-size`: [`AUTO`] or a size (FR-CLI-02, Q-129).
pub fn font_size(text: &str) -> Option<FontSize> {
    if text == AUTO {
        Some(FontSize::AUTOMATIC)
    } else {
        FontSize::parse(text)
    }
}

/// The `setting` with its `value`, or without one for the `word` that stands for it (Q-138,
/// Q-144 (1)).
fn or_word<T>(
    word: &str,
    text: &str,
    value: Option<T>,
    setting: fn(Option<T>) -> Setting,
) -> Option<Setting> {
    if text == word {
        return Some(setting(None));
    }
    value.map(|value| setting(Some(value)))
}

/// The setting of an option of the font (Q-212) with the value `text`.
fn font_setting(option: OptionId, text: &str) -> Option<FontSetting> {
    match option {
        OptionId::Font => Some(FontSetting::Font(text.to_owned())),
        OptionId::CodeFont => Some(FontSetting::CodeFont(text.to_owned())),
        OptionId::SymbolFonts => SymbolFonts::parse(text).map(FontSetting::SymbolFonts),
        OptionId::FontSize => font_size(text).map(FontSetting::Size),
        // no option of the font
        _ => None,
    }
}

/// The setting of an order-dependent option (FR-CLI-03) with the value `text`, whose words are
/// complete; a switch has none. `None` for an unknown word, a value outside the range and any
/// other option.
pub fn setting(option: OptionId, text: &str) -> Option<Setting> {
    use OptionId as Id;
    let length = |in_range: fn(Length) -> bool| Length::parse(text).filter(|px| in_range(*px));
    let size = || FontSize::parse(text).filter(|size| !size.is_automatic());
    let on = |setting: Setting| text.is_empty().then_some(setting);
    match option {
        Id::Align => Align::parse(text).map(Setting::Align),
        Id::Font | Id::CodeFont | Id::SymbolFonts | Id::FontSize => {
            font_setting(option, text).map(Setting::Font)
        }
        Id::VAlign => VAlign::parse(text).map(Setting::VAlign),
        Id::LineDistribution => LineDistribution::parse(text).map(Setting::Distribution),
        Id::LineSpacing => or_word(AUTO, text, LineSpacing::parse(text), Setting::Spacing),
        Id::LineGap => or_word(AUTO, text, length(line_gap_in_range), Setting::Gap),
        Id::Ligatures => Ligatures::parse(text).map(Setting::Ligatures),
        Id::Direction => Direction::parse(text).map(Setting::Direction),
        Id::VBox => VBox::parse(text).map(Setting::VBox),
        Id::VMargin => Ends::parse(text).map(Setting::VMargin),
        Id::TightLines => on(Setting::TightLines(true)),
        Id::NoTightLines => on(Setting::TightLines(false)),
        Id::MaxLen => or_word(NONE, text, length(max_len_in_range), Setting::MaxLen),
        Id::FixedLen => or_word(NONE, text, length(max_len_in_range), Setting::FixedLen),
        Id::MaxFontSize => or_word(NONE, text, size(), Setting::MaxFontSize),
        Id::MinFontSize => size().map(Setting::MinFontSize),
        Id::Wrap => on(Setting::Wrap(true)),
        Id::NoWrap => on(Setting::Wrap(false)),
        Id::Rotate => on(Setting::Rotate(true)),
        Id::NoRotate => on(Setting::Rotate(false)),
        Id::RotateRepeat => on(Setting::RotateRepeat(true)),
        Id::NoRotateRepeat => on(Setting::RotateRepeat(false)),
        Id::Angle => Angle::parse(text).map(Setting::Angle),
        Id::Flag => on(Setting::Flag(true)),
        Id::NoFlag => on(Setting::Flag(false)),
        Id::FoldMarks => on(Setting::FoldMarks(true)),
        Id::NoFoldMarks => on(Setting::FoldMarks(false)),
        Id::CableDiameter => or_word(
            NONE,
            text,
            length(cable_diameter_in_range),
            Setting::CableDiameter,
        ),
        Id::Invert => on(Setting::Invert(true)),
        Id::NoInvert => on(Setting::Invert(false)),
        Id::Frame => FrameStyle::parse(text).map(|style| Setting::Frame(Some(style))),
        Id::NoFrame => on(Setting::Frame(None)),
        // the range of --draw-stroke (Q-179 (4))
        Id::FrameStroke => length(draw_stroke_in_range).map(Setting::FrameStroke),
        Id::Vertical => on(Setting::Upright(true)),
        Id::NoVertical => on(Setting::Upright(false)),
        Id::ColumnGap => or_word(AUTO, text, length(column_gap_in_range), Setting::ColumnGap),
        Id::DrawViewBox => or_word(NONE, text, ViewBox::parse(text), Setting::DrawViewBox),
        Id::DrawStroke => length(draw_stroke_in_range).map(Setting::DrawStroke),
        Id::DrawFill => on(Setting::DrawFill(true)),
        Id::NoDrawFill => on(Setting::DrawFill(false)),
        Id::ImageThreshold => digits(text, 1, MAX_IMAGE_THRESHOLD).map(Setting::ImageThreshold),
        Id::Dither => Dither::parse(text).map(Setting::Dither),
        Id::NoDither => on(Setting::Dither(Dither::Off)),
        // no setting
        _ => None,
    }
}

/// The option of a job that is a setting for the following print commands and renders nothing;
/// `None` for print commands (V26, V44).
pub(crate) fn setting_option(job: &Job) -> Option<OptionId> {
    use OptionId as Id;
    let switch = |on: bool, yes, no| if on { yes } else { no };
    let Job::Setting(setting) = job else {
        return None;
    };
    Some(match setting {
        Setting::Align(_) => Id::Align,
        Setting::Font(FontSetting::Font(_)) => Id::Font,
        Setting::Font(FontSetting::CodeFont(_)) => Id::CodeFont,
        Setting::Font(FontSetting::SymbolFonts(_)) => Id::SymbolFonts,
        Setting::Font(FontSetting::Size(_)) => Id::FontSize,
        Setting::VAlign(_) => Id::VAlign,
        Setting::Distribution(_) => Id::LineDistribution,
        Setting::Spacing(_) => Id::LineSpacing,
        Setting::Gap(_) => Id::LineGap,
        Setting::VBox(_) => Id::VBox,
        Setting::VMargin(_) => Id::VMargin,
        Setting::TightLines(on) => switch(*on, Id::TightLines, Id::NoTightLines),
        Setting::MaxLen(_) => Id::MaxLen,
        Setting::MaxFontSize(_) => Id::MaxFontSize,
        Setting::MinFontSize(_) => Id::MinFontSize,
        Setting::FixedLen(_) => Id::FixedLen,
        Setting::Wrap(on) => switch(*on, Id::Wrap, Id::NoWrap),
        Setting::Rotate(on) => switch(*on, Id::Rotate, Id::NoRotate),
        Setting::RotateRepeat(on) => switch(*on, Id::RotateRepeat, Id::NoRotateRepeat),
        Setting::Angle(_) => Id::Angle,
        Setting::Flag(on) => switch(*on, Id::Flag, Id::NoFlag),
        Setting::FoldMarks(on) => switch(*on, Id::FoldMarks, Id::NoFoldMarks),
        Setting::CableDiameter(_) => Id::CableDiameter,
        Setting::Invert(on) => switch(*on, Id::Invert, Id::NoInvert),
        Setting::Upright(on) => switch(*on, Id::Vertical, Id::NoVertical),
        Setting::ColumnGap(_) => Id::ColumnGap,
        Setting::DrawViewBox(_) => Id::DrawViewBox,
        Setting::DrawStroke(_) => Id::DrawStroke,
        Setting::DrawFill(on) => switch(*on, Id::DrawFill, Id::NoDrawFill),
        Setting::ImageThreshold(_) => Id::ImageThreshold,
        Setting::Dither(dither) => switch(*dither != Dither::Off, Id::Dither, Id::NoDither),
        Setting::Frame(frame) => switch(frame.is_some(), Id::Frame, Id::NoFrame),
        Setting::FrameStroke(_) => Id::FrameStroke,
        Setting::Ligatures(_) => Id::Ligatures,
        Setting::Direction(_) => Id::Direction,
    })
}
