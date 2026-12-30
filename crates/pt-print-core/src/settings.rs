// SPDX-License-Identifier: GPL-3.0-only
//! The order-dependent options as settings of a label (FR-CLI-03): from their value, for the
//! command line and the configuration file alike, and back to the option, for messages.

use pt_print_render::{
    Angle, Direction, Dither, Ends, FontSetting, FontSize, FrameStyle, Job, Length, Ligatures,
    LineDistribution, LineSpacing, MAX_IMAGE_THRESHOLD, VAlign, VBox, VerticalSetting, ViewBox,
    cable_diameter_in_range, column_gap_in_range, draw_stroke_in_range, line_gap_in_range,
    max_len_in_range,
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

/// The setting of an option of FR-TXT-07 with the value `text`, whose words are complete; a switch
/// has none. `None` for an unknown word, a value outside the range and any other option.
pub fn setting(option: OptionId, text: &str) -> Option<VerticalSetting> {
    use OptionId as Id;
    use VerticalSetting as Setting;
    let length = |in_range: fn(Length) -> bool| Length::parse(text).filter(|px| in_range(*px));
    let size = || FontSize::parse(text).filter(|size| !size.is_automatic());
    let on = |setting: Setting| text.is_empty().then_some(setting);
    match option {
        Id::VAlign => VAlign::parse(text).map(Setting::VAlign),
        Id::LineDistribution => LineDistribution::parse(text).map(Setting::Distribution),
        Id::LineSpacing if text == AUTO => Some(Setting::Spacing(None)),
        Id::LineSpacing => LineSpacing::parse(text).map(|factor| Setting::Spacing(Some(factor))),
        Id::LineGap if text == AUTO => Some(Setting::Gap(None)),
        Id::LineGap => length(line_gap_in_range).map(|gap| Setting::Gap(Some(gap))),
        Id::Ligatures => Ligatures::parse(text).map(Setting::Ligatures),
        Id::Direction => Direction::parse(text).map(Setting::Direction),
        Id::VBox => VBox::parse(text).map(Setting::VBox),
        Id::VMargin => Ends::parse(text).map(Setting::VMargin),
        Id::TightLines => on(Setting::TightLines(true)),
        Id::NoTightLines => on(Setting::TightLines(false)),
        Id::MaxLen if text == NONE => Some(Setting::MaxLen(None)),
        Id::MaxLen => length(max_len_in_range).map(|limit| Setting::MaxLen(Some(limit))),
        Id::FixedLen if text == NONE => Some(Setting::FixedLen(None)),
        Id::FixedLen => length(max_len_in_range).map(|fixed| Setting::FixedLen(Some(fixed))),
        Id::MaxFontSize if text == NONE => Some(Setting::MaxFontSize(None)),
        Id::MaxFontSize => size().map(|size| Setting::MaxFontSize(Some(size))),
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
        Id::CableDiameter if text == NONE => Some(Setting::CableDiameter(None)),
        Id::CableDiameter => {
            length(cable_diameter_in_range).map(|diameter| Setting::CableDiameter(Some(diameter)))
        }
        Id::Invert => on(Setting::Invert(true)),
        Id::NoInvert => on(Setting::Invert(false)),
        Id::Frame => FrameStyle::parse(text).map(|style| Setting::Frame(Some(style))),
        Id::NoFrame => on(Setting::Frame(None)),
        // the range of --draw-stroke (Q-179 (4))
        Id::FrameStroke => length(draw_stroke_in_range).map(Setting::FrameStroke),
        Id::Vertical => on(Setting::Upright(true)),
        Id::NoVertical => on(Setting::Upright(false)),
        Id::ColumnGap if text == AUTO => Some(Setting::ColumnGap(None)),
        Id::ColumnGap => length(column_gap_in_range).map(|gap| Setting::ColumnGap(Some(gap))),
        Id::DrawViewBox if text == NONE => Some(Setting::DrawViewBox(None)),
        Id::DrawViewBox => ViewBox::parse(text).map(|area| Setting::DrawViewBox(Some(area))),
        Id::DrawStroke => length(draw_stroke_in_range).map(Setting::DrawStroke),
        Id::DrawFill => on(Setting::DrawFill(true)),
        Id::NoDrawFill => on(Setting::DrawFill(false)),
        Id::ImageThreshold => digits(text, 1, MAX_IMAGE_THRESHOLD).map(Setting::ImageThreshold),
        Id::Dither => Dither::parse(text).map(Setting::Dither),
        Id::NoDither => on(Setting::Dither(Dither::Off)),
        // no setting of FR-TXT-07
        _ => None,
    }
}

/// The option of a job that is a setting for the following text blocks (`-a` and the options of
/// FR-TXT-07) and renders nothing; `None` for print commands (V26, V44).
pub(crate) fn setting_option(job: &Job) -> Option<OptionId> {
    use OptionId as Id;
    use VerticalSetting as Setting;
    let switch = |on: bool, yes, no| if on { yes } else { no };
    Some(match job {
        Job::Align(_) => Id::Align,
        Job::Font(FontSetting::Font(_)) => Id::Font,
        Job::Font(FontSetting::CodeFont(_)) => Id::CodeFont,
        Job::Font(FontSetting::SymbolFonts(_)) => Id::SymbolFonts,
        Job::Font(FontSetting::Size(_)) => Id::FontSize,
        Job::Vertical(setting) => match *setting {
            Setting::VAlign(_) => Id::VAlign,
            Setting::Distribution(_) => Id::LineDistribution,
            Setting::Spacing(_) => Id::LineSpacing,
            Setting::Gap(_) => Id::LineGap,
            Setting::VBox(_) => Id::VBox,
            Setting::VMargin(_) => Id::VMargin,
            Setting::TightLines(on) => switch(on, Id::TightLines, Id::NoTightLines),
            Setting::MaxLen(_) => Id::MaxLen,
            Setting::MaxFontSize(_) => Id::MaxFontSize,
            Setting::MinFontSize(_) => Id::MinFontSize,
            Setting::FixedLen(_) => Id::FixedLen,
            Setting::Wrap(on) => switch(on, Id::Wrap, Id::NoWrap),
            Setting::Rotate(on) => switch(on, Id::Rotate, Id::NoRotate),
            Setting::RotateRepeat(on) => switch(on, Id::RotateRepeat, Id::NoRotateRepeat),
            Setting::Angle(_) => Id::Angle,
            Setting::Flag(on) => switch(on, Id::Flag, Id::NoFlag),
            Setting::FoldMarks(on) => switch(on, Id::FoldMarks, Id::NoFoldMarks),
            Setting::CableDiameter(_) => Id::CableDiameter,
            Setting::Invert(on) => switch(on, Id::Invert, Id::NoInvert),
            Setting::Upright(on) => switch(on, Id::Vertical, Id::NoVertical),
            Setting::ColumnGap(_) => Id::ColumnGap,
            Setting::DrawViewBox(_) => Id::DrawViewBox,
            Setting::DrawStroke(_) => Id::DrawStroke,
            Setting::DrawFill(on) => switch(on, Id::DrawFill, Id::NoDrawFill),
            Setting::ImageThreshold(_) => Id::ImageThreshold,
            Setting::Dither(dither) => switch(dither != Dither::Off, Id::Dither, Id::NoDither),
            Setting::Frame(frame) => switch(frame.is_some(), Id::Frame, Id::NoFrame),
            Setting::FrameStroke(_) => Id::FrameStroke,
            Setting::Ligatures(_) => Id::Ligatures,
            Setting::Direction(_) => Id::Direction,
        },
        _ => return None,
    })
}
