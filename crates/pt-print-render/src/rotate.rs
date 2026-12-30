// SPDX-License-Identifier: GPL-3.0-only
//! `-r` and `--rotate-repeat` (FR-LAY-06, FR-LAY-07, M11.10, Q-134, Q-147): a text block is laid
//! out unrotated, turned by `--angle` and, with `--rotate-repeat`, repeated along the label.

use crate::bitmap::Bitmap;
use crate::compose::{Context, LabelStyle, RenderError, RenderEvent};
use crate::font_size::FontSize;
use crate::length::{Ends, Length};
use crate::line::{self, Line, first_text};
use crate::markdown;
use crate::max_len::{self, Attempt, Fitted};
use crate::resolution::Resolution;
use crate::text::{Align, TextError, TextEvent};
use crate::vertical::{Angle, VAlign, Vertical};

/// The "tape" of an unrotated block without a length: no limit along the label.
const UNLIMITED: u32 = 1 << 20;

/// One point in hundredths.
const POINT: u32 = 100;

/// How far above the estimated size the search starts (whole points): the ink width grows
/// almost in proportion to the size.
const ESTIMATE_MARGIN: u32 = 2 * POINT;

/// The length of a text block: the option and its value.
#[derive(Debug, Clone, Copy)]
struct Limit {
    option: &'static str,
    length: Length,
}

/// The compact unrotated block.
struct Block {
    bitmap: Bitmap,
    /// The font size it was rendered at.
    size: FontSize,
    /// With `-f` cut to the length (FR-CLI-14).
    cut: bool,
}

/// Renders a text block with `render` (its lines, the style, whether compact) and turns it by
/// `--angle`; with `--rotate-repeat` it is repeated along `--max-length` or `--fixed-length`.
/// `style.print_width` is the space between the `--vmargin` margins.
///
/// # Errors
/// The errors of `render`; [`TextError::FontSizeNotFound`] if the block does not fit across
/// the tape even at `--min-font-size`; [`TextError::TooLarge`] for that with `--font-size`;
/// [`TextError::TooLong`] if it is longer than the length (with `-f` warnings, FR-CLI-14).
pub(crate) fn render_rotated<R>(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    mut render: R,
) -> Result<Bitmap, RenderError>
where
    R: FnMut(&mut Context<'_>, &[Line], &LabelStyle, bool) -> Result<Bitmap, RenderError>,
{
    // the faces first, so that their events stay whichever attempt is kept
    for line in lines {
        context.face(
            &line.font.font,
            &line.font.symbol_fonts,
            style.vertical.ligatures,
        )?;
    }
    let vertical = style.vertical;
    let limit = match (vertical.max_len, vertical.fixed_len) {
        (Some(length), _) => Some(Limit {
            option: "max-length",
            length,
        }),
        (None, Some(length)) => Some(Limit {
            option: "fixed-length",
            length,
        }),
        (None, None) => None,
    };
    if vertical.angle == Angle::Half {
        return half_turn(context, lines, style, limit, &mut render);
    }
    quarter_turn(context, lines, style, limit, &mut render)
}

/// `180`: the block as a normal text block (FR-LAY-02, FR-LAY-04), upside down; with
/// `--rotate-repeat` copies side by side, a space apart (FR-LAY-07).
fn half_turn<R>(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    limit: Option<Limit>,
    render: &mut R,
) -> Result<Bitmap, RenderError>
where
    R: FnMut(&mut Context<'_>, &[Line], &LabelStyle, bool) -> Result<Bitmap, RenderError>,
{
    let normal = |vertical: Vertical| LabelStyle {
        vertical: Vertical {
            rotate: false,
            rotate_repeat: false,
            ..vertical
        },
        ..style.clone()
    };
    let mut block = |context: &mut Context<'_>, style: &LabelStyle| {
        max_len::within_length(context, lines, style, |context, style| {
            render(context, lines, style, false)
        })
    };
    let (Some(limit), true) = (limit, style.vertical.rotate_repeat) else {
        return Ok(block(context, &normal(style.vertical))?.rotate_half());
    };
    // one copy at most as long as the length
    let start = context.events.len();
    let copy = block(
        context,
        &normal(Vertical {
            max_len: Some(limit.length),
            fixed_len: None,
            ..style.vertical
        }),
    )?
    .rotate_half();
    // the space of the first line
    let size = size_since(context, start).unwrap_or(FontSize::AUTOMATIC);
    let (font, symbols, size) =
        lines
            .first()
            .map_or((&style.font, &style.symbol_fonts, size), |line| {
                let font = &line.font;
                (&font.font, &font.symbol_fonts, font.size_at(size))
            });
    let face = context.face(font, symbols, style.vertical.ligatures)?;
    let space = context.engine.advance(&face, " ", size, style.resolution);
    let period = copy
        .width()
        .saturating_add(u32::try_from(space).unwrap_or(0))
        .max(1);
    Ok(tile(
        &copy,
        period,
        limit.length.to_px(style.resolution.along),
    ))
}

/// `90` and `270` (FR-LAY-06, Q-147 (2)): the unrotated block on a "tape" along the label, as
/// wide as the space across the tape, padded to it by `-a` and turned.
fn quarter_turn<R>(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    limit: Option<Limit>,
    render: &mut R,
) -> Result<Bitmap, RenderError>
where
    R: FnMut(&mut Context<'_>, &[Line], &LabelStyle, bool) -> Result<Bitmap, RenderError>,
{
    // rendered at the dpi across the tape and stretched after turning, like images (FR-PRN-07)
    let resolution = Resolution::square(style.resolution.across);
    let length_px = limit.map(|limit| limit.length.to_px(resolution.along));
    let unrotated = LabelStyle {
        print_width: length_px.unwrap_or(UNLIMITED),
        resolution,
        vertical: Vertical {
            max_len: None,
            fixed_len: None,
            vmargin: Ends::default(),
            rotate: false,
            rotate_repeat: false,
            ..style.vertical
        },
        ..style.clone()
    };
    let space = style.print_width;
    let start = context.events.len();
    let block = compact_block(context, lines, &unrotated, space, limit, render)?;
    let repeat = style.vertical.rotate_repeat;
    let fixed = style.vertical.fixed_len.is_some();
    let bitmap = match length_px {
        Some(length) if !block.cut && repeat => {
            repeated(context, lines, &unrotated, &block, length, start, render)?
        }
        // `--fixed-length`: the lines placed along exactly that length (Q-147 (2))
        Some(length) if !block.cut && fixed => {
            drop_size_events(context, start);
            let spread = LabelStyle {
                print_width: length,
                ..at_size(&unrotated, block.size)
            };
            render(context, lines, &spread, false)?
        }
        _ => block.bitmap,
    };
    let across = max_len::fit_to(&bitmap, space, style.align());
    let turned = if style.vertical.angle == Angle::Quarter {
        across.rotate_counterclockwise()
    } else {
        across.rotate_clockwise()
    }
    .stretch_along(style.resolution.stretch());
    Ok(match limit {
        // exactly the length along the tape, also in high resolution
        Some(limit) if repeat || fixed => max_len::fit_to(
            &turned,
            limit.length.to_px(style.resolution.along),
            Align::Left,
        ),
        _ => turned,
    })
}

/// The compact unrotated block at the largest size at which it fits across the tape (`space`)
/// and, with a length, along it.
fn compact_block<R>(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    space: u32,
    limit: Option<Limit>,
    render: &mut R,
) -> Result<Block, RenderError>
where
    R: FnMut(&mut Context<'_>, &[Line], &LabelStyle, bool) -> Result<Bitmap, RenderError>,
{
    let start = context.events.len();
    let automatic = line::is_automatic(&line::fonts(lines));
    let bitmap = match search(context, lines, style, space, render) {
        Ok(Ok(bitmap)) => bitmap,
        Ok(Err(attempt)) => too_wide(context, attempt, lines, style, space)?,
        // not even `--min-font-size` fits along the length: too long, unless too wide as well
        Err(RenderError::Text(TextError::FontSizeNotFound | TextError::LinesDoNotFit { .. }))
            if automatic && limit.is_some() =>
        {
            let smallest = LabelStyle {
                print_width: UNLIMITED,
                ..at_size(style, style.vertical.min_size())
            };
            let bitmap = render(context, lines, &smallest, true)?;
            if bitmap.width() > space {
                return Err(TextError::FontSizeNotFound.into());
            }
            bitmap
        }
        Err(error) => return Err(error),
    };
    let size = size_since(context, start).unwrap_or(FontSize::AUTOMATIC);
    let length_px = limit.map(|limit| limit.length.to_px(style.resolution.along));
    match (limit, length_px) {
        (Some(limit), Some(length)) if bitmap.height() > length => Ok(Block {
            bitmap: too_long(context, &bitmap, lines, style, limit)?,
            size,
            cut: true,
        }),
        _ => Ok(Block {
            bitmap,
            size,
            cut: false,
        }),
    }
}

/// The search of [`max_len::fit`] for the width across the tape, compact. It only tries sizes up
/// to a little above the one estimated from a render at `--min-font-size`, as the ink width
/// grows almost in proportion to the size and large sizes are slow to measure.
fn search<R>(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    space: u32,
    render: &mut R,
) -> Result<Fitted, RenderError>
where
    R: FnMut(&mut Context<'_>, &[Line], &LabelStyle, bool) -> Result<Bitmap, RenderError>,
{
    let fonts = line::fonts(lines);
    let growing: Vec<Line> = if line::is_mixed(&fonts) {
        // only the lines of the automatic size grow with it; no rules without their neighbours
        let growing = |line: &&Line| {
            line.font.size.is_automatic() && !(style.markdown && markdown::is_rule(&line.text))
        };
        lines.iter().filter(growing).cloned().collect()
    } else {
        lines.to_vec()
    };
    let estimated = line::is_automatic(&fonts) && (!growing.is_empty() || lines.is_empty());
    let min = style.vertical.min_size();
    let probe = if estimated {
        let saved = std::mem::take(context.events);
        let probe = render(context, &growing, &at_size(style, min), true);
        *context.events = saved;
        Some(probe)
    } else {
        None
    };
    let compact =
        |context: &mut Context<'_>, style: &LabelStyle| render(context, lines, style, true);
    let Some(probe) = probe else {
        return max_len::fit(context, style, space, compact);
    };
    let width = probe?.width();
    if width == 0 {
        return max_len::fit(context, style, space, compact);
    }
    let min = min.as_centi_points();
    let estimate = u64::from(min) * u64::from(space) / u64::from(width);
    let estimate = u32::try_from(estimate).unwrap_or(u32::MAX);
    let whole = min + estimate.saturating_sub(min) / POINT * POINT;
    let mut cap = whole.saturating_add(ESTIMATE_MARGIN);
    if let Some(max) = style.vertical.max_font_size {
        cap = cap.min(max.as_centi_points());
    }
    max_len::fit(
        context,
        &at_size(style, FontSize::centi_points(cap)),
        space,
        compact,
    )
}

/// A block wider than the tape even at `--min-font-size`: `could not estimate needed font size`
/// (FR-TXT-04); with `--font-size` [`TextError::TooLarge`], with `-f` a warning and the block
/// clipped across by `-a` (FR-CLI-14).
fn too_wide(
    context: &mut Context<'_>,
    attempt: Attempt,
    lines: &[Line],
    style: &LabelStyle,
    space: u32,
) -> Result<Bitmap, RenderError> {
    let fonts = line::fonts(lines);
    if line::is_automatic(&fonts) {
        return Err(TextError::FontSizeNotFound.into());
    }
    let error = TextError::TooLarge {
        size: line::largest(&fonts, FontSize::AUTOMATIC),
        lines: lines.len().max(1),
    };
    if !style.force {
        return Err(error.into());
    }
    let bitmap = max_len::keep(context, attempt);
    context
        .events
        .push(RenderEvent::Text(TextEvent::Forced(error)));
    Ok(max_len::fit_to(&bitmap, space, style.align()))
}

/// [`TextError::TooLong`] for a block longer than the length along the label; with `-f` a
/// warning and the block cut by `--valign` (FR-LAY-06, FR-CLI-14). Lengths are named along the
/// tape (FR-LAY-02).
fn too_long(
    context: &mut Context<'_>,
    bitmap: &Bitmap,
    lines: &[Line],
    style: &LabelStyle,
    limit: Limit,
) -> Result<Bitmap, RenderError> {
    let error = TextError::TooLong {
        line: first_text(lines),
        option: limit.option,
        length: bitmap.height(),
        max_len: limit.length,
        max_px: limit.length.to_px(style.resolution.along),
        dpi: style.resolution.along,
    };
    if !style.force {
        return Err(error.into());
    }
    context
        .events
        .push(RenderEvent::Text(TextEvent::Forced(error)));
    Ok(fit_rows(
        bitmap,
        limit.length.to_px(style.resolution.along),
        style.vertical.valign,
    ))
}

/// `--rotate-repeat` (FR-LAY-07, Q-147 (3)): the lines repeated until the block covers `length`,
/// so the copies continue the line grid (period = lines · P), cut at `length`. Only the events
/// of that render are kept (from `start`).
fn repeated<R>(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    block: &Block,
    length: u32,
    start: usize,
    render: &mut R,
) -> Result<Bitmap, RenderError>
where
    R: FnMut(&mut Context<'_>, &[Line], &LabelStyle, bool) -> Result<Bitmap, RenderError>,
{
    let style = LabelStyle {
        print_width: UNLIMITED,
        ..at_size(style, block.size)
    };
    let copies =
        |count: u32| -> Vec<Line> { (0..count).flat_map(|_| lines.iter().cloned()).collect() };
    let saved = std::mem::take(context.events);
    let two = render(context, &copies(2), &style, true);
    *context.events = saved;
    let period = two?.height().saturating_sub(block.bitmap.height()).max(1);
    drop_size_events(context, start);
    let all = render(
        context,
        &copies(length.div_ceil(period).saturating_add(1)),
        &style,
        true,
    )?;
    Ok(fit_rows(&all, length, VAlign::Top))
}

/// `style` with the automatic font size limited to `size` (the size found); the same if no line
/// has the automatic size.
fn at_size(style: &LabelStyle, size: FontSize) -> LabelStyle {
    if size.is_automatic() {
        return style.clone();
    }
    LabelStyle {
        vertical: Vertical {
            max_font_size: Some(size),
            ..style.vertical
        },
        ..style.clone()
    }
}

/// The automatic font size chosen by the events from `start`; `None` if no line has it.
fn size_since(context: &Context<'_>, start: usize) -> Option<FontSize> {
    context
        .events
        .get(start..)?
        .iter()
        .rev()
        .find_map(|event| match event {
            RenderEvent::Text(TextEvent::ChoosingFontSize(size)) => Some(*size),
            _ => None,
        })
}

/// Drops the font size events from `start`, those of a render that is replaced; warnings and
/// the font file stay.
fn drop_size_events(context: &mut Context<'_>, start: usize) {
    if start >= context.events.len() {
        return;
    }
    let rest: Vec<RenderEvent> = context
        .events
        .drain(start..)
        .filter(|event| {
            !matches!(
                event,
                RenderEvent::Text(TextEvent::ChoosingFontSize(_) | TextEvent::SettingFontSize(_))
            )
        })
        .collect();
    context.events.extend(rest);
}

/// `bitmap` with exactly `rows` rows, placed by `valign`: `top` keeps its start, `bottom` its
/// end, `center` cuts or pads evenly (as [`max_len::fit_to`] across the rows).
pub(crate) fn fit_rows(bitmap: &Bitmap, rows: u32, valign: VAlign) -> Bitmap {
    let align = match valign {
        VAlign::Top => Align::Left,
        VAlign::Center => Align::Center,
        VAlign::Bottom => Align::Right,
    };
    max_len::fit_to(&bitmap.rotate_counterclockwise(), rows, align).rotate_clockwise()
}

/// Copies of `copy` every `period` columns from the start while they start before `length`,
/// the last one cut at `length` (FR-LAY-07).
fn tile(copy: &Bitmap, period: u32, length: u32) -> Bitmap {
    let mut tiled = Bitmap::new(length, copy.height());
    let mut start = 0;
    while start < length {
        for y in 0..copy.height() {
            for x in (0..copy.width()).filter(|&x| copy.get(x, y)) {
                if start + x < length {
                    tiled.set(start + x, y, true);
                }
            }
        }
        start = start.saturating_add(period);
    }
    tiled
}
