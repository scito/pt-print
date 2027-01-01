// SPDX-License-Identifier: GPL-3.0-only
//! `-r` and `--rotate-repeat` (FR-LAY-06, FR-LAY-07, M11.10, Q-134, Q-147): a text block is laid
//! out unrotated, turned by `--angle` and, with `--rotate-repeat`, repeated along the label.

use std::rc::Rc;

use crate::bitmap::Bitmap;
use crate::compose::{Attempt, Context, LabelStyle, RenderError, text_block, tolerated};
use crate::font_size::FontSize;
use crate::line::{self, Line};
use crate::markdown;
use crate::max_len::{self, Fitted, Limit};
use crate::resolution::Resolution;
use crate::settings::Rotation;
use crate::size_search;
use crate::text::{Align, Rendered, TextError};
use crate::vertical::{Angle, VAlign};

/// The "tape" of an unrotated block without a length: no limit along the label.
const UNLIMITED: u32 = 1 << 20;

/// The larger size at which a text is tried that has no ink at `--min-font-size`: at 4 pt or less
/// a dot can disappear, at this size nothing with ink does.
const VISIBLE_SIZE: u32 = 40;

/// The compact unrotated block.
struct Block {
    bitmap: Bitmap,
    /// The automatic font size, as [`Rendered::size`].
    size: Option<FontSize>,
    /// With `-f` cut to the length (FR-CLI-14).
    cut: bool,
}

/// Renders a text block at most `limit` long and turns it by `--angle`; with `--rotate-repeat` it
/// is repeated along this length.
/// `style.print_width` is the space between the `--vmargin` margins.
///
/// # Errors
/// The errors of the text block; [`TextError::FontSizeNotFound`] if the block does not fit across
/// the tape even at `--min-font-size`; [`TextError::TooLarge`] for that with `--font-size`;
/// [`TextError::TooLong`] if it is longer than the length (with `-f` warnings, FR-CLI-14).
pub(crate) fn render_rotated(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    rotation: Rotation,
    limit: Option<Limit>,
) -> Result<Rendered, RenderError> {
    // the faces first, so that their events stay whichever attempt is kept
    for line in lines {
        context.line_font(&line.font, style.settings.ligatures)?;
    }
    if rotation.angle == Angle::Half {
        return half_turn(context, lines, style, rotation.repeat, limit);
    }
    quarter_turn(context, lines, style, rotation, limit)
}

/// `180`: the block as a normal text block (FR-LAY-02, FR-LAY-04), upside down; with `repeat`
/// copies side by side, a space apart (FR-LAY-07).
fn half_turn(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    repeat: bool,
    limit: Option<Limit>,
) -> Result<Rendered, RenderError> {
    let mut block = |limit: Option<Limit>| -> Result<Rendered, RenderError> {
        let block = max_len::within_length(context, lines, style, limit)?;
        Ok(block.map(|bitmap| bitmap.rotate_half()))
    };
    let (Some(limit), true) = (limit, repeat) else {
        return block(limit);
    };
    // one copy at most as long as the length
    let copy = block(Some(limit.at_most()))?;
    if copy.bitmap.width() == 0 {
        return Ok(blank(style, Some(limit), copy.size));
    }
    // the space of the first line
    let size = copy.size.unwrap_or(FontSize::AUTOMATIC);
    let first = lines.first().map(|line| Rc::clone(&line.font));
    let first = first.unwrap_or_else(|| Rc::new(style.settings.fonts.clone()));
    let font = context.line_font(&first, style.settings.ligatures)?;
    let space = context.engine.advance(font.at(size, style.resolution), " ");
    let period = copy
        .bitmap
        .width()
        .saturating_add(u32::try_from(space).unwrap_or(0))
        .max(1);
    let length = limit.to_px(style.resolution.along);
    Ok(copy.map(|bitmap| tile(&bitmap, period, length)))
}

/// `90` and `270` (FR-LAY-06, Q-147 (2)): the unrotated block on a "tape" along the label, as
/// wide as the space across the tape, padded to it by `-a` and turned.
fn quarter_turn(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    Rotation { angle, repeat }: Rotation,
    limit: Option<Limit>,
) -> Result<Rendered, RenderError> {
    // rendered at the dpi across the tape and stretched after turning, like images (FR-PRN-07)
    let resolution = Resolution::square(style.resolution.across);
    let unstretched = limit.map(|limit| limit.before_stretch(style.resolution));
    let length_px = unstretched.map(|limit| limit.to_px(resolution.along));
    let unrotated = LabelStyle {
        print_width: length_px.unwrap_or(UNLIMITED),
        resolution,
        ..style.clone()
    };
    let space = style.print_width;
    let block =
        context.attempt(|context| compact_block(context, lines, &unrotated, space, unstretched))?;
    if block.value.bitmap.width() == 0 {
        let size = context.keep(block).size;
        return Ok(blank(style, limit, size));
    }
    let fixed = limit.is_some_and(|limit| limit.fixed);
    let Rendered { bitmap, size } = match length_px {
        Some(length) if !block.value.cut && repeat => {
            repeated(context, lines, &unrotated, block, length)?
        }
        // `--fixed-length`: the lines placed along exactly that length (Q-147 (2))
        Some(length) if !block.value.cut && fixed => {
            let block = context.replace(block);
            let spread = LabelStyle {
                print_width: length,
                ..at_size(&unrotated, block.size)
            };
            text_block(context, lines, &spread, None, false)?
        }
        _ => {
            let block = context.keep(block);
            Rendered::new(block.bitmap, block.size)
        }
    };
    let across = max_len::fit_to(&bitmap, space, style.align());
    let turned = if angle == Angle::Quarter {
        across.rotate_counterclockwise()
    } else {
        across.rotate_clockwise()
    }
    .stretch_along(style.resolution.stretch());
    let bitmap = match limit {
        // exactly the length along the tape, also in high resolution
        Some(limit) if repeat || fixed => {
            max_len::fit_to(&turned, limit.to_px(style.resolution.along), Align::Left)
        }
        _ => turned,
    };
    Ok(Rendered::new(bitmap, size))
}

/// A block without ink (Q-248): no length, as without `-r`; with `--fixed-length` blank tape of
/// this length.
fn blank(style: &LabelStyle, limit: Option<Limit>, size: Option<FontSize>) -> Rendered {
    let length = limit
        .filter(|limit| limit.fixed)
        .map_or(0, |limit| limit.to_px(style.resolution.along));
    Rendered::new(Bitmap::new(length, style.print_width), size)
}

/// The compact unrotated block at the largest size at which it fits across the tape (`space`)
/// and, with a length, along it.
fn compact_block(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    space: u32,
    limit: Option<Limit>,
) -> Result<Block, RenderError> {
    let automatic = line::is_automatic(&line::fonts(lines));
    let Rendered { bitmap, size } = match search(context, lines, style, space) {
        Ok(Ok(block)) => block,
        Ok(Err(attempt)) => too_wide(context, attempt, lines, style, space)?,
        // not even `--min-font-size` fits along the length: too long, unless too wide as well
        Err(RenderError::Text(TextError::FontSizeNotFound | TextError::LinesDoNotFit { .. }))
            if automatic && limit.is_some() =>
        {
            let smallest = LabelStyle {
                print_width: UNLIMITED,
                ..at_size(style, Some(style.settings.min_size()))
            };
            let block = text_block(context, lines, &smallest, None, true)?;
            if block.bitmap.width() > space {
                return Err(TextError::FontSizeNotFound.into());
            }
            block
        }
        Err(error) => return Err(error),
    };
    let length_px = limit.map(|limit| limit.to_px(style.resolution.along));
    match (limit, length_px) {
        // without ink it has no length (Q-248)
        (Some(limit), Some(length)) if bitmap.width() > 0 && bitmap.height() > length => {
            Ok(Block {
                bitmap: too_long(context, &bitmap, lines, style, limit)?,
                size,
                cut: true,
            })
        }
        _ => Ok(Block {
            bitmap,
            size,
            cut: false,
        }),
    }
}

/// The search of [`max_len::fit`] for the width across the tape, compact. It only tries sizes up
/// to a little above the one estimated from a render at `--min-font-size`, as the ink width
/// grows almost in proportion to the size and large sizes are slow to measure. Without ink that
/// limits the size (Q-248) it is the smallest one, or that of the largest line with its own size.
fn search(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    space: u32,
) -> Result<Fitted, RenderError> {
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
    let compact = |context: &mut Context<'_>, style: &LabelStyle| {
        text_block(context, lines, style, None, true)
    };
    if !estimated {
        return max_len::fit(context, style, space, compact);
    }
    let min = style.settings.min_size();
    let mut cap = line::largest(&fonts, min);
    for size in [min, FontSize::points(VISIBLE_SIZE).max(min)] {
        let probed = at_size(style, Some(size));
        let probe = context.probe(|context| text_block(context, &growing, &probed, None, true))?;
        let width = probe.bitmap.width();
        if width > 0 {
            let estimate = probe.size.unwrap_or(size).in_proportion(space, width);
            cap = size_search::above(estimate, min);
            break;
        }
    }
    if let Some(max) = style.settings.max_font_size {
        cap = cap.min(max);
    }
    max_len::fit(context, &at_size(style, Some(cap)), space, compact)
}

/// A block wider than the tape even at `--min-font-size`: `could not estimate needed font size`
/// (FR-TXT-04); with `--font-size` [`TextError::TooLarge`], with `-f` a warning and the block
/// clipped across by `-a` (FR-CLI-14).
fn too_wide(
    context: &mut Context<'_>,
    attempt: Attempt<Rendered>,
    lines: &[Line],
    style: &LabelStyle,
    space: u32,
) -> Result<Rendered, RenderError> {
    let fonts = line::fonts(lines);
    if line::is_automatic(&fonts) {
        return Err(TextError::FontSizeNotFound.into());
    }
    let error = TextError::TooLarge {
        size: line::largest(&fonts, FontSize::AUTOMATIC),
        lines: lines.len().max(1),
    };
    let error = tolerated(error, style.force)?;
    let block = context.keep(attempt);
    context.tolerate(error)?;
    Ok(block.map(|bitmap| max_len::fit_to(&bitmap, space, style.align())))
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
    context.tolerate(limit.too_long(lines, bitmap.height(), style.resolution.along))?;
    Ok(fit_rows(
        bitmap,
        limit.to_px(style.resolution.along),
        style.settings.valign,
    ))
}

/// `--rotate-repeat` (FR-LAY-07, Q-147 (3)): the lines repeated until the block covers `length`,
/// so the copies continue the line grid (period = lines · P), cut at `length`.
fn repeated(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    block: Attempt<Block>,
    length: u32,
) -> Result<Rendered, RenderError> {
    let style = LabelStyle {
        print_width: UNLIMITED,
        ..at_size(style, block.value.size)
    };
    let copies =
        |count: u32| -> Vec<Line> { (0..count).flat_map(|_| lines.iter().cloned()).collect() };
    let two = context.probe(|context| text_block(context, &copies(2), &style, None, true));
    let two = match two {
        Ok(two) => two,
        Err(error) => {
            context.keep(block);
            return Err(error);
        }
    };
    let block = context.replace(block);
    // `--vbox cap`, `--tight-lines`: the copies can share dots where one alone does not, so they
    // are smaller (Q-139, Q-143); the period is that of their size
    let (style, one) = if two.size == block.size {
        (style, block.bitmap)
    } else {
        let style = at_size(&style, two.size);
        let one = context.probe(|context| text_block(context, lines, &style, None, true))?;
        (style, one.bitmap)
    };
    let period = two.bitmap.height().saturating_sub(one.height()).max(1);
    let all = text_block(
        context,
        &copies(length.div_ceil(period).saturating_add(1)),
        &style,
        None,
        true,
    )?;
    Ok(all.map(|bitmap| fit_rows(&bitmap, length, VAlign::Top)))
}

/// `style` with the automatic font size limited to `size` (the size found); the same if no line
/// has the automatic size.
fn at_size(style: &LabelStyle, size: Option<FontSize>) -> LabelStyle {
    style.with_max_size(size.or(style.settings.max_font_size))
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
        tiled.draw(copy, start, 0);
        start = start.saturating_add(period);
    }
    tiled
}
