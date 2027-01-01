// SPDX-License-Identifier: GPL-3.0-only
//! The layout of a text block, for plain text and for sections alike (FR-TXT-04, FR-TXT-05,
//! FR-TXT-07, FR-MD-04…07): the size search, smaller sizes until the ink fits, `-f`, the place of
//! the lines across and along the tape. How a line is measured and drawn is up to [`Lines`].

use std::rc::Rc;

use crate::bitmap::Bitmap;
use crate::compose::{RenderError, RenderEvent};
use crate::font_size::FontSize;
use crate::line;
use crate::numeric::extent;
use crate::settings::FontSettings;
use crate::size_search::{self, smaller};
use crate::text::{Rendered, TextBox, TextError, TextStyle};
use crate::vertical::{
    self, LineDistribution, LineInk, LineSpace, Measures, Placement, Problems, VBox,
};

/// The lines of a block at any automatic size: what plain text and sections do differently.
pub(crate) trait Lines {
    /// What [`lay_out`](Self::lay_out) prepares to draw a line.
    type Content;

    /// The font of every line.
    fn fonts(&self) -> Vec<Rc<FontSettings>>;

    fn events(&mut self) -> &mut Vec<RenderEvent>;

    /// The measures of the lines at `size`, with their measuring texts.
    fn measures(&mut self, size: FontSize) -> Vec<Measures>;

    /// The ink of the text of the lines, `None` for a line without.
    ///
    /// # Errors
    /// [`RenderError`] for fonts.
    fn boxes(&mut self, size: FontSize) -> Result<Vec<Option<TextBox>>, RenderError>;

    /// `max_height` of FR-TXT-05 for lines whose text has no ink.
    fn height_without_text(&self, _measures: &Measures, _print_width: i64) -> i64 {
        0
    }

    /// The line `index` with the ink `text`; its images are `image_height` high.
    ///
    /// # Errors
    /// [`RenderError`] for fonts and images.
    fn lay_out(
        &mut self,
        index: usize,
        size: FontSize,
        text: Option<TextBox>,
        image_height: i64,
    ) -> Result<LaidOut<Self::Content>, RenderError>;

    fn draw(&mut self, target: &mut Bitmap, content: &Self::Content, place: &Place);

    /// Adds what stands between the lines.
    ///
    /// # Errors
    /// [`TextError`] if it overlaps a line.
    fn draw_between(
        &mut self,
        _bitmap: &mut Bitmap,
        _block: &Placed,
        _problems: &mut Problems,
    ) -> Result<(), TextError> {
        Ok(())
    }
}

/// A line ready to draw.
pub(crate) struct LaidOut<C> {
    pub content: C,
    pub width: i32,
    /// Height of its images, which all have the same one, if it has any.
    pub image_height: Option<i64>,
}

/// Where a line is drawn.
pub(crate) struct Place {
    pub index: usize,
    pub size: FontSize,
    pub x: i32,
    pub baseline: i64,
    /// `max_height` of FR-TXT-05.
    pub max_height: i64,
}

/// A block whose lines have their place.
pub(crate) struct Placed<'a> {
    pub style: &'a TextStyle<'a>,
    pub space: &'a LineSpace,
    pub placement: &'a Placement,
    /// The ink of the lines with their images.
    pub inks: &'a [LineInk],
    /// The lines drawn on their own, if they may overlap.
    pub separate: &'a [Bitmap],
    /// Whether the lines have different fonts or sizes.
    pub mixed: bool,
}

/// Renders a block to an image of height `print_width` (FR-TXT-04, FR-TXT-05, FR-TXT-07).
///
/// # Errors
/// [`RenderError`] if no font size fits, the block is too high, lines overlap or a line cannot
/// be laid out.
pub(crate) fn render_block(
    lines: &mut impl Lines,
    style: &TextStyle,
) -> Result<Rendered, RenderError> {
    let settings = style.settings;
    let fonts = lines.fonts();
    if !line::is_automatic(&fonts) {
        let size = line::largest(&fonts, FontSize::AUTOMATIC);
        lines.events().extend(line::size_events(&fonts, size));
        return Ok(Rendered::new(render_forced(lines, style, size)?, None));
    }
    // the "tape" of a compact block is a length along the label, not a tape to name
    let not_found = || {
        if style.compact {
            TextError::FontSizeNotFound
        } else {
            TextError::not_found(fonts.len().max(1), style.print_width)
        }
    };
    if fonts.is_empty() {
        return Err(not_found().into());
    }
    // FR-TXT-07: the largest size at which all lines fit with the minimum distance; with the
    // defaults the rule of FR-TXT-04.
    let fits = |size| {
        let height = settings.block_height(&lines.measures(size), style.resolution.across);
        height <= i64::from(style.print_width)
    };
    let mut size = size_search::upwards(settings.min_size(), settings.max_size(), fits)
        .ok_or_else(not_found)?;
    let shrinks = settings.shrinks() || line::is_mixed(&fonts);
    if !shrinks {
        lines.events().extend(line::size_events(&fonts, size));
    }
    let bitmap = loop {
        let rendered = render_at(lines, style, size, &mut Problems::strict());
        match rendered.and_then(|bitmap| within_limit(bitmap, style, size, fonts.len())) {
            Ok(bitmap) => break Some(bitmap),
            // `font`, `cap`, lines of different sizes: smaller until the ink fits (Q-128, Q-139,
            // Q-214)
            Err(RenderError::Text(error)) if shrinks && settings.shrinkable(&error) => {
                match smaller(size, settings.min_size()) {
                    Some(next) => size = next,
                    // `-f`: at 4 pt with warnings (FR-CLI-14)
                    None if style.force => break None,
                    None => return Err(not_found().into()),
                }
            }
            Err(RenderError::Text(error)) if style.force && vertical::forceable(&error) => {
                break None;
            }
            Err(error) => return Err(error),
        }
    };
    if shrinks {
        lines.events().extend(line::size_events(&fonts, size));
    }
    let bitmap = match bitmap {
        Some(bitmap) => bitmap,
        None => render_forced(lines, style, size)?,
    };
    Ok(Rendered::new(bitmap, Some(size)))
}

/// `bitmap`, unless it is a compact block that is longer than its limit with the ink outside of the
/// boxes; the blocks of other sizes and with `-f` are checked along the label (FR-LAY-06).
fn within_limit(
    bitmap: Bitmap,
    style: &TextStyle,
    size: FontSize,
    lines: usize,
) -> Result<Bitmap, RenderError> {
    if style.compact && bitmap.height() > style.print_width {
        return Err(TextError::TooLarge { size, lines }.into());
    }
    Ok(bitmap)
}

/// [`render_at`], with `-f` turning the errors of FR-CLI-14 into [`RenderEvent::Forced`].
fn render_forced(
    lines: &mut impl Lines,
    style: &TextStyle,
    size: FontSize,
) -> Result<Bitmap, RenderError> {
    let mut problems = Problems::new(style.force);
    let bitmap = render_at(lines, style, size, &mut problems)?;
    lines.events().extend(problems.into_warnings());
    Ok(bitmap)
}

/// The space for the lines of a block: `print_width`, with [`TextStyle::compact`] the height of
/// the block at the measures of its lines (at least 1).
fn image_height(style: &TextStyle, measures: &[Measures]) -> u32 {
    if !style.compact {
        return style.print_width;
    }
    let across = style.resolution.across;
    extent(style.settings.block_height(measures, across).max(1))
}

/// Lays out and draws the lines at the automatic size `size`.
fn render_at<L: Lines>(
    lines: &mut L,
    style: &TextStyle,
    size: FontSize,
    problems: &mut Problems,
) -> Result<Bitmap, RenderError> {
    let (settings, across) = (style.settings, style.resolution.across);
    let fonts = lines.fonts();
    let measures = lines.measures(size);
    let height = image_height(style, &measures);
    let print_width = i64::from(height);

    let boxes = lines.boxes(size)?;
    // `max_height` of the lines with the same font and size
    let heights = line::by_font(&fonts, |same| {
        let inked = same.iter().filter_map(|&index| boxes[index]);
        match inked.map(|ink| ink.height()).max() {
            None => lines.height_without_text(&measures[same[0]], print_width),
            Some(height) => i64::from(height),
        }
    });
    let ink = |(bounds, (measures, max_height)): (&Option<TextBox>, (&Measures, &i64))| {
        settings.line_ink(measures, TextBox::rows(*bounds), *max_height)
    };
    let of_font = measures.iter().zip(&heights);
    let text_inks: Vec<LineInk> = boxes.iter().zip(of_font).map(ink).collect();
    let too_large = || TextError::TooLarge {
        size: line::largest(&fonts, size),
        lines: fonts.len().max(1),
    };
    let space = LineSpace::new(settings, print_width, &measures, &heights, across);
    if settings.distribution != LineDistribution::Stack {
        // the boxes do not depend on the images: fail before loading them; with `-f` the
        // problems are reported by the placement below
        let mut ignored = Problems::new(problems.force());
        vertical::place_with(settings, &text_inks, &space, too_large(), &mut ignored)?;
    }

    let mut laid = Vec::with_capacity(boxes.len());
    let mut inks = Vec::with_capacity(boxes.len());
    for (index, (bounds, ink)) in boxes.iter().zip(&text_inks).enumerate() {
        // images reach from the top of the line box to the baseline (FR-MD-05, Q-61): with
        // `ink` `max_height − ofs`
        let image_height = (-ink.box_top).clamp(1, space.boxes[index].height.max(1));
        let line = lines.lay_out(index, size, *bounds, image_height)?;
        // with `stack` the ink of a line includes its images (FR-TXT-07)
        inks.push(match line.image_height {
            Some(height) => LineInk {
                top: ink.top.min(-height),
                bottom: ink.bottom.max(0),
                ..*ink
            },
            None => *ink,
        });
        laid.push(line);
    }
    let mut placement = vertical::place_with(settings, &inks, &space, too_large(), problems)?;
    let mut height = height;
    if settings.vbox != VBox::Ink {
        let (above, below) = vertical::ink_outside(&placement, &inks, print_width);
        if style.compact {
            // along the label there is space for it (FR-LAY-06)
            placement.move_down(above);
            height = extent(print_width + above + below);
        } else if above > 0 || below > 0 {
            problems.report(too_large())?;
        }
    }

    let length = laid.iter().map(|line| line.width).max().unwrap_or(0).max(0);
    let mut bitmap = Bitmap::new(extent(length), height);
    let overlap = settings.may_overlap(&measures, across);
    let mut separate = Vec::new();
    for (index, (line, &baseline)) in laid.iter().zip(&placement.baselines).enumerate() {
        let place = Place {
            index,
            size,
            x: style.align.offset(length - line.width),
            baseline,
            max_height: heights[index],
        };
        if overlap {
            let mut alone = Bitmap::new(extent(length), height);
            lines.draw(&mut alone, &line.content, &place);
            separate.push(alone);
        } else {
            lines.draw(&mut bitmap, &line.content, &place);
        }
    }
    vertical::join_lines_with(&mut bitmap, &separate, problems)?;
    let block = Placed {
        style,
        space: &space,
        placement: &placement,
        inks: &inks,
        separate: &separate,
        mixed: line::is_mixed(&fonts),
    };
    lines.draw_between(&mut bitmap, &block, problems)?;
    Ok(bitmap)
}
