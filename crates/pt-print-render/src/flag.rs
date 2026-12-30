// SPDX-License-Identifier: GPL-3.0-only
//! `-F` flag labels for cables (FR-LAY-08, M11.11, Q-130, Q-148): the text block in each half,
//! the wrap area in the middle, fold marks at the inner ends of the halves.

use std::f64::consts::PI;

use crate::bitmap::Bitmap;
use crate::compose::{Context, LabelStyle, RenderError, RenderEvent};
use crate::frame::Frame;
use crate::length::Length;
use crate::line::{Line, first_text};
use crate::max_len;
use crate::rotate;
use crate::text::{Align, TextError, TextEvent};
use crate::vertical::{Angle, VAlign, Vertical};

/// Width of a fold mark: 0.3 mm (Q-130).
const MARK: Length = Length::CentiMm(30);

/// Space between the text and a fold mark: 1 mm (Q-130).
const MARK_GAP: Length = Length::mm(1);

/// The parts of a flag label along the tape, in px (FR-LAY-08, Q-148 (2)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Geometry {
    /// Length W of the flag.
    length: u32,
    /// Half h.
    half: u32,
    /// Width m of a fold mark; 0 without fold marks.
    mark: u32,
    /// Text space t of each half, at its outer end.
    text: u32,
}

impl Geometry {
    /// The geometry of a flag of `length` px with a wrap area of `wrap` px.
    ///
    /// # Errors
    /// [`TextError::FlagTooShort`] if no text space is left.
    fn new(length: u32, wrap: u32, marks: bool, dpi: u32) -> Result<Self, TextError> {
        let half = length.saturating_sub(wrap) / 2;
        let (mark, gap) = if marks {
            (MARK.to_px(dpi).max(1), MARK_GAP.to_px(dpi))
        } else {
            (0, 0)
        };
        let text = half.saturating_sub(mark + gap);
        if text == 0 {
            return Err(TextError::FlagTooShort { length, wrap, dpi });
        }
        Ok(Self {
            length,
            half,
            mark,
            text,
        })
    }
}

/// The wrap area: `round(π · diameter)` px along the tape, without a diameter a tenth of the
/// length (Q-148 (2)).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn wrap_area(diameter: Option<Length>, length: u32, dpi: u32) -> u32 {
    let Some(diameter) = diameter else {
        return length / 10;
    };
    let px = match diameter {
        Length::CentiMm(centi) => f64::from(centi) / 100.0 / 25.4 * f64::from(dpi),
        Length::Px(px) => f64::from(px),
    };
    (PI * px).round() as u32
}

/// Renders a text block as a flag label with `render` (its lines, the style, whether compact).
/// `style` is the space between the `--vmargin` margins, `top` the top margin; the fold marks
/// use the whole `print_width`. With `frame` the text space of each half is framed and the copies
/// go inside (FR-OUT-09).
///
/// # Errors
/// [`TextError::FlagTooShort`], [`TextError::LongerThanHalf`] (with `-f` a warning) and the
/// errors of `render`.
pub(crate) fn render_flag<R>(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    print_width: u32,
    top: u32,
    frame: Option<&Frame>,
    mut render: R,
) -> Result<Bitmap, RenderError>
where
    R: FnMut(&mut Context<'_>, &[Line], &LabelStyle, bool) -> Result<Bitmap, RenderError>,
{
    let vertical = style.vertical;
    let dpi = style.resolution.along;
    // V16 keeps -F without a length out; then a tenth of nothing is no flag
    let length = vertical
        .max_len
        .or(vertical.fixed_len)
        .map_or(0, |length| length.to_px(dpi));
    let wrap = wrap_area(vertical.cable_diameter, length, dpi);
    let geometry = Geometry::new(length, wrap, !vertical.no_fold_marks, dpi)?;
    let side = frame.map_or(0, Frame::side);
    let inside = Geometry {
        text: geometry
            .text
            .checked_sub(side.saturating_mul(2))
            .filter(|text| *text > 0)
            .ok_or(TextError::FlagTooShort { length, wrap, dpi })?,
        ..geometry
    };
    let (left, right) = if vertical.rotate {
        rotated_copies(context, lines, style, inside, &mut render)?
    } else {
        copies(context, lines, style, inside, &mut render)?
    };
    let mut flag = Bitmap::new(geometry.length, print_width);
    let second = geometry.length - geometry.text;
    copy_into(&mut flag, &left, side, top);
    copy_into(&mut flag, &right, second + side, top);
    if let Some(frame) = frame {
        frame.draw(geometry.text, |x, y| {
            flag.set(x, y, true);
            flag.set(second + x, y, true);
        });
    }
    fold_marks(&mut flag, geometry);
    Ok(flag)
}

/// The two copies without `-r`: the block as with `--max-length t`, placed by `-a` mirrored with
/// respect to the cable (`left` at the outer ends, Q-130).
fn copies<R>(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    geometry: Geometry,
    render: &mut R,
) -> Result<(Bitmap, Bitmap), RenderError>
where
    R: FnMut(&mut Context<'_>, &[Line], &LabelStyle, bool) -> Result<Bitmap, RenderError>,
{
    let text = geometry.text;
    let half = copy_style(style, lines, Length::Px(text), Vertical::default().angle);
    let copy = match max_len::fit(context, &half, text, |context, style| {
        render(context, lines, style, false)
    })? {
        Ok(copy) => copy,
        Err((copy, events)) => {
            context.events.extend(events);
            let error = TextError::LongerThanHalf {
                line: first_text(lines),
                length: copy.width(),
                half: text,
                dpi: style.resolution.along,
            };
            if !style.force {
                return Err(error.into());
            }
            context
                .events
                .push(RenderEvent::Text(TextEvent::Forced(error)));
            copy
        }
    };
    // the copies of a text from right to left stay at the outer ends too (FR-EXT-18)
    let align = style.align();
    let mirrored = match align {
        Align::Left => Align::Right,
        Align::Center => Align::Center,
        Align::Right => Align::Left,
    };
    Ok((
        max_len::fit_to(&copy, text, align),
        max_len::fit_to(&copy, text, mirrored),
    ))
}

/// The two copies with `-r`: the block as FR-LAY-06 with the length t, turned clockwise for the
/// left half and counterclockwise for the right one (top edge towards the wrap area), placed
/// along the tape by `--valign` (`bottom` at the outer ends, Q-148 (4)).
fn rotated_copies<R>(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    geometry: Geometry,
    render: &mut R,
) -> Result<(Bitmap, Bitmap), RenderError>
where
    R: FnMut(&mut Context<'_>, &[Line], &LabelStyle, bool) -> Result<Bitmap, RenderError>,
{
    let text = geometry.text;
    let stretch = style.resolution.stretch();
    // the unrotated block is rendered at the dpi across the tape (FR-LAY-06)
    let half = copy_style(
        style,
        lines,
        Length::Px(text / stretch),
        Angle::ThreeQuarters,
    );
    let start = context.events.len();
    let as_half = |error: TextError| match error {
        TextError::TooLong { line, length, .. } => TextError::LongerThanHalf {
            line,
            length: length.saturating_mul(stretch),
            half: text,
            dpi: style.resolution.along,
        },
        other => other,
    };
    let copy = match rotate::render_rotated(context, lines, &half, &mut *render) {
        Ok(copy) => copy,
        Err(RenderError::Text(error)) => return Err(as_half(error).into()),
        Err(error) => return Err(error),
    };
    for event in context.events.iter_mut().skip(start) {
        if let RenderEvent::Text(TextEvent::Forced(error)) = event
            && matches!(error, TextError::TooLong { .. })
        {
            *error = as_half(error.clone());
        }
    }
    let along = match style.vertical.valign {
        VAlign::Bottom => Align::Left,
        VAlign::Center => Align::Center,
        VAlign::Top => Align::Right,
    };
    let left = max_len::fit_to(&copy, text, along);
    let right = left.rotate_half();
    Ok((left, right))
}

/// The style of one copy: a text block at most `length` long, not a flag; its `lines` from right
/// to left are aligned right (FR-EXT-18).
fn copy_style(style: &LabelStyle, lines: &[Line], length: Length, angle: Angle) -> LabelStyle {
    let copy = LabelStyle {
        vertical: Vertical {
            flag: false,
            max_len: Some(length),
            fixed_len: None,
            rotate_repeat: false,
            angle,
            ..style.vertical
        },
        ..style.clone()
    };
    copy.with_direction(lines.iter().map(|line| line.text.as_str()))
}

/// Copies the black dots of `part` into `target` at (`x`, `y`).
fn copy_into(target: &mut Bitmap, part: &Bitmap, x: u32, y: u32) {
    for row in 0..part.height() {
        for column in (0..part.width()).filter(|&column| part.get(column, row)) {
            target.set(x + column, y + row, true);
        }
    }
}

/// The fold marks at the inner ends of the halves, at the top and bottom edge of the tape.
fn fold_marks(flag: &mut Bitmap, geometry: Geometry) {
    let height = flag.height();
    let rows = (height / 8).max(1).min(height);
    let Geometry {
        length, half, mark, ..
    } = geometry;
    for x in (half - mark..half).chain(length - half..length - half + mark) {
        for y in (0..rows).chain(height - rows..height) {
            flag.set(x, y, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_lay_08_geometry() {
        // 60 mm at 180 dpi, cable 5 mm: w = round(π · 35.43) = 111
        let length = Length::mm(60).to_px(180);
        assert_eq!(length, 425);
        let wrap = wrap_area(Some(Length::mm(5)), length, 180);
        assert_eq!(wrap, 111);
        let geometry = Geometry::new(length, wrap, true, 180).unwrap();
        // h = (425 − 111) / 2 = 157, m = 2, 1 mm = 7
        assert_eq!(
            geometry,
            Geometry {
                length,
                half: 157,
                mark: 2,
                text: 148
            }
        );
        assert_eq!(wrap_area(None, length, 180), 42);
        assert_eq!(wrap_area(Some(Length::Px(10)), length, 180), 31);
        assert_eq!(Geometry::new(length, wrap, false, 180).unwrap().text, 157);
        assert_eq!(
            Geometry::new(100, 95, true, 180).unwrap_err().to_string(),
            "flag label of 14.1 mm (100 px) is too short for a wrap area of 13.4 mm (95 px)"
        );
    }
}
