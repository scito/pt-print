// SPDX-License-Identifier: GPL-3.0-only
//! Labels with text from right to left (FR-EXT-18, Q-237), with the fonts of `tests/fonts-rtl`.

use crate::compose::{LabelStyle, RenderEvent, render_label};
use crate::font::SystemFonts;
use crate::image::FileImageSource;
use crate::testing::assert_golden;
use crate::vertical::VerticalSetting;
use crate::{Align, Angle, Bitmap, Direction, FontSize, Job, Length, SymbolFonts};

fn style(settings: &[VerticalSetting]) -> LabelStyle {
    let mut style = LabelStyle {
        print_width: 76,
        font: "Roboto".into(),
        symbol_fonts: SymbolFonts::parse("Noto Sans Arabic,Noto Sans Hebrew,auto").unwrap(),
        ..LabelStyle::default_for_tests()
    };
    for setting in settings {
        style.vertical.apply(*setting);
    }
    style
}

fn text(lines: &[&str]) -> Job {
    Job::Text(lines.iter().map(|line| (*line).to_owned()).collect())
}

/// The label or the text of the error, and the events other than font sizes.
fn render(lines: &[&str], style: &LabelStyle) -> (Result<Bitmap, String>, Vec<String>) {
    let mut fonts = SystemFonts::from_paths([
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts-rtl"),
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts"),
    ]);
    let mut events = Vec::new();
    let label = render_label(
        &[text(lines)],
        style,
        &mut fonts,
        &mut FileImageSource::new(std::io::empty()),
        &mut events,
    );
    let warnings = events
        .into_iter()
        .filter_map(|event| match event {
            RenderEvent::Text(crate::TextEvent::Forced(error)) => Some(error.to_string()),
            RenderEvent::Text(crate::TextEvent::VowelPoints(line)) => {
                Some(format!("points {line}"))
            }
            _ => None,
        })
        .collect();
    let label = label.map(|label| label.unwrap());
    (label.map_err(|error| error.to_string()), warnings)
}

fn label(lines: &[&str], style: &LabelStyle) -> Bitmap {
    let (label, warnings) = render(lines, style);
    assert!(warnings.is_empty(), "{warnings:?}");
    label.unwrap()
}

/// Columns of white before and after the ink in the rows of the upper or the lower half.
fn white(bitmap: &Bitmap, lower: bool) -> (u32, u32) {
    let half = bitmap.height() / 2;
    let rows = if lower {
        half..bitmap.height()
    } else {
        0..half
    };
    let inked = |x: &u32| rows.clone().any(|y| bitmap.get(*x, y));
    let first = (0..bitmap.width()).find(inked).unwrap();
    let last = (0..bitmap.width()).rev().find(inked).unwrap();
    (first, bitmap.width() - 1 - last)
}

const DIRECTION_RTL: VerticalSetting = VerticalSetting::Direction(Direction::Rtl);
const DIRECTION_LTR: VerticalSetting = VerticalSetting::Direction(Direction::Ltr);

#[test]
fn fr_ext_18_joined_and_ordered() {
    let plain = style(&[]);
    assert_golden("fr-ext-18-farsi", &label(&["سلام دنیا"], &plain));
    assert_golden("fr-ext-18-marks", &label(&["می‌خواهم سَلامٌ"], &plain));
    assert_golden("fr-ext-18-mixed", &label(&["پرینتر HP (۱۲)"], &plain));
    assert_golden("fr-ext-18-hebrew", &label(&["שלום (עולם) 12"], &plain));
}

#[test]
fn fr_ext_18_lines_and_alignment() {
    let lines = ["علی رضایی پور", "021 5555"];
    let block = label(&lines, &style(&[]));
    assert_golden("fr-ext-18-lines", &block);
    // the block is aligned right, the line of digits is not swapped
    assert!(white(&block, true).0 > 20 && white(&block, true).1 <= 2);
    let left = LabelStyle {
        align: Some(Align::Left),
        ..style(&[])
    };
    assert!(white(&label(&lines, &left), true).0 <= 2);
    let digits = |settings| label(&["021 5555"], &style(settings));
    assert_ne!(digits(&[]), digits(&[DIRECTION_RTL]));
    assert_eq!(digits(&[]), digits(&[DIRECTION_LTR]));
    // `--direction` also chooses the alignment
    let latin = ["Hello World", "x"];
    assert!(white(&label(&latin, &style(&[DIRECTION_RTL])), true).1 <= 2);
    assert!(white(&label(&lines, &style(&[DIRECTION_LTR])), true).0 <= 2);
}

#[test]
fn fr_ext_18_layout_modes() {
    let long = "پرینتر برچسب برای کابل شبکه";
    let mm = |mm: u32| Some(Length::CentiMm(mm * 100));
    let wrap = [VerticalSetting::Wrap(true), VerticalSetting::MaxLen(mm(20))];
    assert_golden("fr-ext-18-wrap", &label(&[long], &style(&wrap)));
    let rotate = [
        VerticalSetting::Rotate(true),
        VerticalSetting::Angle(Angle::Quarter),
    ];
    assert_golden(
        "fr-ext-18-rotate",
        &label(&["سلام دنیا", "HP"], &style(&rotate)),
    );
    let flag = [
        VerticalSetting::Flag(true),
        VerticalSetting::FixedLen(mm(60)),
    ];
    let flag = label(&["کابل شبکه", "HP"], &style(&flag));
    assert_golden("fr-ext-18-flag", &flag);
    // the copies stay at the outer ends
    let (start, end) = white(&flag, false);
    assert!(start <= 3 && end <= 3, "{start} {end}");
    let fixed = [VerticalSetting::FixedLen(mm(60))];
    let small = LabelStyle {
        font_size: FontSize::points(10),
        ..style(&fixed)
    };
    let (start, end) = white(&label(&["سلام"], &small), true);
    assert!(start > 100 && end <= 2, "{start} {end}");
}

#[test]
fn fr_ext_18_wrapped_lines_keep_the_direction() {
    // a wrapped line that starts with Latin text stays in the direction of its hard line
    let wrap = [
        VerticalSetting::Wrap(true),
        VerticalSetting::MaxLen(Some(Length::Px(120))),
    ];
    let wrapped = LabelStyle {
        font_size: FontSize::points(9),
        ..style(&wrap)
    };
    let hard = LabelStyle {
        font_size: FontSize::points(9),
        ..style(&[DIRECTION_RTL])
    };
    assert_eq!(
        label(&["سلام دنیا HP شبکه"], &wrapped),
        label(&["سلام دنیا", "HP شبکه"], &hard)
    );
}

#[test]
fn fr_ext_18_not_with_markdown_and_formulas() {
    let error = |lines: &[&str], style: &LabelStyle| render(lines, style).0.unwrap_err();
    let markdown = |settings| LabelStyle {
        markdown: true,
        force: true,
        ..style(settings)
    };
    assert_eq!(
        error(&["a **سلام**"], &markdown(&[])),
        "right-to-left text 'سلام' is not supported with --markdown"
    );
    assert_eq!(
        error(&["a"], &markdown(&[DIRECTION_RTL])),
        "--direction rtl is not supported with --markdown"
    );
    assert!(render(&["a *b*"], &markdown(&[])).0.is_ok());
    let latex = LabelStyle {
        latex: true,
        ..style(&[])
    };
    assert_eq!(
        error(&["سلام $x$"], &latex),
        "right-to-left text 'سلام' is not supported with --latex"
    );
    // a block without a formula is normal text (FR-TEX-01)
    assert_eq!(label(&["سلام"], &latex), label(&["سلام"], &style(&[])));
}

#[test]
fn fr_ext_18_letters_that_print_wrong() {
    let vertical = style(&[VerticalSetting::Upright(true)]);
    let message = "letters of 'سلام' are not joined with --vertical";
    assert_eq!(render(&["سلام"], &vertical).0.unwrap_err(), message);
    let forced = LabelStyle {
        force: true,
        ..vertical.clone()
    };
    let (forced, warnings) = render(&["سلام"], &forced);
    assert!(forced.is_ok());
    assert_eq!(warnings, [message]);
    assert!(render(&["שלום"], &vertical).0.is_ok());
    let (_, warnings) = render(&["שָׁלוֹם", "שלום"], &style(&[]));
    assert_eq!(warnings, ["points שָׁלוֹם"]);
}

#[test]
fn fr_ext_18_no_single_letters_of_embedded_fonts() {
    let roboto = LabelStyle {
        font: "auto".into(),
        print_width: 76,
        ..LabelStyle::default_for_tests()
    };
    let error = render(&["سلام"], &roboto).0.unwrap_err();
    assert!(error.starts_with("no glyph for 'س' (U+0633)"), "{error}");
    // another font may supply them, then they are joined
    let supplied = LabelStyle {
        symbol_fonts: SymbolFonts::parse("Noto Sans Arabic,auto").unwrap(),
        ..roboto
    };
    let arabic = LabelStyle {
        font: "Noto Sans Arabic".into(),
        font_size: FontSize::points(8),
        ..supplied.clone()
    };
    let supplied = LabelStyle {
        font_size: FontSize::points(8),
        ..supplied
    };
    let (supplied, arabic) = (label(&["سلام"], &supplied), label(&["سلام"], &arabic));
    assert_eq!(supplied.width(), arabic.width());
}
