// SPDX-License-Identifier: GPL-3.0-only
//! Rendering a whole label: jobs in order, joined horizontally (FR-OUT-01), middle mark.

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

use crate::bidi;
use crate::bitmap::Bitmap;
use crate::contents::{self, Contents, Notes, Side};
use crate::drawing::{self, DrawError, DrawStyle};
use crate::font::{FontError, FontProvider, FontSpec, display_name};
use crate::font_size::FontSize;
use crate::frame::{Frame, FrameTooSmall};
use crate::image::{ImageError, ImageSource};
use crate::job::{FontSetting, Job, Overlay, overlay_group};
use crate::line::{Line, lines_of};
use crate::literal::plain;
use crate::markdown::{self, MarkdownError};
use crate::math::{self, Formula, FormulaFonts, MathError};
use crate::qr::{self, Across, Neighbours, QrEcc, QrError};
use crate::resolution::Resolution;
use crate::symbol_fonts::{SymbolFont, SymbolFonts};
use crate::text::SymbolSource;
use crate::text::{
    Align, Face, Ligatures, Row, TextEngine, TextError, TextEvent, TextStyle, render_text,
};
use crate::vertical::{Vertical, VerticalSetting};
use crate::{flag, image, marks, max_len, rotate, upright, wrap};

/// Global settings for rendering a label.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct LabelStyle {
    /// Tape width in pixels.
    pub print_width: u32,
    /// `--full-width`: rows printed beyond each edge of the tape, where `--vline` and the ground
    /// of `--invert` go on; the label is `print_width` + 2 · `overlap` high (FR-OUT-08).
    pub overlap: u32,
    /// The strip at each edge of the tape outside `print_width`, which stays white; `--vmargin`
    /// counts from the edge of the tape, so it includes this strip (FR-OUT-06, Q-167).
    pub edge: u32,
    /// Whether `--full-width` would make this strip smaller (Q-168).
    pub full_width_helps: bool,
    /// Render resolution (E1: printer dpi; 180 with `--force-tape-width`; `--lp-dpi` for `lp`;
    /// along the tape twice with `--high-resolution`, FR-PRN-07).
    pub resolution: Resolution,
    /// `--font`.
    pub font: String,
    /// `--code-font` (FR-MD-07).
    pub code_font: String,
    /// `--symbol-fonts` (FR-TXT-03).
    pub symbol_fonts: SymbolFonts,
    /// `-m`: text blocks are Markdown (FR-MD).
    pub markdown: bool,
    /// `--latex`: `$…$` in text blocks is a formula (FR-TEX).
    pub latex: bool,
    /// `--font-size`.
    pub font_size: FontSize,
    /// `--text-threshold` in percent; `None`: the default of the resolution (FR-TXT-06).
    pub text_threshold: Option<u8>,
    /// `-a`; `None` if not given: by the direction of the text (FR-EXT-18).
    pub align: Option<Align>,
    /// The vertical placement before the first of its options (FR-TXT-07).
    pub vertical: Vertical,
    /// `--measure-extra`: added to the measuring text with `--vbox measure` (Q-141).
    pub measure_extra: String,
    /// `-M`.
    pub middlemark: bool,
    /// `--mirror` (FR-OUT-04).
    pub mirror: bool,
    /// `--qr-ecc` (FR-QR-01).
    pub qr_ecc: QrEcc,
    /// `-f`: an image or text that does not fit is clipped with a warning (FR-CLI-14).
    pub force: bool,
    /// The largest automatic font size of single text blocks, by the index of their job, below
    /// that of `--max-font-size` (FR-EXT-08); see [`Label::font_sizes`].
    pub size_limits: Vec<(usize, FontSize)>,
}

impl LabelStyle {
    /// The alignment in effect; without `-a` left, unless [`LabelStyle::with_direction`] or
    /// [`LabelStyle::for_job`] chose another one.
    pub(crate) fn align(&self) -> Align {
        self.align.unwrap_or_default()
    }

    /// The style for a text block of `lines`: without `-a` a block from right to left is aligned
    /// right (FR-EXT-18).
    pub(crate) fn with_direction<'a>(self, lines: impl Iterator<Item = &'a str>) -> Self {
        if self.align.is_none() && self.vertical.direction.is_rtl_block(lines) {
            return Self {
                align: Some(Align::Right),
                ..self
            };
        }
        self
    }

    /// The style of `job` at `index`: [`limited`](Self::limited) and with the alignment of its
    /// text. With `--vertical` the start of the label stays the default; a flag label aligns only
    /// the lines of its copies (`flag.rs`).
    fn for_job(&self, job: &Job, index: usize) -> Cow<'_, Self> {
        let limited = self.limited(index);
        let vertical = &self.vertical;
        match job {
            Job::Text(block) if self.align.is_none() && !vertical.upright && !vertical.flag => {
                let lines: Vec<String> = block.lines.iter().map(|line| plain(line)).collect();
                Cow::Owned(
                    limited
                        .into_owned()
                        .with_direction(lines.iter().map(String::as_str)),
                )
            }
            _ => limited,
        }
    }

    /// The style of the job at `index` with its limit of [`LabelStyle::size_limits`].
    fn limited(&self, index: usize) -> Cow<'_, Self> {
        let limit = self.size_limits.iter().find(|(job, _)| *job == index);
        let Some(&(_, limit)) = limit else {
            return Cow::Borrowed(self);
        };
        let mut style = self.clone();
        let max = style.vertical.max_font_size;
        style.vertical.max_font_size = Some(max.map_or(limit, |max| max.min(limit)));
        Cow::Owned(style)
    }

    /// Applies `--font`, `--code-font`, `--symbol-fonts` or `--font-size`; it replaces the earlier value of the
    /// same option (Q-212).
    fn apply_font(&mut self, setting: &FontSetting) {
        match setting {
            FontSetting::Font(font) => self.font.clone_from(font),
            FontSetting::CodeFont(font) => self.code_font.clone_from(font),
            FontSetting::SymbolFonts(fonts) => self.symbol_fonts.clone_from(fonts),
            FontSetting::Size(size) => self.font_size = *size,
        }
    }
}

/// What happened while rendering; the CLI turns events into output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderEvent {
    /// The platform font lookup is not available (FR-TXT-03).
    FontLookupUnavailable,
    /// The font file used (FR-TXT-03, `--debug`).
    UsingFontFile(std::path::PathBuf),
    /// No face has the name of the font, the closest one of its family is used (FR-TXT-03, Q-232).
    ClosestFont {
        /// The font as given.
        font: String,
        /// The family.
        family: String,
    },
    /// Font size events of a text block (FR-TXT-04).
    Text(TextEvent),
    /// `-f`: an image higher than the tape was clipped (FR-IMG-01, FR-CLI-14).
    ImageClipped(ImageTooHigh),
    /// `-f`: a margin of `--vmargin` without effect (FR-OUT-06, FR-CLI-14).
    MarginIgnored(MarginTooSmall),
    /// `-f`: a drawing was clipped at its area; always [`DrawError::Outside`] (FR-EXT-06,
    /// FR-CLI-14).
    DrawingClipped(DrawError),
    /// `-f`: a QR code with modules of 1 px; always [`QrError::SmallModules`] (FR-QR-01, Q-181,
    /// FR-CLI-14).
    QrHardToScan(QrError),
}

/// An image `-i` higher than the tape or than the space between the `--vmargin` margins
/// (FR-IMG-01, FR-OUT-06).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageTooHigh {
    /// The image.
    pub path: std::path::PathBuf,
    /// Its height in px.
    pub height: u32,
    /// The tape width in px, or the space between the margins.
    pub space: u32,
    /// Whether `--vmargin` sets margins.
    pub vmargin: bool,
}

impl std::fmt::Display for ImageTooHigh {
    /// `image '<file>' is higher than the tape: <h> px, tape <n> px`, or with margins
    /// `… than the space between the --vmargin margins: <h> px, space <n> px`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (what, name) = if self.vmargin {
            ("the space between the --vmargin margins", "space")
        } else {
            ("the tape", "tape")
        };
        write!(
            f,
            "image '{}' is higher than {what}: {} px, {name} {} px",
            self.path.display(),
            self.height,
            self.space
        )
    }
}

/// A margin of `--vmargin` smaller than the strip at the edge of the tape that is not printed
/// (FR-OUT-06, Q-168).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarginTooSmall {
    /// The margin in px.
    pub margin: u32,
    /// The strip in px.
    pub edge: u32,
    /// Resolution across the tape.
    pub dpi: u32,
    /// Whether `--full-width` helps.
    pub full_width_helps: bool,
}

impl std::fmt::Display for MarginTooSmall {
    /// `--vmargin of <m> px has no effect: <edge> px (<mm> mm) at the edge of the tape are not
    /// printed[, use --full-width]`; the mm are rounded up, so that they are enough as a margin.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let tenth_mm = (u64::from(self.edge) * 254).div_ceil(u64::from(self.dpi.max(1)));
        write!(
            f,
            "--vmargin of {} px has no effect: {} px ({}.{} mm) at the edge of the tape are not \
             printed{}",
            self.margin,
            self.edge,
            tenth_mm / 10,
            tenth_mm % 10,
            if self.full_width_helps {
                ", use --full-width"
            } else {
                ""
            }
        )
    }
}

/// Errors when rendering a label.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    /// Font not found or unknown style (FR-TXT-03).
    #[error(transparent)]
    Font(#[from] FontError),
    /// A text block could not be rendered (FR-TXT-04/05).
    #[error(transparent)]
    Text(#[from] TextError),
    /// An image could not be loaded (FR-IMG-03).
    #[error(transparent)]
    Image(#[from] ImageError),
    /// A Markdown text block could not be rendered (FR-MD-04, FR-MD-05).
    #[error(transparent)]
    Markdown(#[from] MarkdownError),
    /// A formula could not be set (FR-TEX-02, FR-TEX-03).
    #[error(transparent)]
    Math(#[from] MathError),
    /// A QR code could not be rendered (FR-QR-01).
    #[error(transparent)]
    Qr(#[from] QrError),
    /// A drawing from SVG path data could not be rendered (FR-EXT-06).
    #[error(transparent)]
    Draw(#[from] DrawError),
    /// An image `-i` higher than the tape, without `-f` (FR-IMG-01, FR-CLI-14).
    #[error("{0}")]
    ImageTooHigh(ImageTooHigh),
    /// A margin of `--vmargin` without effect, without `-f` (FR-OUT-06, FR-CLI-14).
    #[error("{0}")]
    MarginTooSmall(MarginTooSmall),
    /// `--frame` leaves no space for its content (FR-OUT-09).
    #[error(transparent)]
    Frame(#[from] FrameTooSmall),
    /// `--vmargin` leaves no dot between the margins (FR-OUT-06).
    #[error("--vmargin of {top} px and {bottom} px leaves no dot on a tape of {tape} px")]
    NoRoom {
        /// The white space at the top of the tape in px.
        top: u32,
        /// The white space at the bottom of the tape in px.
        bottom: u32,
        /// The width of the tape in px.
        tape: u32,
    },
}

/// What rendering a job needs besides the job and the style.
pub(crate) struct Context<'a> {
    pub engine: &'a mut TextEngine,
    pub faces: &'a mut FaceCache,
    pub fonts: &'a mut dyn FontProvider,
    pub images: &'a mut dyn ImageSource,
    pub events: &'a mut Vec<RenderEvent>,
    /// About the job being rendered, for the preview.
    pub notes: Notes,
}

impl Context<'_> {
    /// The face for a font value, loaded on first use, with the fonts for characters it lacks and
    /// the ligatures of the text block (FR-TXT-03, FR-TXT-06).
    pub fn face(
        &mut self,
        font: &str,
        symbols: &SymbolFonts,
        ligatures: Ligatures,
    ) -> Result<Face, RenderError> {
        let face = self
            .faces
            .with_symbols(font, symbols, self.fonts, self.events)?;
        Ok(face.with_ligatures(ligatures))
    }

    /// The formula `tex`, laid out on first use; characters missing in the fonts for formulas
    /// come from `font` (`--font`), then from `symbols` (FR-TEX-03).
    pub fn formula(
        &mut self,
        tex: &str,
        font: &str,
        symbols: &SymbolFonts,
    ) -> Result<Rc<Formula>, RenderError> {
        let key = (tex.to_owned(), font.to_owned(), symbols.clone());
        if let Some(formula) = self.faces.formulas.get(&key) {
            return Ok(Rc::clone(formula));
        }
        // single characters, no ligatures
        let face = self.face(font, symbols, Ligatures::Standard)?;
        let formula = Rc::new(Formula::new(tex, &face, &mut self.faces.formula_fonts)?);
        self.faces.formulas.insert(key, Rc::clone(&formula));
        Ok(formula)
    }
}

/// Faces by font value and formulas by their text and font; each value is looked up once per label.
#[derive(Default)]
pub(crate) struct FaceCache {
    faces: HashMap<String, Face>,
    /// With the faces of `--symbol-fonts`.
    with_symbols: HashMap<(String, SymbolFonts), Face>,
    formulas: HashMap<(String, String, SymbolFonts), Rc<Formula>>,
    formula_fonts: FormulaFonts,
}

impl FaceCache {
    fn get(
        &mut self,
        font: &str,
        fonts: &mut dyn FontProvider,
        events: &mut Vec<RenderEvent>,
    ) -> Result<Face, RenderError> {
        if let Some(face) = self.faces.get(font) {
            return Ok(face.clone());
        }
        let face = load_face(font, fonts, events)?;
        self.faces.insert(font.to_owned(), face.clone());
        Ok(face)
    }

    /// The face of `font` with those of `symbols`; each has to exist, also if no character needs
    /// it (Q-218).
    fn with_symbols(
        &mut self,
        font: &str,
        symbols: &SymbolFonts,
        fonts: &mut dyn FontProvider,
        events: &mut Vec<RenderEvent>,
    ) -> Result<Face, RenderError> {
        let key = (font.to_owned(), symbols.clone());
        if let Some(face) = self.with_symbols.get(&key) {
            return Ok(face.clone());
        }
        let face = self.get(font, fonts, events)?;
        let sources = symbols
            .entries()
            .iter()
            .map(|entry| match entry {
                SymbolFont::Embedded => Ok(SymbolSource::Embedded),
                SymbolFont::Font(font) => self.get(font, fonts, events).map(SymbolSource::Face),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let face = face.with_symbols(sources);
        self.with_symbols.insert(key, face.clone());
        Ok(face)
    }
}

/// The part of `--vmargin` inside the print width over a number of columns of a label, for the
/// preview (FR-PRV-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Margins {
    /// Number of columns.
    pub width: u32,
    /// Rows of the top margin.
    pub top: u32,
    /// Rows of the bottom margin.
    pub bottom: u32,
}

/// A rendered label with its `--vmargin` margins and contents, from its start on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// The image.
    pub image: Bitmap,
    /// The margins of its parts.
    pub margins: Vec<Margins>,
    /// What it contains, for the preview.
    pub contents: Contents,
    /// The automatic font size of the text blocks that have one, by the index of their job.
    pub font_sizes: Vec<(usize, FontSize)>,
}

/// Renders all jobs into one image; `None` if there is nothing to render (FR-OUT-01, FR-OUT-02).
///
/// # Errors
/// [`RenderError`] from fonts, text or images.
pub fn render_label(
    jobs: &[Job],
    style: &LabelStyle,
    fonts: &mut dyn FontProvider,
    images: &mut dyn ImageSource,
    events: &mut Vec<RenderEvent>,
) -> Result<Option<Bitmap>, RenderError> {
    let label = render_with_margins(jobs, style, fonts, images, events)?;
    Ok(label.map(|label| label.image))
}

/// As [`render_label`], with the margins of the label.
///
/// # Errors
/// As [`render_label`].
pub fn render_with_margins(
    jobs: &[Job],
    style: &LabelStyle,
    fonts: &mut dyn FontProvider,
    images: &mut dyn ImageSource,
    events: &mut Vec<RenderEvent>,
) -> Result<Option<Label>, RenderError> {
    let mut engine = TextEngine::with_threshold(style.text_threshold);
    let mut faces = FaceCache::default();
    let mut context = Context {
        engine: &mut engine,
        faces: &mut faces,
        fonts,
        images,
        events,
        notes: Notes::default(),
    };
    let mut parts = Parts {
        print_width: style.print_width,
        overlap: style.overlap,
        ..Parts::default()
    };
    // `style` has the settings before the first of their options (Q-91, Q-212).
    let mut current = style.clone();
    // `--vmargin` was given, not only the configuration key (Q-168)
    let mut vmargin_given = false;
    // `--frame` or `--no-frame` since the start of the last element
    let mut frame_changed = false;
    let mut overlay = None;
    let mut element: Option<Element> = None;
    let mut font_sizes = Vec::new();
    for (index, job) in jobs.iter().enumerate() {
        match job {
            Job::Align(next) => {
                current.align = Some(*next);
                continue;
            }
            Job::Vertical(setting) => {
                frame_changed |= matches!(setting, VerticalSetting::Frame(_));
                current.vertical.apply(*setting);
                vmargin_given |= matches!(setting, VerticalSetting::VMargin(_));
                continue;
            }
            Job::Font(setting) => {
                current.apply_font(setting);
                continue;
            }
            Job::Overlay(ink) => {
                overlay = Some(*ink);
                continue;
            }
            _ => {}
        }
        context.events.extend(ignored_distribution(job, &current));
        // An overlay belongs to the element before it, which has the ground and the frame.
        let below = match (overlay.take(), element.take()) {
            (Some(ink), Some(below)) => Some((ink, below)),
            (_, finished) => {
                parts.push_element(finished);
                if std::mem::take(&mut frame_changed) {
                    parts.close_frame();
                }
                None
            }
        };
        let (invert, frame) = match &below {
            Some((_, below)) => (below.invert, below.frame),
            None => parts.start_element(jobs, index, &current.vertical, style)?,
        };
        if vmargin_given && !matches!(job, Job::Cutmark | Job::Pad(_)) {
            current.check_margins(context.events)?;
        }
        check_letters(&mut context, job, &current)?;
        let events = context.events.len();
        let (image, contents) = render_job(
            &mut context,
            job,
            &current.for_job(job, index),
            frame.as_ref(),
            qr_neighbours(jobs, index, style.vertical.invert, frame.as_ref()),
        )?;
        let of_job = context.events.get(events..).unwrap_or_default();
        font_sizes.extend(max_len::chosen_size(of_job).map(|size| (index, size)));
        let (image, contents) = match below {
            Some((ink, below)) => {
                let both = below.image.overlaid(&image, ink == Overlay::White);
                let mut joined = Contents::default();
                let start = |part: &Bitmap| (both.width() - part.width()) / 2;
                joined.append(below.contents, start(&below.image));
                joined.append(contents, start(&image));
                (both, joined)
            }
            None => (image, contents),
        };
        element = Some(Element {
            image,
            contents,
            invert,
            frame,
        });
    }
    parts.push_element(element);
    check_glyphs(&mut context, style.force)?;
    Ok(finish(parts, style, font_sizes))
}

/// The warning about a `--line-distribution` that `--valign` overrides for a text block
/// (FR-TXT-07, Q-138).
fn ignored_distribution(job: &Job, style: &LabelStyle) -> Option<RenderEvent> {
    let (distribution, valign) = style
        .vertical
        .ignored_distribution()
        .filter(|_| matches!(job, Job::Text(_)))?;
    Some(RenderEvent::Text(TextEvent::DistributionIgnored {
        distribution,
        valign,
    }))
}

/// Letters that would print wrong (FR-EXT-18): with `--vertical` those of a joined script, an
/// error, with `-f` a warning; Hebrew vowel points, a warning.
fn check_letters(
    context: &mut Context<'_>,
    job: &Job,
    style: &LabelStyle,
) -> Result<(), RenderError> {
    let Job::Text(block) = job else {
        return Ok(());
    };
    for line in block.lines.iter().map(|line| plain(line)) {
        if style.vertical.upright && line.chars().any(bidi::is_joined) {
            let error = TextError::NotJoined { line: line.clone() };
            if !style.force {
                return Err(error.into());
            }
            let warning = RenderEvent::Text(TextEvent::Forced(error));
            context.events.push(warning);
        }
        if bidi::has_vowel_points(&line) {
            let warning = RenderEvent::Text(TextEvent::VowelPoints(line));
            context.events.push(warning);
        }
    }
    Ok(())
}

/// Characters no font has are an error, with `-f` a warning each (FR-TXT-03, FR-CLI-14, Q-210).
fn check_glyphs(context: &mut Context<'_>, force: bool) -> Result<(), RenderError> {
    for error in context.engine.take_missing() {
        if !force {
            return Err(error.into());
        }
        let warning = RenderEvent::Text(TextEvent::Forced(error));
        context.events.push(warning);
    }
    Ok(())
}

/// An element of the label: a print command with those that `--overlay` draws on top of it
/// (FR-OUT-10).
struct Element {
    /// Black on white, with the rows beyond the edges of the tape (FR-OUT-08).
    image: Bitmap,
    contents: Contents,
    invert: bool,
    frame: Option<Frame>,
}

/// The image of one job, black on white, with the rows beyond the edges of the tape, and its
/// contents. `style` carries the alignment and the vertical placement in effect.
fn render_job(
    context: &mut Context<'_>,
    job: &Job,
    style: &LabelStyle,
    frame: Option<&Frame>,
    neighbours: Neighbours,
) -> Result<(Bitmap, Contents), RenderError> {
    let margins = style.margins_inside(&style.vertical, frame);
    let events = context.events.len();
    context.notes = Notes::default();
    let image = match job {
        Job::Cutmark => marks::cutmark(style.print_width).stretch_along(style.resolution.stretch()),
        Job::Pad(length) => marks::padding(
            style.print_width,
            length.to_px(style.resolution.along).max(1),
        ),
        _ => between_margins(context, job, style, margins, frame, neighbours)?,
    };
    // A line goes on beyond the edges of the tape where --vmargin leaves no space (FR-OUT-08).
    let (top, bottom) = margins;
    let line = |margin: u32| matches!(job, Job::VLine(_)) && margin == 0;
    let contents = contents::of_job(
        job,
        &style.vertical,
        style.align(),
        &image,
        margins,
        context.events.get(events..).unwrap_or_default(),
        std::mem::take(&mut context.notes),
    );
    let image = image.with_overlap(style.overlap, line(top), line(bottom));
    Ok((image, contents))
}

/// The label of all parts, with middle mark and mirrored.
fn finish(
    mut parts: Parts,
    style: &LabelStyle,
    font_sizes: Vec<(usize, FontSize)>,
) -> Option<Label> {
    let label = parts.label();
    let label = if style.middlemark {
        Some(marks::middlemark(
            label,
            style.print_width,
            style.resolution.along,
            style.overlap,
            |x| parts.ground_is_black(x),
        ))
    } else {
        label
    };
    // FR-OUT-04: the whole label, after the middle mark.
    label.map(|mut image| {
        let mut margins = parts.margins;
        let mut contents = parts.contents;
        if style.mirror {
            image = image.mirror_along();
            margins.reverse();
            contents = contents.mirrored(image.width());
        }
        Label {
            image,
            margins,
            contents,
            font_sizes,
        }
    })
}

/// Text, an image, a QR code, a vertical line or a drawing, rendered into the space between the `--vmargin` margins and
/// placed below the top one (FR-OUT-06). `style` carries the alignment and the vertical
/// placement in effect, `margins` the space at the top and bottom, with `--frame` up to the
/// content of the frame (FR-OUT-09).
fn between_margins(
    context: &mut Context<'_>,
    job: &Job,
    style: &LabelStyle,
    (top, bottom): (u32, u32),
    frame: Option<&Frame>,
    neighbours: Neighbours,
) -> Result<Bitmap, RenderError> {
    let space = style.space(top, bottom)?;
    let inner = LabelStyle {
        print_width: space,
        ..style.clone()
    };
    if let Job::Text(lines) = job
        && inner.vertical.flag
    {
        return flag::render_flag(
            context,
            &lines_of(lines, &inner),
            &inner,
            style.print_width,
            top,
            frame,
            text_block,
        );
    }
    let part = match job {
        Job::Text(lines) if inner.vertical.upright => {
            upright::render_upright(context, &lines_of(lines, &inner), &inner)?
        }
        Job::Text(lines) if inner.vertical.rotated() => {
            rotate::render_rotated(context, &lines_of(lines, &inner), &inner, text_block)?
        }
        Job::Text(lines) => {
            let lines = lines_of(lines, &inner);
            max_len::within_length(context, &lines, &inner, |context, style| {
                text_block(context, &lines, style, false)
            })?
        }
        // Images and QR codes keep their size on the tape (FR-PRN-07).
        Job::Image { path, scaled } => {
            let image = image::load(
                context.images,
                path,
                scaled.then_some(space),
                inner.vertical.image_conversion(),
                style.resolution.stretch(),
            )?;
            let margins = top > 0 || bottom > 0;
            fit_image(context, image, path, &inner, margins)?
        }
        Job::QrCode(text) => {
            let (above, below) = style.white_around((top, bottom), frame);
            let across = Across {
                space,
                above,
                below,
            };
            let code = qr::render_qr(text, style.qr_ecc, across, neighbours)?;
            context.notes.qr_module = Some(code.module);
            if code.module == 1 {
                let small = QrError::SmallModules {
                    dpi: style.resolution.across,
                };
                if !style.force {
                    return Err(small.into());
                }
                let event = RenderEvent::QrHardToScan(small);
                if !context.events.contains(&event) {
                    context.events.push(event);
                }
            }
            code.bitmap.stretch_along(style.resolution.stretch())
        }
        // px count raster lines, as for `--pad` (FR-MRK-04, Q-152 (3)).
        Job::VLine(length) => marks::vline(space, length.to_px(style.resolution.along).max(1)),
        Job::SvgPath(data) => {
            let settings = &inner.vertical;
            let draw = DrawStyle {
                viewbox: settings.draw_viewbox,
                stroke: settings.draw_stroke,
                fill: settings.draw_fill,
                resolution: style.resolution,
                force: style.force,
            };
            let (drawing, outside) = drawing::render_path(data, space, &draw)?;
            if !outside.is_empty() {
                context.notes.sides = outside;
                let outside = DrawError::Outside(data.clone());
                context.events.push(RenderEvent::DrawingClipped(outside));
            }
            drawing
        }
        _ => return Ok(Bitmap::new(0, 0)),
    };
    Ok(with_margins(part, top, bottom))
}

/// A text block, with `-m` as Markdown, with `--latex` with formulas (FR-TXT, FR-MD, FR-TEX);
/// `compact`: as high as the block ([`TextStyle::compact`], FR-LAY-06).
fn text_block(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    compact: bool,
) -> Result<Bitmap, RenderError> {
    if style.markdown || (style.latex && lines.iter().any(|line| math::has_formula(&line.text))) {
        return markdown::render_sections(context, lines, style, compact);
    }
    // a block without formulas is the same with and without `--latex` (FR-TEX-01)
    let unescaped: Vec<Line>;
    let lines = if style.latex {
        let unescape = |line: &Line| Line {
            text: plain(&line.text.replace("\\$", "$")),
            font: Rc::clone(&line.font),
            direction: line.direction,
        };
        unescaped = lines.iter().map(unescape).collect();
        &unescaped
    } else {
        lines
    };
    if style.vertical.wrap {
        return wrap::render_wrapped(context, lines, style);
    }
    plain_text(context, lines, style, compact)
}

/// A text block without Markdown, formulas and `-W` (FR-TXT-04, FR-TXT-05, FR-TXT-07).
pub(crate) fn plain_text(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    compact: bool,
) -> Result<Bitmap, RenderError> {
    let mut rows = Vec::with_capacity(lines.len());
    for line in lines {
        rows.push(Row {
            text: line.text.clone(),
            font: Rc::clone(&line.font),
            face: context
                .face(
                    &line.font.font,
                    &line.font.symbol_fonts,
                    style.vertical.ligatures,
                )?
                .with_direction(line.direction),
        });
    }
    let mut events = Vec::new();
    let style = TextStyle {
        compact,
        ..style.text_style()
    };
    let result = render_text(context.engine, &rows, &style, &mut events);
    context
        .events
        .extend(events.into_iter().map(RenderEvent::Text));
    Ok(result?)
}

/// `part` with `top` white rows above and `bottom` below it (`--vmargin`, FR-OUT-06). The rows
/// below count too: the label is centred on the print head by its height (FR-PRN-01).
fn with_margins(part: Bitmap, top: u32, bottom: u32) -> Bitmap {
    if top == 0 && bottom == 0 {
        return part;
    }
    let mut moved = Bitmap::new(part.width(), part.height() + top + bottom);
    for y in 0..part.height() {
        for x in 0..part.width() {
            if part.get(x, y) {
                moved.set(x, y + top, true);
            }
        }
    }
    moved
}

/// An image higher than the tape, or than the space between the `--vmargin` margins, is an
/// error, with `-f` it is cut evenly at the top and bottom, an odd pixel at the bottom (FR-IMG-01,
/// FR-CLI-14, FR-OUT-06).
fn fit_image(
    context: &mut Context<'_>,
    image: Bitmap,
    path: &std::path::Path,
    style: &LabelStyle,
    vmargin: bool,
) -> Result<Bitmap, RenderError> {
    let (height, print_width) = (image.height(), style.print_width);
    if height <= print_width {
        return Ok(image);
    }
    let too_high = ImageTooHigh {
        path: path.to_owned(),
        height,
        space: print_width,
        vmargin,
    };
    if !style.force {
        return Err(RenderError::ImageTooHigh(too_high));
    }
    context.events.push(RenderEvent::ImageClipped(too_high));
    let top = (height - print_width) / 2;
    context.notes.sides = if top > 0 {
        vec![Side::Top, Side::Bottom]
    } else {
        vec![Side::Bottom]
    };
    let mut clipped = Bitmap::new(image.width(), print_width);
    for y in 0..print_width {
        for x in 0..image.width() {
            if image.get(x, y + top) {
                clipped.set(x, y, true);
            }
        }
    }
    Ok(clipped)
}

/// The neighbours of the QR code at `index` (Q-88): the next job on each side that renders
/// something (`-a` does not), except padding, whose space the user chose. With `--invert`
/// padding is black and a neighbour too (FR-OUT-07); `invert` applies before the first job. So is
/// the line of the `frame` around the code if it comes first (FR-OUT-09). Within an overlay these
/// are the neighbours of the whole element, on both sides if there is one, so that the code stays
/// centered (FR-OUT-10).
fn qr_neighbours(jobs: &[Job], index: usize, invert: bool, frame: Option<&Frame>) -> Neighbours {
    let (first, last) = overlay_group(jobs, index);
    let inverted_at = |at: usize| {
        jobs.iter()
            .take(at)
            .rev()
            .find_map(|job| match job {
                Job::Vertical(VerticalSetting::Invert(invert)) => Some(*invert),
                _ => None,
            })
            .unwrap_or(invert)
    };
    let neighbour = |found: Option<(usize, &Job)>| {
        found.is_some_and(|(at, job)| {
            !matches!(job, Job::Pad(_)) || inverted_at(at) || overlay_group(jobs, at) != (at, at)
        })
    };
    let sides = frame.is_some_and(Frame::has_sides);
    let is_frame = |job: &Job| matches!(job, Job::Vertical(VerticalSetting::Frame(_)));
    // the next job, or with a frame its line, which starts at the option or the end of the label
    let next = |found: Option<(usize, &Job)>| match found {
        Some((_, job)) if is_frame(job) => true,
        None => sides,
        job => neighbour(job),
    };
    let relevant = |(_, job): &(usize, &Job)| job.is_visible() || (sides && is_frame(job));
    let before = next(jobs.iter().enumerate().take(first).rev().find(relevant));
    let after = next(jobs.iter().enumerate().skip(last + 1).find(relevant));
    let overlay = first != last;
    Neighbours {
        before: before || (overlay && after),
        after: after || (overlay && before),
    }
}

/// The parts of a label in order, with the frames around them (FR-OUT-01, FR-OUT-09).
#[derive(Default)]
struct Parts {
    print_width: u32,
    overlap: u32,
    images: Vec<Bitmap>,
    /// Whether the ground of each part is black (FR-OUT-07).
    inverted: Vec<bool>,
    /// `--vmargin` of each part, for the preview.
    margins: Vec<Margins>,
    /// What the parts contain, for the preview.
    contents: Contents,
    /// `--vmargin` of the next parts, top and bottom.
    vmargin: (u32, u32),
    /// Finished frames with their first column and their width.
    frames: Vec<(Frame, u32, u32)>,
    /// The frame around the following parts with its first column.
    open: Option<(Frame, u32)>,
}

impl Parts {
    /// Whether the element that starts at `index` is inverted, and the frame around it.
    fn start_element(
        &mut self,
        jobs: &[Job],
        index: usize,
        vertical: &Vertical,
        style: &LabelStyle,
    ) -> Result<(bool, Option<Frame>), RenderError> {
        let Some(job) = jobs.get(index) else {
            return Ok((false, None));
        };
        let single = overlay_group(jobs, index) == (index, index);
        // Not QR codes, which many scanners do not read white on black, nor cut marks (Q-153),
        // unless they are part of an overlay (Q-197 (4)).
        let black_on_white = single && matches!(job, Job::QrCode(_) | Job::Cutmark);
        let invert = vertical.invert && !black_on_white;
        // The cut mark keeps the whole width of the tape (FR-OUT-06).
        self.vmargin = if matches!(job, Job::Cutmark) {
            (0, 0)
        } else {
            style.margins(vertical)
        };
        let frame = self.frame_for(job, vertical, style, invert)?;
        Ok((invert, frame))
    }

    /// A finished element, white on black with `--invert` (FR-OUT-07).
    fn push_element(&mut self, element: Option<Element>) {
        let Some(Element {
            image,
            contents,
            invert,
            ..
        }) = element
        else {
            return;
        };
        self.contents.append(contents, self.width());
        let image = if invert {
            image.inverted(self.print_width + 2 * self.overlap)
        } else {
            image
        };
        self.push(image, invert);
    }

    fn push(&mut self, part: Bitmap, inverted: bool) {
        let (top, bottom) = self.vmargin;
        self.margins.push(Margins {
            width: part.width(),
            top,
            bottom,
        });
        self.images.push(part);
        self.inverted.push(inverted);
    }

    fn width(&self) -> u32 {
        self.images.iter().map(Bitmap::width).sum()
    }

    /// The frame around `job`, opened before it if none is open: one around all jobs up to
    /// `--no-frame`; a flag ends it and has frames of its own (FR-OUT-09). `inverted`: the ground
    /// of the job, which goes on up to the edge of the frame.
    fn frame_for(
        &mut self,
        job: &Job,
        vertical: &Vertical,
        style: &LabelStyle,
        inverted: bool,
    ) -> Result<Option<Frame>, RenderError> {
        let Some(frame_style) = vertical.frame.filter(|_| job.is_visible()) else {
            return Ok(None);
        };
        let flag = vertical.flag && matches!(job, Job::Text(_));
        if flag {
            self.close_frame();
        }
        if let Some((frame, _)) = self.open {
            return Ok(Some(frame));
        }
        let (top, bottom) = style.margins(vertical);
        let space = style.space(top, bottom)?;
        let stroke = vertical.frame_stroke;
        let frame = Frame::new(frame_style, stroke, style.resolution, top, space)?;
        if !flag {
            self.open = Some((frame, self.width()));
            self.push_side(&frame, inverted);
        }
        Ok(Some(frame))
    }

    fn close_frame(&mut self) {
        if let Some((frame, start)) = self.open.take() {
            self.push_side(&frame, self.inverted.last().copied().unwrap_or(false));
            self.frames.push((frame, start, self.width() - start));
        }
    }

    /// The space for the line before or after the content of a frame.
    fn push_side(&mut self, frame: &Frame, inverted: bool) {
        if frame.side() == 0 {
            return;
        }
        let side = Bitmap::new(frame.side(), self.print_width);
        let side = if inverted {
            side.inverted(self.print_width)
        } else {
            side
        };
        self.push(
            side.with_overlap(self.overlap, inverted, inverted),
            inverted,
        );
    }

    /// The joined label; the lines of the frames have the opposite color of the ground.
    fn label(&mut self) -> Option<Bitmap> {
        self.close_frame();
        let mut label = join(&self.images)?;
        for &(frame, start, width) in &self.frames {
            let ground: Vec<bool> = (start..start + width)
                .map(|x| self.ground_is_black(x))
                .collect();
            frame.draw(width, |x, y| {
                let black = ground.get(x as usize).is_none_or(|ground| !ground);
                label.set(start + x, y + self.overlap, black);
            });
        }
        Some(label)
    }

    /// Whether the part at column `x` of the joined label is inverted (FR-OUT-07).
    fn ground_is_black(&self, x: u32) -> bool {
        let mut end = 0;
        self.images
            .iter()
            .zip(&self.inverted)
            .find(|(part, _)| {
                end += part.width();
                x < end
            })
            .is_some_and(|(_, inverted)| *inverted)
    }
}

impl LabelStyle {
    /// A margin other than 0 inside the strip that is not printed is an error, with `-f` a
    /// warning, the same one only once (FR-OUT-06, Q-168).
    fn check_margins(&self, events: &mut Vec<RenderEvent>) -> Result<(), RenderError> {
        let (top, bottom) = self.vertical.vmargin.to_px(self.resolution.across);
        for margin in [top, bottom] {
            if margin == 0 || margin >= self.edge {
                continue;
            }
            let too_small = MarginTooSmall {
                margin,
                edge: self.edge,
                dpi: self.resolution.across,
                full_width_helps: self.full_width_helps,
            };
            if !self.force {
                return Err(RenderError::MarginTooSmall(too_small));
            }
            let event = RenderEvent::MarginIgnored(too_small);
            if !events.contains(&event) {
                events.push(event);
            }
        }
        Ok(())
    }

    /// The part of the `--vmargin` margins inside `print_width` in px, top and bottom: they count
    /// from the edge of the tape (FR-OUT-06, Q-167).
    fn margins(&self, vertical: &Vertical) -> (u32, u32) {
        let (top, bottom) = vertical.vmargin.to_px(self.resolution.across);
        (
            top.saturating_sub(self.edge),
            bottom.saturating_sub(self.edge),
        )
    }

    /// The margins of a job: `--vmargin`, or up to the content of its `frame` if that is more
    /// (FR-OUT-09).
    fn margins_inside(&self, vertical: &Vertical, frame: Option<&Frame>) -> (u32, u32) {
        let (top, bottom) = self.margins(vertical);
        let Some(frame) = frame else {
            return (top, bottom);
        };
        let below = self.print_width.saturating_sub(frame.top + frame.height);
        (
            top.max(frame.top + frame.inset()),
            bottom.max(below + frame.inset()),
        )
    }

    /// The white rows above and below the space between the margins `top` and `bottom`: up to the
    /// edge of the tape, or to the lines of `frame` (FR-QR-01, Q-181).
    fn white_around(&self, (top, bottom): (u32, u32), frame: Option<&Frame>) -> (u32, u32) {
        let Some(frame) = frame else {
            return (
                top.saturating_add(self.edge),
                bottom.saturating_add(self.edge),
            );
        };
        let below = self.print_width.saturating_sub(frame.top + frame.height);
        (
            top.saturating_sub(frame.top + frame.lines()),
            bottom.saturating_sub(below + frame.lines()),
        )
    }

    /// The rows between the margins `top` and `bottom` (FR-OUT-06).
    fn space(&self, top: u32, bottom: u32) -> Result<u32, RenderError> {
        self.print_width
            .checked_sub(top.saturating_add(bottom))
            .filter(|space| *space > 0)
            .ok_or(RenderError::NoRoom {
                top: top + self.edge,
                bottom: bottom + self.edge,
                tape: self.print_width + 2 * self.edge,
            })
    }

    /// The parameters of a text block (FR-TXT-04, FR-TXT-05).
    pub(crate) fn text_style(&self) -> TextStyle<'_> {
        TextStyle {
            print_width: self.print_width,
            resolution: self.resolution,
            align: self.align(),
            vertical: self.vertical,
            measure_extra: &self.measure_extra,
            force: self.force,
            compact: false,
        }
    }
}

fn load_face(
    font: &str,
    fonts: &mut dyn FontProvider,
    events: &mut Vec<RenderEvent>,
) -> Result<Face, RenderError> {
    let spec = FontSpec::parse(font)?;
    if matches!(spec, FontSpec::Name { .. }) && !fonts.lookup_available() {
        events.push(RenderEvent::FontLookupUnavailable);
    }
    let data = fonts.load(&spec)?;
    if let Some(family) = &data.closest_in {
        events.push(RenderEvent::ClosestFont {
            font: font.to_owned(),
            family: family.clone(),
        });
    }
    if let Some(path) = &data.path {
        events.push(RenderEvent::UsingFontFile(path.clone()));
    }
    Face::new(data)
        .map(|face| face.with_name(&display_name(font)))
        .ok_or_else(|| RenderError::Font(FontError::NotFound(font.to_owned())))
}

/// Joins images horizontally; height = highest part, top-aligned (FR-OUT-01).
pub fn join(parts: &[Bitmap]) -> Option<Bitmap> {
    let width: u32 = parts.iter().map(Bitmap::width).sum();
    let height = parts.iter().map(Bitmap::height).max().unwrap_or(0);
    if width == 0 || height == 0 {
        return None;
    }
    let mut label = Bitmap::new(width, height);
    let mut offset = 0;
    for part in parts {
        for y in 0..part.height() {
            for x in 0..part.width() {
                if part.get(x, y) {
                    label.set(offset + x, y, true);
                }
            }
        }
        offset += part.width();
    }
    Some(label)
}

#[cfg(test)]
impl LabelStyle {
    /// The style of a small label in Roboto.
    pub(crate) fn default_for_tests() -> Self {
        Self {
            print_width: 20,
            overlap: 0,
            edge: 0,
            full_width_helps: false,
            resolution: Resolution::square(180),
            font: "Roboto".into(),
            code_font: "Roboto Mono".into(),
            symbol_fonts: SymbolFonts::default(),
            markdown: false,
            latex: false,
            font_size: FontSize::AUTOMATIC,
            text_threshold: None,
            align: None,
            vertical: Vertical::default(),
            measure_extra: String::new(),
            middlemark: false,
            mirror: false,
            qr_ecc: QrEcc::M,
            force: false,
            size_limits: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Length;
    use crate::font::SystemFonts;
    use crate::image::FileImageSource;

    fn style() -> LabelStyle {
        LabelStyle::default_for_tests()
    }

    fn render(jobs: &[Job], style: &LabelStyle) -> Result<Option<Bitmap>, RenderError> {
        let mut fonts = SystemFonts::from_paths(Vec::<std::path::PathBuf>::new());
        render_label(
            jobs,
            style,
            &mut fonts,
            &mut FileImageSource::new(std::io::empty()),
            &mut Vec::new(),
        )
    }

    #[test]
    fn fr_txt_03_event_for_the_closest_font() {
        /// Finds every name only as another name of the family Roboto.
        struct Closest(SystemFonts);
        impl FontProvider for Closest {
            fn load(&mut self, _: &FontSpec) -> Result<crate::font::FontData, FontError> {
                let mut data = self.0.load(&FontSpec::parse("auto")?)?;
                data.closest_in = Some("Roboto".into());
                Ok(data)
            }
            fn lookup_available(&mut self) -> bool {
                true
            }
            fn families(&mut self, _: &dyn Fn(&str) -> bool, _: bool) -> Vec<crate::FontFamily> {
                Vec::new()
            }
            fn names(&mut self) -> Vec<String> {
                Vec::new()
            }
        }
        let mut events = Vec::new();
        load_face(
            "Robot:bold",
            &mut Closest(SystemFonts::default()),
            &mut events,
        )
        .unwrap();
        assert_eq!(
            events,
            [RenderEvent::ClosestFont {
                font: "Robot:bold".into(),
                family: "Roboto".into(),
            }]
        );
    }

    #[test]
    fn fr_out_01_join_in_order() {
        let label = render(
            &[Job::Cutmark, Job::Pad(Length::Px(3)), Job::Cutmark],
            &style(),
        )
        .unwrap()
        .unwrap();
        assert_eq!((label.width(), label.height()), (21, 20));
        assert!(label.get(5, 3) && label.get(17, 3));
    }

    #[test]
    fn fr_out_01_top_aligned_with_higher_part() {
        let mut tall = Bitmap::new(1, 4);
        tall.set(0, 3, true);
        let label = join(&[Bitmap::new(2, 2), tall]).unwrap();
        assert_eq!((label.width(), label.height()), (3, 4));
        assert!(label.get(2, 3));
    }

    #[test]
    fn fr_out_02_nothing_to_render() {
        assert_eq!(render(&[], &style()).unwrap(), None);
    }

    #[test]
    fn fr_mrk_03_middlemark_without_jobs() {
        let label = render(
            &[],
            &LabelStyle {
                middlemark: true,
                ..style()
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(label.width(), 7);
    }

    #[test]
    fn fr_prn_07_marks_and_lengths_keep_their_size() {
        let high = LabelStyle {
            resolution: Resolution::high(180),
            middlemark: true,
            ..style()
        };
        // cut mark 2 × 9, 1 mm at 360 dpi = 14, 3 px stay 3 raster lines, cut mark 2 × 9
        let label = render(
            &[
                Job::Cutmark,
                Job::Pad(Length::mm(1)),
                Job::Pad(Length::Px(3)),
                Job::Cutmark,
            ],
            &high,
        )
        .unwrap()
        .unwrap();
        assert_eq!((label.width(), label.height()), (18 + 14 + 3 + 18, 20));
        assert!(label.get(10, 3) && label.get(11, 3) && !label.get(9, 3));
        // The middle mark without jobs: 1 mm at 360 dpi.
        let mark = render(&[], &high).unwrap().unwrap();
        assert_eq!(mark.width(), 14);
    }

    /// The columns of `jobs` as text: `#` black, `.` white over the whole height, `?` mixed.
    fn columns(jobs: &[Job], style: &LabelStyle) -> String {
        let label = render(jobs, style).unwrap().unwrap();
        assert_eq!(label.height(), style.print_width);
        (0..label.width())
            .map(
                |x| match (0..label.height()).filter(|&y| label.get(x, y)).count() {
                    0 => '.',
                    black if black == label.height() as usize => '#',
                    _ => '?',
                },
            )
            .collect()
    }

    #[test]
    fn fr_mrk_04_repeated_lines_join() {
        let line = || Job::VLine(Length::Px(1));
        let pad = |px| Job::Pad(Length::Px(px));
        assert_eq!(columns(&[pad(2), line(), pad(2)], &style()), "..#..");
        assert_eq!(columns(&[line(), line()], &style()), "##");
        assert_eq!(columns(&[Job::VLine(Length::Px(2))], &style()), "##");
        assert_eq!(columns(&[line(), pad(2), line()], &style()), "#..#");
        // 1 mm: 7 px at 180 dpi
        assert_eq!(columns(&[Job::VLine(Length::mm(1))], &style()), "#######");
    }

    #[test]
    fn fr_mrk_04_high_resolution() {
        let high = LabelStyle {
            resolution: Resolution::high(180),
            ..style()
        };
        // px are raster lines, mm keep their size (Q-152 (3))
        assert_eq!(columns(&[Job::VLine(Length::Px(1))], &high), "#");
        assert_eq!(columns(&[Job::VLine(Length::mm(1))], &high), "#".repeat(14));
    }

    #[test]
    fn fr_mrk_04_between_the_vmargin_margins() {
        let margins = Job::Vertical(crate::VerticalSetting::VMargin(
            crate::Ends::parse("3px:5px").unwrap(),
        ));
        let jobs = [margins, Job::VLine(Length::Px(1))];
        let label = render(&jobs, &style()).unwrap().unwrap();
        let black: Vec<u32> = (0..label.height()).filter(|&y| label.get(0, y)).collect();
        assert_eq!(black, (3..15).collect::<Vec<u32>>());
    }

    #[test]
    fn fr_out_06_from_the_edge_of_the_tape() {
        // Q-167: 4 px outside the print width belong to the margin
        let style = LabelStyle { edge: 4, ..style() };
        let line = |margins: &str| {
            let margins = VerticalSetting::VMargin(crate::Ends::parse(margins).unwrap());
            let jobs = [Job::Vertical(margins), Job::VLine(Length::Px(1))];
            render(&jobs, &style).unwrap().map(|label| {
                let black = (0..label.height()).filter(|&y| label.get(0, y));
                black.collect::<Vec<u32>>()
            })
        };
        for (margins, from, to) in [
            ("0", 0, 20),
            ("4px", 0, 20),
            ("5px:4px", 1, 20),
            ("0:9px", 0, 15),
        ] {
            assert_eq!(line(margins), Some((from..to).collect()), "{margins}");
        }
        let jobs = [
            Job::Vertical(VerticalSetting::VMargin(
                crate::Ends::parse("24px:0").unwrap(),
            )),
            Job::VLine(Length::Px(1)),
        ];
        assert_eq!(
            render(&jobs, &style).unwrap_err().to_string(),
            "--vmargin of 24 px and 4 px leaves no dot on a tape of 28 px"
        );
    }

    const INVERT: Job = Job::Vertical(VerticalSetting::Invert(true));
    const NO_INVERT: Job = Job::Vertical(VerticalSetting::Invert(false));

    #[test]
    fn fr_out_07_black_space_and_white_line() {
        let line = Job::VLine(Length::Px(1));
        let pad = Job::Pad(Length::Px(2));
        let jobs = [
            pad.clone(),
            INVERT,
            pad.clone(),
            line.clone(),
            pad.clone(),
            NO_INVERT,
            pad,
            line,
        ];
        assert_eq!(columns(&jobs, &style()), "..##.##..#");
        // the configuration key `invert`
        let inverted = LabelStyle {
            vertical: Vertical {
                invert: true,
                ..Vertical::default()
            },
            ..style()
        };
        assert_eq!(columns(&[Job::Pad(Length::Px(3))], &inverted), "###");
    }

    #[test]
    fn fr_out_07_vmargin_is_black() {
        let margins = Job::Vertical(VerticalSetting::VMargin(crate::Ends::both(Length::Px(3))));
        let jobs = [INVERT, margins, Job::VLine(Length::Px(1))];
        let label = render(&jobs, &style()).unwrap().unwrap();
        let black: Vec<u32> = (0..label.height()).filter(|&y| label.get(0, y)).collect();
        assert_eq!(black, [0, 1, 2, 17, 18, 19]);
    }

    #[test]
    fn fr_out_07_cut_mark_not_inverted() {
        let mark = render(&[Job::Cutmark], &style()).unwrap();
        assert_eq!(render(&[INVERT, Job::Cutmark], &style()).unwrap(), mark);
    }

    #[test]
    fn fr_out_07_middle_mark_in_the_opposite_color() {
        let style = LabelStyle {
            middlemark: true,
            ..style()
        };
        let pad = |px| Job::Pad(Length::Px(px));
        // middle at x = 10, in the inverted part
        let label = render(&[pad(8), INVERT, pad(12)], &style).unwrap().unwrap();
        assert!(!label.get(10, 3) && label.get(10, 0) && label.get(9, 3));
        // in the normal part
        let label = render(&[pad(12), INVERT, pad(8)], &style).unwrap().unwrap();
        assert!(label.get(10, 3) && !label.get(10, 0));
    }

    #[test]
    fn fr_out_07_qr_code_keeps_its_colors_and_quiet_zone() {
        let code = || Job::QrCode("x".into());
        let pad = || Job::Pad(Length::Px(5));
        let style = LabelStyle {
            print_width: 76,
            ..style()
        };
        assert_eq!(
            render(&[INVERT, code()], &style).unwrap(),
            render(&[code()], &style).unwrap()
        );
        // black padding is a neighbour, white padding is not (Q-88)
        let neighbours = |jobs: &[Job], index| {
            let found = qr_neighbours(jobs, index, false, None);
            (found.before, found.after)
        };
        assert_eq!(neighbours(&[INVERT, pad(), code(), pad()], 2), (true, true));
        assert_eq!(
            neighbours(&[INVERT, pad(), NO_INVERT, code(), pad()], 3),
            (true, false)
        );
        assert!(qr_neighbours(&[pad(), code()], 1, true, None).before);
    }

    #[test]
    fn fr_out_08_overlap() {
        let pad = || Job::Pad(Length::Px(2));
        let line = || Job::VLine(Length::Px(1));
        let vmargin = |ends| Job::Vertical(VerticalSetting::VMargin(ends));
        let jobs = [
            pad(),
            line(),
            Job::Cutmark,
            INVERT,
            pad(),
            line(),
            NO_INVERT,
            vmargin(crate::Ends::parse("0:3px").unwrap()),
            line(),
        ];
        let normal = LabelStyle {
            middlemark: true,
            ..style()
        };
        let wide = LabelStyle {
            overlap: 4,
            ..normal.clone()
        };
        let tape = render(&jobs, &normal).unwrap().unwrap();
        let label = render(&jobs, &wide).unwrap().unwrap();
        assert_eq!((tape.height(), label.height()), (20, 28));
        // on the tape nothing changes
        assert_eq!(label.without_overlap(4), tape);
        // beyond it only the lines and the black ground go on: pad 2, line, cut mark 9, black 2,
        // white line, line with a margin at the bottom
        let row = |y| -> String {
            let black = |x| if label.get(x, y) { '#' } else { '.' };
            (0..label.width()).map(black).collect()
        };
        for y in [0, 3] {
            assert_eq!(row(y), "..#.........##.#");
        }
        for y in [24, 27] {
            assert_eq!(row(y), "..#.........##..");
        }
        // the middle mark alone
        let mark = render(&[], &wide).unwrap().unwrap();
        assert_eq!(
            mark.without_overlap(4),
            render(&[], &normal).unwrap().unwrap()
        );
    }

    #[test]
    fn fr_out_04_mirror_after_the_middle_mark() {
        let jobs = [Job::Cutmark, Job::Pad(Length::Px(3))];
        let marked = LabelStyle {
            middlemark: true,
            ..style()
        };
        let normal = render(&jobs, &marked).unwrap().unwrap();
        let mirrored = render(
            &jobs,
            &LabelStyle {
                mirror: true,
                ..marked
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(mirrored, normal.mirror_along());
        assert_ne!(mirrored, normal);
        // cut mark at x = 5 of 12 columns → x = 6 (row 9: no middle mark there)
        assert!(mirrored.get(6, 9) && !mirrored.get(5, 9));
        assert_eq!(mirrored.mirror_along(), normal);
    }

    #[test]
    fn fr_txt_03_fonts_only_loaded_for_text() {
        // no fonts available, but no text job either
        assert!(render(&[Job::Pad(Length::Px(5))], &style()).is_ok());
        let error = render(&[Job::Text(vec!["x".into()].into())], &style()).unwrap_err();
        assert_eq!(error.to_string(), "font 'Roboto' not found");
    }

    #[test]
    fn fr_img_03_missing_image() {
        let jobs = [Job::Image {
            path: "/no/such.png".into(),
            scaled: false,
        }];
        assert_eq!(
            render(&jobs, &style()).unwrap_err().to_string(),
            "failed to load image file"
        );
    }

    mod golden {
        use super::*;
        use crate::Length;
        use crate::image::ImageSource;
        use crate::testing::assert_golden;

        /// Serves one in-memory PNG for every path.
        struct OneImage(Vec<u8>);

        impl ImageSource for OneImage {
            fn read(&mut self, _path: &std::path::Path) -> std::io::Result<Vec<u8>> {
                Ok(self.0.clone())
            }
        }

        /// A 40x100 test image: black frame, grey diagonal, transparent corner.
        fn test_png() -> Vec<u8> {
            let image = ::image::RgbaImage::from_fn(40, 100, |x, y| {
                if x == 0 || y == 0 || x == 39 || y == 99 {
                    ::image::Rgba([0, 0, 0, 255])
                } else if x * 5 / 2 == y {
                    ::image::Rgba([100, 100, 100, 255])
                } else if x > 30 && y > 90 {
                    ::image::Rgba([0, 0, 0, 0])
                } else {
                    ::image::Rgba([255, 255, 255, 255])
                }
            });
            let mut bytes = Vec::new();
            image
                .write_to(
                    &mut std::io::Cursor::new(&mut bytes),
                    ::image::ImageFormat::Png,
                )
                .unwrap();
            bytes
        }

        /// A 60x60 test image for Markdown: thick frame and a filled square, so that it survives
        /// scaling down to a line height.
        fn markdown_png() -> Vec<u8> {
            let image = ::image::RgbaImage::from_fn(60, 60, |x, y| {
                let frame = x < 8 || y < 8 || x >= 52 || y >= 52;
                let square = (20..40).contains(&x) && (20..40).contains(&y);
                if frame || square {
                    ::image::Rgba([0, 0, 0, 255])
                } else {
                    ::image::Rgba([255, 255, 255, 255])
                }
            });
            let mut bytes = Vec::new();
            image
                .write_to(
                    &mut std::io::Cursor::new(&mut bytes),
                    ::image::ImageFormat::Png,
                )
                .unwrap();
            bytes
        }

        fn label(jobs: &[Job], style: &LabelStyle) -> Bitmap {
            label_with(jobs, style, test_png())
        }

        fn label_with(jobs: &[Job], style: &LabelStyle, png: Vec<u8>) -> Bitmap {
            let mut fonts = SystemFonts::from_paths([concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fonts"
            )]);
            render_label(jobs, style, &mut fonts, &mut OneImage(png), &mut Vec::new())
                .unwrap()
                .unwrap()
        }

        fn tape_12mm() -> LabelStyle {
            LabelStyle {
                print_width: 76,
                ..style()
            }
        }

        fn text(lines: &[&str]) -> Job {
            Job::Text(lines.iter().map(|line| (*line).to_owned()).collect())
        }

        #[test]
        fn fr_txt_05_one_to_four_lines() {
            let cases: [&[&str]; 4] = [
                &["Hallo"],
                &["Hallo", "Welt"],
                &["Ag", "Bx", "Cy"],
                &["1", "2", "3", "4"],
            ];
            for lines in cases {
                let name = format!("fr-txt-05-{}-lines", lines.len());
                assert_golden(&name, &label(&[text(lines)], &tape_12mm()));
            }
        }

        #[test]
        fn fr_txt_05_alignment() {
            for (align, name) in [(Align::Center, "center"), (Align::Right, "right")] {
                let style = LabelStyle {
                    align: Some(align),
                    ..tape_12mm()
                };
                assert_golden(
                    &format!("fr-txt-05-align-{name}"),
                    &label(&[text(&["Hallo Welt", "x"])], &style),
                );
            }
        }

        #[test]
        fn fr_txt_04_fixed_size_and_style() {
            let style = LabelStyle {
                font: "Roboto:bold:italic".into(),
                font_size: FontSize::points(20),
                ..tape_12mm()
            };
            assert_golden(
                "fr-txt-04-fixed-bold-italic",
                &label(&[text(&["Fix"])], &style),
            );
        }

        #[test]
        fn fr_txt_06_text_threshold() {
            // FR-TXT-06: the default of libgd (44 %) and a heavier 20 %.
            let jobs = [text(&["Hallo", "Welt"])];
            assert_golden("fr-txt-06-threshold-44", &label(&jobs, &tape_12mm()));
            let heavy = LabelStyle {
                text_threshold: Some(20),
                ..tape_12mm()
            };
            assert_golden("fr-txt-06-threshold-20", &label(&jobs, &heavy));
        }

        fn high(style: LabelStyle) -> LabelStyle {
            LabelStyle {
                resolution: Resolution::high(180),
                ..style
            }
        }

        #[test]
        fn fr_prn_07_text_twice_as_many_raster_lines() {
            let jobs = [text(&["Hallo", "Welt"])];
            let normal = label(&jobs, &tape_12mm());
            let high = label(&jobs, &high(tape_12mm()));
            // Same font size and height; along the tape twice the raster lines (±1 per edge).
            assert_eq!(high.height(), normal.height());
            assert!(
                high.width().abs_diff(2 * normal.width()) <= 2,
                "{} vs {}",
                high.width(),
                normal.width()
            );
            assert_golden("fr-prn-07-text", &high);
        }

        #[test]
        fn fr_prn_07_image_qr_markdown() {
            let image = Job::Image {
                path: "x.png".into(),
                scaled: true,
            };
            let normal = label(std::slice::from_ref(&image), &tape_12mm());
            let stretched = label(&[image], &high(tape_12mm()));
            assert_eq!(stretched, normal.stretch_along(2));
            assert_golden(
                "fr-prn-07-markdown",
                &label_with(
                    &[
                        text(&["**fett** ![a](x.png)", "`code`"]),
                        Job::QrCode("pt-print".into()),
                    ],
                    &high(markdown()),
                    markdown_png(),
                ),
            );
        }

        #[test]
        fn fr_img_01_unscaled_and_scaled() {
            let image = |scaled| Job::Image {
                path: "x.png".into(),
                scaled,
            };
            // the test image is 100 px high: an error without `-f`, clipped with it (M11.4)
            let mut fonts = SystemFonts::from_paths(Vec::<std::path::PathBuf>::new());
            let error = render_label(
                &[image(false)],
                &tape_12mm(),
                &mut fonts,
                &mut OneImage(test_png()),
                &mut Vec::new(),
            )
            .unwrap_err();
            assert_eq!(
                error.to_string(),
                "image 'x.png' is higher than the tape: 100 px, tape 76 px"
            );
            let forced = LabelStyle {
                force: true,
                ..tape_12mm()
            };
            let mut events = Vec::new();
            let clipped = render_label(
                &[image(false)],
                &forced,
                &mut fonts,
                &mut OneImage(test_png()),
                &mut events,
            )
            .unwrap()
            .unwrap();
            assert_eq!(
                events,
                [RenderEvent::ImageClipped(ImageTooHigh {
                    path: "x.png".into(),
                    height: 100,
                    space: 76,
                    vmargin: false,
                })]
            );
            // 24 px cut, 12 at the top and 12 at the bottom
            assert_golden("fr-cli-14-image-clipped", &clipped);
            assert_golden("fr-img-02-scaled", &label(&[image(true)], &tape_12mm()));
        }

        fn markdown() -> LabelStyle {
            LabelStyle {
                markdown: true,
                ..tape_12mm()
            }
        }

        #[test]
        fn fr_md_06_styles() {
            assert_golden(
                "fr-md-06-styles",
                &label(
                    &[text(&[
                        "**fett** *kursiv* ***beides***",
                        "++unter++ ~~durch~~ x",
                    ])],
                    &markdown(),
                ),
            );
        }

        #[test]
        fn fr_md_06_alignment() {
            let style = LabelStyle {
                align: Some(Align::Right),
                ..markdown()
            };
            assert_golden(
                "fr-md-06-align-right",
                &label(&[text(&["**Hallo** Welt", "_x_"])], &style),
            );
        }

        #[test]
        fn fr_md_04_rules() {
            assert_golden(
                "fr-md-04-rules",
                &label(
                    &[text(&["oben", "---", "mitte", "***", "unten"])],
                    &markdown(),
                ),
            );
        }

        #[test]
        fn fr_md_05_images() {
            assert_golden(
                "fr-md-05-image-in-text",
                &label_with(
                    &[text(&["Logo ![a](x.png) Text"])],
                    &markdown(),
                    markdown_png(),
                ),
            );
            assert_golden(
                "fr-md-05-images-only",
                &label_with(
                    &[text(&["![a](x.png)", "![b](x.png) ![c](x.png)"])],
                    &markdown(),
                    markdown_png(),
                ),
            );
        }

        #[test]
        fn fr_md_07_code() {
            assert_golden(
                "fr-md-07-code",
                &label(
                    &[text(&["Wert `x = 1`", "**fett `code`** ++`u`++"])],
                    &markdown(),
                ),
            );
        }

        #[test]
        fn fr_md_01_block_syntax_as_text() {
            assert_golden(
                "fr-md-01-block-syntax",
                &label(&[text(&["# 1. > x", "1. Lager"])], &markdown()),
            );
        }

        #[test]
        fn fr_mrk_compose_with_middlemark() {
            let jobs = [
                Job::Cutmark,
                text(&["Mid"]),
                Job::Pad(Length::Px(10)),
                Job::Cutmark,
            ];
            let style = LabelStyle {
                middlemark: true,
                ..tape_12mm()
            };
            assert_golden("fr-mrk-03-compose-middlemark", &label(&jobs, &style));
        }

        #[test]
        fn fr_qr_01_compose_with_text() {
            let jobs = [
                Job::QrCode("https://example.ch".into()),
                text(&["example.ch"]),
            ];
            assert_golden("fr-qr-01-with-text", &label(&jobs, &tape_12mm()));
        }

        fn latex() -> LabelStyle {
            LabelStyle {
                latex: true,
                ..tape_12mm()
            }
        }

        #[test]
        fn fr_tex_03_golden() {
            let markdown = LabelStyle {
                markdown: true,
                ..latex()
            };
            for (name, line, style) in [
                (
                    "fr-tex-03-line",
                    &[r"Wert $R_{ges} = 10\,\mathrm{k}\Omega \pm 5\,\%$"][..],
                    latex(),
                ),
                (
                    "fr-tex-03-two-lines",
                    &["Summe", r"$\sum_{i=1}^{n} x_i \neq \nu$ \$"],
                    latex(),
                ),
                (
                    "fr-tex-03-markdown",
                    &[r"**a** ++$\frac{1}{2}$++ ~~$\sqrt{x^2}$~~ `$x$`"],
                    markdown,
                ),
                (
                    "fr-tex-02-scope",
                    &[
                        r"$\left(\int_0^1 \prod_i x\right) \to \infty \approx \vec{B}$",
                        r"$\begin{pmatrix}a&b\\c&d\end{pmatrix} \mathrm{H_2SO_4}\ \mathbf{F} \leq 5\,\mathrm{µm}$",
                    ],
                    latex(),
                ),
            ] {
                assert_golden(name, &label(&[text(line)], &style));
            }
        }

        /// FR-TEX-01: a block without formulas does not change with `--latex`.
        #[test]
        fn fr_tex_01_without_formula_as_before() {
            for lines in [&["5 $ and 6 $"][..], &["a", "b"], &[" x "]] {
                let jobs = [text(lines)];
                assert_eq!(label(&jobs, &latex()), label(&jobs, &tape_12mm()));
            }
            // `\$` is the character `$`
            assert_eq!(
                label(&[text(&[r"5 \$"])], &latex()),
                label(&[text(&["5 $"])], &tape_12mm())
            );
        }

        /// FR-TEX-03: a high formula reduces the size of the whole block; a given size stays and
        /// is an error if the formula does not fit.
        #[test]
        fn fr_tex_03_font_size() {
            let size = |lines: &[&str]| {
                let mut events = Vec::new();
                render_label(
                    &[text(lines)],
                    &latex(),
                    &mut SystemFonts::from_paths([concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/../../tests/fonts"
                    )]),
                    &mut FileImageSource::new(std::io::empty()),
                    &mut events,
                )
                .unwrap();
                format!("{events:?}")
            };
            assert_ne!(size(&["a"]), size(&[r"a $\frac{\frac{a}{b}}{c}$"]));
            let fixed = LabelStyle {
                font_size: FontSize::points(25),
                ..latex()
            };
            let jobs = [text(&[r"$\frac{\frac{a}{b}}{\frac{c}{d}}$"])];
            let mut fonts = SystemFonts::from_paths([concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fonts"
            )]);
            let mut images = FileImageSource::new(std::io::empty());
            let result = render_label(&jobs, &fixed, &mut fonts, &mut images, &mut Vec::new());
            assert!(matches!(result, Err(RenderError::Text(_))), "{result:?}");
        }

        #[test]
        fn q_88_two_codes_cutmark_and_pad() {
            let jobs = [
                Job::QrCode("1".into()),
                Job::QrCode("2".into()),
                Job::Cutmark,
                Job::Pad(Length::Px(10)),
                Job::QrCode("3".into()),
            ];
            assert_golden("q-88-neighbours", &label(&jobs, &tape_12mm()));
        }

        #[test]
        fn q_88_neighbours() {
            let jobs = [
                Job::QrCode("1".into()),
                Job::Pad(Length::Px(5)),
                Job::QrCode("2".into()),
                Job::Cutmark,
            ];
            let n = |before, after| Neighbours { before, after };
            assert_eq!(qr_neighbours(&jobs, 0, false, None), n(false, false));
            assert_eq!(qr_neighbours(&jobs, 2, false, None), n(false, true));
            assert_eq!(
                qr_neighbours(&[Job::Cutmark, Job::QrCode("x".into())], 1, false, None),
                n(true, false)
            );
            let aligned = [
                Job::QrCode("x".into()),
                Job::Align(Align::Center),
                Job::Text(vec!["y".into()].into()),
                Job::Align(Align::Right),
            ];
            assert_eq!(qr_neighbours(&aligned, 0, false, None), n(false, true));
            assert_eq!(
                qr_neighbours(
                    &[Job::Align(Align::Right), Job::QrCode("x".into())],
                    1,
                    false,
                    None
                ),
                n(false, false)
            );
        }

        #[test]
        fn q_91_alignment_per_block() {
            // Two blocks, the first left (style), the second right: like two labels joined.
            let style = tape_12mm();
            let jobs = [
                text(&["Lang", "x"]),
                Job::Align(Align::Right),
                text(&["Lang", "x"]),
            ];
            let left = label(&[text(&["Lang", "x"])], &style);
            let right = label(
                &[text(&["Lang", "x"])],
                &LabelStyle {
                    align: Some(Align::Right),
                    ..style.clone()
                },
            );
            assert_ne!(left, right);
            assert_eq!(label(&jobs, &style), join(&[left, right]).unwrap());
            // Markdown follows -a too.
            let md = LabelStyle {
                markdown: true,
                ..style.clone()
            };
            let md_right = label(
                &[text(&["**Lang**", "x"])],
                &LabelStyle {
                    align: Some(Align::Right),
                    ..md.clone()
                },
            );
            assert_eq!(
                label(&[Job::Align(Align::Right), text(&["**Lang**", "x"])], &md),
                md_right
            );
            // An -a without a following text block changes nothing.
            assert_eq!(
                label(&[text(&["a"]), Job::Align(Align::Center)], &style),
                label(&[text(&["a"])], &style)
            );
        }

        fn vertical_style(setting: &[VerticalSetting], markdown: bool) -> LabelStyle {
            let mut vertical = Vertical::default();
            for setting in setting {
                vertical.apply(*setting);
            }
            LabelStyle {
                markdown,
                vertical,
                ..tape_12mm()
            }
        }

        #[test]
        fn q_212_fonts_of_blocks() {
            let mono = || Job::Font(FontSetting::Font("Roboto Mono".into()));
            let size = |points| Job::Font(FontSetting::Size(FontSize::points(points)));
            let styled = |font: &str, font_size| LabelStyle {
                font: font.into(),
                font_size,
                ..tape_12mm()
            };
            let auto = FontSize::AUTOMATIC;
            let one = |line: &str, font: &str, font_size| {
                label(&[text(&[line])], &styled(font, font_size))
            };
            let side_by_side = |parts: &[Bitmap]| crate::join(parts).unwrap();
            // --font and --font-size apply to the following text blocks up to the next one
            let jobs = [
                text(&["A1"]),
                mono(),
                text(&["B2"]),
                size(9),
                text(&["C3"]),
                Job::Font(FontSetting::Font("Roboto".into())),
                size(0),
                text(&["D4"]),
            ];
            let parts = [
                one("A1", "Roboto", auto),
                one("B2", "Roboto Mono", auto),
                one("C3", "Roboto Mono", FontSize::points(9)),
                one("D4", "Roboto", auto),
            ];
            assert_eq!(label(&jobs, &tape_12mm()), side_by_side(&parts));
            // --code-font, with -m
            let markdown = LabelStyle {
                markdown: true,
                ..tape_12mm()
            };
            let code = Job::Font(FontSetting::CodeFont("Roboto".into()));
            let plain = label(&[text(&["`x1`"])], &markdown);
            let jobs = [text(&["`x1`"]), code, text(&["`x1`"])];
            let both = label(&jobs, &markdown);
            assert_ne!(both, side_by_side(&[plain.clone(), plain]));
            // a character missing in the fonts for formulas comes from the font of its block
            let latex = LabelStyle {
                latex: true,
                ..tape_12mm()
            };
            let formula = || text(&["$²$"]);
            let twice = label(&[formula(), mono(), formula()], &latex);
            let same = label(&[formula(), formula()], &latex);
            assert_ne!(twice, same);
        }

        /// A block of lines, each with the size that applies from it on.
        fn sized(lines: &[(&str, u32)]) -> Job {
            let size = |&(_, size): &(&str, u32)| FontSetting::Size(FontSize::points(size));
            Job::Text(crate::TextBlock {
                lines: lines.iter().map(|(line, _)| (*line).to_owned()).collect(),
                fonts: lines.iter().map(size).enumerate().collect(),
            })
        }

        #[test]
        fn q_214_golden_fonts_of_lines() {
            use crate::vertical::LineDistribution;
            let wide = LabelStyle {
                print_width: 128,
                ..tape_12mm()
            };
            let title = || sized(&[("Title", 0), ("Subtitle", 8)]);
            let with = |settings: &[VerticalSetting], job: Job| {
                let settings = settings.iter().copied().map(Job::Vertical);
                label(&settings.chain([job]).collect::<Vec<_>>(), &wide)
            };
            assert_golden("q-214-title", &with(&[], title()));
            let stack = VerticalSetting::Distribution(LineDistribution::Stack);
            assert_golden("q-214-stack", &with(&[stack], title()));
            let length = VerticalSetting::MaxLen(Some(Length::Px(200)));
            let long = sized(&[
                ("A long title here", 0),
                ("and a small subtitle below it", 8),
            ]);
            assert_golden(
                "q-214-wrap",
                &with(&[length, VerticalSetting::Wrap(true)], long),
            );
            assert_golden(
                "q-214-rotate",
                &with(&[VerticalSetting::Rotate(true)], title()),
            );
            assert_golden(
                "q-214-vertical",
                &with(
                    &[VerticalSetting::Upright(true)],
                    sized(&[("ABC", 0), ("DEF", 8)]),
                ),
            );
            let markdown = LabelStyle {
                markdown: true,
                ..wide.clone()
            };
            let block = Job::Text(crate::TextBlock {
                lines: ["**Title**", "---", "small `code`"]
                    .map(str::to_owned)
                    .to_vec(),
                fonts: vec![(2, FontSetting::Size(FontSize::points(8)))],
            });
            assert_golden("q-214-markdown", &label(&[block], &markdown));
        }

        #[test]
        fn fr_txt_03_invisible_characters_and_accents() {
            // Q-210: left out if no font has them; an accent joins its letter
            let mono = LabelStyle {
                font: "Roboto Mono".into(),
                ..tape_12mm()
            };
            for style in [tape_12mm(), mono] {
                for (given, same) in [
                    ("⚠\u{fe0f}a", "⚠a"),
                    ("a\u{2060}b", "ab"),
                    ("a\u{308}b", "äb"),
                ] {
                    let (given, same) = (text(&[given]), text(&[same]));
                    assert_eq!(label(&[given], &style), label(&[same], &style));
                }
            }
        }

        #[test]
        fn fr_txt_03_emoji_and_roboto_for_roboto_mono() {
            // Q-215, Q-216, Q-217
            assert_golden(
                "q-215-emoji",
                &label(
                    &[text(&[
                        "Akku 🔋 🔌 💡 ✅",
                        "👨\u{200d}👩\u{200d}👧 🇨🇭 👍🏽 🔧",
                    ])],
                    &tape_12mm(),
                ),
            );
            let mono = LabelStyle {
                font: "Roboto Mono:bold".into(),
                ..tape_12mm()
            };
            assert_golden("q-217-roboto-mono", &label(&[text(&["CO₂ 20 ℃ ⅓"])], &mono));
        }

        #[test]
        fn fr_plt_03_symbols() {
            // Q-213: characters the font lacks come from the embedded Noto fonts
            assert_golden(
                "q-213-symbols",
                &label(&[text(&["A → B ⇄ C", "✓ ⚠ ⚙ 🔒"])], &tape_12mm()),
            );
            // the same with every font, also with -m, --vertical and in formulas
            let mono = LabelStyle {
                font: "Roboto Mono".into(),
                font_size: FontSize::points(12),
                ..tape_12mm()
            };
            let roboto = LabelStyle {
                font: "Roboto".into(),
                ..mono.clone()
            };
            let symbols = || text(&["✓⚠"]);
            assert_eq!(label(&[symbols()], &mono), label(&[symbols()], &roboto));
            for (markdown, latex, upright, line) in [
                (true, false, false, "**→** `✓`"),
                (false, true, false, r"$\text{⚙}$ →"),
                (false, false, true, "A→"),
            ] {
                let style = LabelStyle {
                    markdown,
                    latex,
                    ..roboto.clone()
                };
                let upright = Job::Vertical(VerticalSetting::Upright(upright));
                label(&[upright, text(&[line])], &style);
            }
        }

        #[test]
        fn q_214_equal_fonts_print_as_one() {
            // a setting that changes nothing gives the same pixels
            let wide = LabelStyle {
                print_width: 128,
                ..tape_12mm()
            };
            for markdown in [false, true] {
                let style = LabelStyle {
                    markdown,
                    ..wide.clone()
                };
                let fixed = LabelStyle {
                    font_size: FontSize::points(12),
                    ..style.clone()
                };
                let plain = [text(&["Title", "Subtitle"])];
                let auto = sized(&[("Title", 0), ("Subtitle", 0)]);
                assert_eq!(label(&[auto], &style), label(&plain, &style));
                let twelve = sized(&[("Title", 12), ("Subtitle", 12)]);
                assert_eq!(label(&[twelve], &style), label(&plain, &fixed));
            }
        }

        #[test]
        fn q_214_fixed_lines_keep_their_size() {
            // the small line leaves more room for the others
            let wide = LabelStyle {
                print_width: 128,
                ..tape_12mm()
            };
            let sizes = |job: Job| {
                let mut events = Vec::new();
                let mut fonts = SystemFonts::from_paths([concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../tests/fonts"
                )]);
                let mut images = FileImageSource::new(std::io::empty());
                render_label(&[job], &wide, &mut fonts, &mut images, &mut events).unwrap();
                let size = |event: &RenderEvent| match event {
                    RenderEvent::Text(TextEvent::ChoosingFontSize(size)) => Some((true, *size)),
                    RenderEvent::Text(TextEvent::SettingFontSize(size)) => Some((false, *size)),
                    _ => None,
                };
                events.iter().filter_map(size).collect::<Vec<_>>()
            };
            let both = sizes(text(&["Title", "Subtitle"]));
            let mixed = sizes(sized(&[("Title", 0), ("Subtitle", 8)]));
            assert_eq!(mixed.len(), 2);
            assert_eq!(mixed[1], (false, FontSize::points(8)));
            assert!(mixed[0].0 && mixed[0].1 > both[0].1, "{mixed:?} {both:?}");
        }

        #[test]
        fn fr_txt_06_ligatures_of_blocks() {
            // Q-202: --ligatures all for plain, wrapped, rotated and Markdown texts, also in
            // inline code, but not with --vertical
            use crate::Ligatures;
            let all = VerticalSetting::Ligatures(Ligatures::All);
            let differs = |lines: &[&str], settings: &[VerticalSetting], markdown: bool| {
                let code_font = |settings: &[VerticalSetting]| LabelStyle {
                    code_font: "Roboto".into(),
                    ..vertical_style(settings, markdown)
                };
                let with = [settings, &[all]].concat();
                label(&[text(lines)], &code_font(settings))
                    != label(&[text(lines)], &code_font(&with))
            };
            let max = VerticalSetting::MaxLen(Some(crate::Length::mm(30)));
            assert!(differs(&["Stoff"], &[], false));
            assert!(!differs(&["Stab"], &[], false));
            assert!(differs(
                &["Stoff Stoff"],
                &[VerticalSetting::Wrap(true), max],
                false
            ));
            assert!(differs(&["Stoff"], &[VerticalSetting::Rotate(true)], false));
            assert!(differs(&["**Stoff**"], &[], true));
            assert!(differs(&["`Stoff`"], &[], true));
            assert!(!differs(&["f**f**"], &[], true));
            assert!(!differs(
                &["Stoff"],
                &[VerticalSetting::Upright(true)],
                false
            ));
        }

        #[test]
        fn fr_txt_07_distributions() {
            use crate::vertical::{LineDistribution as D, VAlign as V};
            let lines = text(&["Hxg", "Abc"]);
            for (name, settings) in [
                ("evenly", vec![VerticalSetting::Distribution(D::Evenly)]),
                ("between", vec![VerticalSetting::Distribution(D::Between)]),
                ("stack", vec![VerticalSetting::Distribution(D::Stack)]),
                (
                    "stack-top",
                    vec![
                        VerticalSetting::Distribution(D::Stack),
                        VerticalSetting::VAlign(V::Top),
                    ],
                ),
                (
                    "stack-bottom-spacing",
                    vec![
                        VerticalSetting::Distribution(D::Stack),
                        VerticalSetting::VAlign(V::Bottom),
                        VerticalSetting::Spacing(crate::LineSpacing::parse("0.9")),
                    ],
                ),
                (
                    "around-gap",
                    vec![VerticalSetting::Gap(Some(crate::Length::Px(6)))],
                ),
            ] {
                assert_golden(
                    &format!("fr-txt-07-{name}"),
                    &label(
                        std::slice::from_ref(&lines),
                        &vertical_style(&settings, false),
                    ),
                );
            }
        }

        #[test]
        fn fr_txt_07_markdown() {
            use crate::vertical::LineDistribution as D;
            // the rule lies in the middle between the lines
            assert_golden(
                "fr-txt-07-markdown-between",
                &label(
                    &[text(&["**oben**", "---", "unten"])],
                    &vertical_style(&[VerticalSetting::Distribution(D::Between)], true),
                ),
            );
            assert_golden(
                "fr-txt-07-markdown-stack-image",
                &label_with(
                    &[text(&["![a](x.png) Logo", "---", "zwei"])],
                    &vertical_style(&[VerticalSetting::Distribution(D::Stack)], true),
                    markdown_png(),
                ),
            );
        }

        #[test]
        fn fr_txt_07_defaults_are_fr_txt_05() {
            // C-compatible without the options; `--line-distribution around` is the default
            let lines = [text(&["Ag", "Bx", "Cy"])];
            assert_eq!(
                label(
                    &lines,
                    &vertical_style(
                        &[VerticalSetting::Distribution(
                            crate::vertical::LineDistribution::Around
                        )],
                        false
                    )
                ),
                label(&lines, &tape_12mm())
            );
        }

        #[test]
        fn fr_txt_07_settings_per_block() {
            use crate::vertical::{LineDistribution as D, VAlign as V};
            let style = tape_12mm();
            let stack = VerticalSetting::Distribution(D::Stack);
            let top = VerticalSetting::VAlign(V::Top);
            let jobs = [
                text(&["a", "b"]),
                Job::Vertical(stack),
                text(&["a", "b"]),
                Job::Vertical(top),
                text(&["a", "b"]),
            ];
            let parts = [
                label(&[text(&["a", "b"])], &style),
                label(&[text(&["a", "b"])], &vertical_style(&[stack], false)),
                label(&[text(&["a", "b"])], &vertical_style(&[stack, top], false)),
            ];
            assert_eq!(label(&jobs, &style), join(&parts).unwrap());
        }

        #[test]
        fn fr_txt_07_vbox() {
            use crate::vertical::{LineDistribution as D, VBox};
            for (name, vbox) in [
                ("measure", VBox::Measure),
                ("font", VBox::Font),
                ("cap", VBox::Cap),
            ] {
                let style = vertical_style(&[VerticalSetting::VBox(vbox)], false);
                assert_golden(
                    &format!("fr-txt-07-vbox-{name}"),
                    &label(&[text(&["HHH"]), text(&["Hxg", "Abc"])], &style),
                );
            }
            assert_golden(
                "fr-txt-07-vbox-cap-markdown",
                &label(
                    &[text(&["**Hg**", "---", "Äb"])],
                    &vertical_style(&[VerticalSetting::VBox(VBox::Cap)], true),
                ),
            );
            assert_golden(
                "fr-txt-07-vbox-measure-stack",
                &label(
                    &[text(&["Hxg", "Abc"])],
                    &vertical_style(
                        &[
                            VerticalSetting::VBox(VBox::Measure),
                            VerticalSetting::Distribution(D::Stack),
                        ],
                        false,
                    ),
                ),
            );
        }

        /// The lowest row with ink of the columns `columns` of `image`.
        fn lowest_ink(image: &Bitmap, columns: std::ops::Range<u32>) -> Option<u32> {
            (0..image.height())
                .rev()
                .find(|&y| columns.clone().any(|x| image.get(x, y)))
        }

        #[test]
        fn q_127_common_baseline_with_vbox() {
            // `HHH` and `aaa` next to each other: with `measure`, `font` and `cap` on the same
            // baseline, with `ink` (C) not
            use crate::vertical::VBox;
            let mut fonts = SystemFonts::from_paths([concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fonts"
            )]);
            let mut baselines = |vbox| {
                let style = LabelStyle {
                    font_size: FontSize::points(20),
                    ..vertical_style(&[VerticalSetting::VBox(vbox)], false)
                };
                let mut images = Vec::new();
                for word in ["HHH", "aaa"] {
                    let image = render_label(
                        &[text(&[word])],
                        &style,
                        &mut fonts,
                        &mut OneImage(test_png()),
                        &mut Vec::new(),
                    )
                    .unwrap()
                    .unwrap();
                    images.push(lowest_ink(&image, 0..image.width()));
                }
                images
            };
            for vbox in [VBox::Measure, VBox::Font, VBox::Cap] {
                let rows = baselines(vbox);
                assert_eq!(rows[0], rows[1], "{vbox:?}");
            }
            let rows = baselines(VBox::Ink);
            assert_ne!(rows[0], rows[1]);
        }

        #[test]
        fn q_141_measure_extra() {
            // `--measure-extra ÄÖÜ` with `--vbox measure`: `Apfel` and `Äpfel` get the same
            // automatic size and baseline; without it, or with `ink`, the umlaut makes the size
            // smaller (Q-139, Q-141)
            use crate::vertical::VBox;
            let mut fonts = SystemFonts::from_paths([concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fonts"
            )]);
            let mut render = |vbox, extra: &str, word: &str| {
                let mut events = Vec::new();
                let image = render_label(
                    &[text(&[word])],
                    &LabelStyle {
                        measure_extra: extra.to_owned(),
                        ..vertical_style(&[VerticalSetting::VBox(vbox)], false)
                    },
                    &mut fonts,
                    &mut OneImage(test_png()),
                    &mut events,
                )
                .unwrap()
                .unwrap();
                let size = events.iter().find_map(|event| match event {
                    RenderEvent::Text(TextEvent::ChoosingFontSize(size)) => Some(*size),
                    _ => None,
                });
                (size, lowest_ink(&image, 0..image.width()))
            };
            assert_eq!(
                render(VBox::Measure, "ÄÖÜ", "Apfel"),
                render(VBox::Measure, "ÄÖÜ", "Äpfel")
            );
            assert_ne!(
                render(VBox::Measure, "", "Apfel").0,
                render(VBox::Measure, "", "Äpfel").0
            );
            assert_ne!(
                render(VBox::Ink, "ÄÖÜ", "Apfel").0,
                render(VBox::Ink, "ÄÖÜ", "Äpfel").0
            );
            // Markdown measures them as well
            let markdown = |extra: &str, word: &str| {
                let style = LabelStyle {
                    measure_extra: extra.to_owned(),
                    ..vertical_style(&[VerticalSetting::VBox(VBox::Measure)], true)
                };
                let mut events = Vec::new();
                render_label(
                    &[text(&[word])],
                    &style,
                    &mut SystemFonts::from_paths([concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/../../tests/fonts"
                    )]),
                    &mut OneImage(test_png()),
                    &mut events,
                )
                .unwrap();
                events.into_iter().find_map(|event| match event {
                    RenderEvent::Text(TextEvent::ChoosingFontSize(size)) => Some(size),
                    _ => None,
                })
            };
            assert_eq!(markdown("ÄÖÜ", "**Apfel**"), markdown("ÄÖÜ", "**Äpfel**"));
            assert_ne!(markdown("", "**Apfel**"), markdown("", "**Äpfel**"));
        }

        #[test]
        fn fr_txt_07_cap_shrinks_for_accents() {
            // Q-128: ink above the capitals must stay on the tape, so the size gets smaller
            use crate::vertical::VBox;
            let mut fonts = SystemFonts::from_paths([concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fonts"
            )]);
            let mut chosen = |word: &str| {
                let mut events = Vec::new();
                let image = render_label(
                    &[text(&[word])],
                    &vertical_style(&[VerticalSetting::VBox(VBox::Cap)], false),
                    &mut fonts,
                    &mut OneImage(test_png()),
                    &mut events,
                )
                .unwrap()
                .unwrap();
                assert!(image.count_black() > 0);
                events
                    .iter()
                    .find_map(|event| match event {
                        RenderEvent::Text(TextEvent::ChoosingFontSize(size)) => Some(*size),
                        _ => None,
                    })
                    .unwrap()
            };
            let accented = chosen("ÄHg");
            assert!(accented < chosen("HHH"));
        }

        /// The automatic font size chosen for `lines` with `settings` (FR-TXT-07).
        fn chosen_size(lines: &[&str], settings: &[VerticalSetting], print_width: u32) -> f64 {
            let mut fonts = SystemFonts::from_paths([concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fonts"
            )]);
            let mut events = Vec::new();
            render_label(
                &[text(lines)],
                &LabelStyle {
                    print_width,
                    ..vertical_style(settings, false)
                },
                &mut fonts,
                &mut OneImage(test_png()),
                &mut events,
            )
            .unwrap()
            .unwrap();
            events
                .iter()
                .find_map(|event| match event {
                    RenderEvent::Text(TextEvent::ChoosingFontSize(size)) => {
                        Some(f64::from(size.as_centi_points()) / 100.0)
                    }
                    _ => None,
                })
                .unwrap()
        }

        /// The label of `jobs` with `settings` on a 76 px tape, its events, or the error.
        fn limited(
            jobs: &[Job],
            settings: &[VerticalSetting],
            change: impl FnOnce(&mut LabelStyle),
        ) -> (Result<Bitmap, String>, Vec<RenderEvent>) {
            let mut fonts = SystemFonts::from_paths([concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fonts"
            )]);
            let mut style = vertical_style(settings, false);
            change(&mut style);
            let mut events = Vec::new();
            let result = render_label(
                jobs,
                &style,
                &mut fonts,
                &mut OneImage(test_png()),
                &mut events,
            )
            .map(|label| label.unwrap())
            .map_err(|error| error.to_string());
            (result, events)
        }

        fn size_of(events: &[RenderEvent]) -> Option<FontSize> {
            events.iter().find_map(|event| match event {
                RenderEvent::Text(TextEvent::ChoosingFontSize(size)) => Some(*size),
                _ => None,
            })
        }

        #[test]
        fn fr_lay_02_max_len() {
            // M11.7: the largest size of the grid at which the block is at most --max-length long
            let max = VerticalSetting::MaxLen(Some(crate::Length::mm(20)));
            let jobs = [text(&["Rack 3 Port 12"])];
            for markdown in [false, true] {
                let (label, events) = limited(&jobs, &[max], |style| style.markdown = markdown);
                let label = label.unwrap();
                // 20 mm at 180 dpi
                assert!(label.width() <= 142, "{}", label.width());
                let size = size_of(&events).unwrap();
                let bigger = FontSize::centi_points(size.as_centi_points() + 10);
                let (wider, _) = limited(&jobs, &[], |style| {
                    style.markdown = markdown;
                    style.font_size = bigger;
                });
                assert!(wider.unwrap().width() > 142, "{size} is the largest");
                // only the events of the last attempt
                let chosen = events
                    .iter()
                    .filter(|e| matches!(e, RenderEvent::Text(TextEvent::ChoosingFontSize(_))))
                    .count();
                assert_eq!(chosen, 1);
            }
            assert_golden(
                "fr-lay-02-max-len",
                &label(
                    &[
                        text(&["Rack 3 Port 12"]),
                        Job::Vertical(max),
                        text(&["Rack 3", "Port 12"]),
                    ],
                    &tape_12mm(),
                ),
            );
            // images, QR codes and marks are not limited
            let (qr, _) = limited(
                &[Job::QrCode("https://example.ch".into())],
                &[VerticalSetting::MaxLen(Some(crate::Length::Px(5)))],
                |_| {},
            );
            assert!(qr.unwrap().width() > 5);
        }

        #[test]
        fn fr_lay_02_too_long() {
            // Q-144 (2): at --min-font-size or with --font-size; -f clips by -a
            let max = VerticalSetting::MaxLen(Some(crate::Length::mm(5)));
            let jobs = [text(&["Rack 3 Port 12"])];
            let (error, _) = limited(&jobs, &[max], |_| {});
            assert_eq!(
                error.unwrap_err(),
                "text 'Rack 3 Port 12' is longer than --max-length: 8.9 mm (63 px), --max-length 5.0 mm \
                 (35 px)"
            );
            let (error, _) = limited(&jobs, &[max], |style| style.font_size = FontSize::points(8));
            assert!(
                error
                    .unwrap_err()
                    .starts_with("text 'Rack 3 Port 12' is longer")
            );
            // the height first (Q-144 (5))
            let (error, _) = limited(
                &[text(&["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"])],
                &[max],
                |_| {},
            );
            assert_eq!(error.unwrap_err(), "10 lines do not fit on a tape of 76 px");
            let (whole, _) = limited(&jobs, &[], |style| style.font_size = FontSize::points(4));
            let whole = whole.unwrap();
            for align in [Align::Left, Align::Center, Align::Right] {
                let (clipped, events) = limited(&jobs, &[max], |style| {
                    style.force = true;
                    style.align = Some(align);
                });
                let clipped = clipped.unwrap();
                assert_eq!(clipped.width(), 35);
                let start = match align {
                    Align::Left => 0,
                    Align::Center => (63 - 35) / 2,
                    Align::Right => 63 - 35,
                };
                for x in 0..35 {
                    for y in 0..76 {
                        assert_eq!(clipped.get(x, y), whole.get(start + x, y), "{align:?}");
                    }
                }
                assert!(events.iter().any(|event| matches!(
                    event,
                    RenderEvent::Text(TextEvent::Forced(TextError::TooLong { .. }))
                )));
            }
        }

        #[test]
        fn fr_lay_04_fixed_len() {
            // M11.8: limited as --max-length, then padded to exactly the length by -a (Q-145 (4))
            let fixed = |length| VerticalSetting::FixedLen(Some(Length::mm(length)));
            let align = |align| Job::Align(align);
            assert_golden(
                "fr-lay-04-fixed-len",
                &label(
                    &[
                        Job::Vertical(fixed(20)),
                        text(&["Hi"]),
                        Job::Cutmark,
                        align(Align::Center),
                        text(&["Hi"]),
                        Job::Cutmark,
                        align(Align::Right),
                        text(&["Hi"]),
                        Job::Cutmark,
                        text(&["Rack 3 Port 12"]),
                    ],
                    &tape_12mm(),
                ),
            );
            for markdown in [false, true] {
                for words in [&["Rack"][..], &["Rack 3 Port 12", "Patch"]] {
                    let (label, _) = limited(&[text(words)], &[fixed(20)], |style| {
                        style.markdown = markdown;
                    });
                    // 20 mm at 180 dpi
                    assert_eq!(label.unwrap().width(), 142);
                }
            }
            let (error, _) = limited(&[text(&["Rack 3 Port 12"])], &[fixed(5)], |_| {});
            assert_eq!(
                error.unwrap_err(),
                "text 'Rack 3 Port 12' is longer than --fixed-length: 8.9 mm (63 px), --fixed-length \
                 5.0 mm (35 px)"
            );
            let (clipped, _) = limited(&[text(&["Rack 3 Port 12"])], &[fixed(5)], |style| {
                style.force = true;
            });
            assert_eq!(clipped.unwrap().width(), 35);
            // `none` and other jobs
            let (label, _) = limited(
                &[
                    Job::Vertical(fixed(20)),
                    Job::Vertical(VerticalSetting::FixedLen(None)),
                    text(&["R"]),
                ],
                &[],
                |_| {},
            );
            assert!(label.unwrap().width() < 142);
            let (qr, _) = limited(&[Job::QrCode("x".into())], &[fixed(20)], |_| {});
            assert!(qr.unwrap().width() < 142);
        }

        #[test]
        fn fr_lay_05_wrap() {
            // M11.9: balanced lines, the number of lines with the largest size wins
            let wrap = VerticalSetting::Wrap(true);
            let max = |mm| VerticalSetting::MaxLen(Some(Length::mm(mm)));
            assert_golden(
                "fr-lay-05-wrap",
                &label(
                    &[
                        Job::Vertical(wrap),
                        Job::Vertical(max(30)),
                        text(&["Server Rack Room 3"]),
                        Job::Cutmark,
                        Job::Vertical(max(20)),
                        Job::Align(Align::Center),
                        text(&["Patch Panel Port 12 Floor 2"]),
                        Job::Cutmark,
                        // hard lines stay apart
                        text(&["Rack 3", "Port 12 Floor 2"]),
                    ],
                    &tape_12mm(),
                ),
            );
            let lines_of = |label: &Bitmap| {
                // rows with ink, in runs
                let mut runs = 0;
                let mut inked = false;
                for y in 0..label.height() {
                    let row = (0..label.width()).any(|x| label.get(x, y));
                    runs += usize::from(row && !inked);
                    inked = row;
                }
                runs
            };
            let (label, events) =
                limited(&[text(&["Server Rack Room 3"])], &[wrap, max(30)], |_| {});
            let label = label.unwrap();
            assert!(label.width() <= 213);
            assert_eq!(lines_of(&label), 2);
            assert_eq!(size_of(&events), FontSize::parse("14.3"));
            // larger than without -W
            let (_, plain) = limited(&[text(&["Server Rack Room 3"])], &[max(30)], |_| {});
            assert!(size_of(&plain) < size_of(&events));
            // --fixed-length pads, --font-size takes the fewest lines that fit
            let fixed = VerticalSetting::FixedLen(Some(Length::mm(40)));
            let (label, _) = limited(&[text(&["Server Rack Room 3"])], &[wrap, fixed], |_| {});
            assert_eq!(label.unwrap().width(), 283);
            let (label, _) = limited(
                &[text(&["Server Rack Room 3"])],
                &[wrap, max(30)],
                |style| {
                    style.font_size = FontSize::points(8);
                },
            );
            assert_eq!(lines_of(&label.unwrap()), 1);
        }

        #[test]
        fn fr_lay_05_word_too_long() {
            // Q-146 (2): the first word that is too long; -f clips; the height first
            let wrap = VerticalSetting::Wrap(true);
            let max = VerticalSetting::MaxLen(Some(Length::mm(10)));
            let jobs = [text(&["Hi Kommunikationsverteiler 3"])];
            let (error, _) = limited(&jobs, &[wrap, max], |_| {});
            assert_eq!(
                error.unwrap_err(),
                "word 'Kommunikationsverteiler' is longer than --max-length: 15.7 mm (111 px), \
                 --max-length 10.0 mm (71 px)"
            );
            let (clipped, events) = limited(&jobs, &[wrap, max], |style| style.force = true);
            assert_eq!(clipped.unwrap().width(), 71);
            assert_eq!(size_of(&events), Some(FontSize::points(4)));
            assert!(events.iter().any(|event| matches!(
                event,
                RenderEvent::Text(TextEvent::Forced(TextError::WordTooLong { .. }))
            )));
            let tall: Vec<&str> = vec!["a"; 12];
            let (error, _) = limited(&[text(&tall)], &[wrap, max], |_| {});
            assert_eq!(error.unwrap_err(), "12 lines do not fit on a tape of 76 px");
            // every word fits, but the lines they need do not; also with a line in another size
            let words = ["word"; 30].join(" ");
            let (error, _) = limited(&[text(&[&words])], &[wrap, max], |_| {});
            assert_eq!(error.unwrap_err(), "10 lines do not fit on a tape of 76 px");
            let mixed = sized(&[(&words, 0), ("b", 5)]);
            let (error, _) = limited(&[mixed], &[wrap, max], |_| {});
            assert_eq!(error.unwrap_err(), "11 lines do not fit on a tape of 76 px");
        }

        #[test]
        fn fr_lay_06_rotate() {
            // M11.10: laid out unrotated, compact, as large as the space across the tape allows,
            // padded by -a and turned (Q-147 (2))
            use crate::vertical::{Angle, VAlign};
            let rotate = VerticalSetting::Rotate(true);
            let angle = VerticalSetting::Angle;
            let fixed = |mm| VerticalSetting::FixedLen(Some(Length::mm(mm)));
            assert_golden(
                "fr-lay-06-rotate",
                &label(
                    &[
                        Job::Vertical(rotate),
                        text(&["Rack 3"]),
                        Job::Cutmark,
                        Job::Align(Align::Center),
                        text(&["Rack", "3"]),
                        Job::Cutmark,
                        Job::Vertical(angle(Angle::ThreeQuarters)),
                        Job::Vertical(fixed(20)),
                        Job::Vertical(VerticalSetting::VAlign(VAlign::Top)),
                        text(&["Rack 3"]),
                        Job::Cutmark,
                        Job::Vertical(angle(Angle::Half)),
                        Job::Vertical(VerticalSetting::FixedLen(None)),
                        text(&["Rack 3"]),
                    ],
                    &tape_12mm(),
                ),
            );
            let jobs = [text(&["Rack 3", "Port"])];
            let (quarter, events) = limited(&jobs, &[rotate], |_| {});
            let quarter = quarter.unwrap();
            assert_eq!(quarter.height(), 76);
            // the largest size of the grid: 0.1 pt more does not fit across the tape
            let size = size_of(&events).unwrap();
            let larger = FontSize::centi_points(size.as_centi_points() + 10);
            let (error, _) = limited(
                &jobs,
                &[rotate, VerticalSetting::MinFontSize(larger)],
                |_| {},
            );
            assert_eq!(error.unwrap_err(), "could not estimate needed font size");
            // 270 is 90 upside down; 180 is the normal block upside down
            let (three, _) = limited(&jobs, &[rotate, angle(Angle::ThreeQuarters)], |_| {});
            assert_eq!(three.unwrap(), quarter.rotate_half());
            let (half, _) = limited(&jobs, &[rotate, angle(Angle::Half)], |_| {});
            let (normal, _) = limited(&jobs, &[], |_| {});
            assert_eq!(half.unwrap(), normal.unwrap().rotate_half());
            // --vmargin stays at the edges of the tape
            let (margins, _) = limited(
                &jobs,
                &[
                    rotate,
                    VerticalSetting::VMargin(crate::Ends::both(Length::Px(10))),
                ],
                |_| {},
            );
            let margins = margins.unwrap();
            // between the margins, which belong to the label (FR-OUT-06)
            assert_eq!(margins.height(), 76);
            for x in 0..margins.width() {
                for y in (0..10).chain(66..76) {
                    assert!(!margins.get(x, y), "{x} {y}");
                }
            }
            // --fixed-length: exactly the length, also in high resolution and with Markdown
            for (resolution, markdown, width) in [
                (Resolution::square(180), false, 142),
                (Resolution::high(180), false, 283),
                (Resolution::square(180), true, 142),
            ] {
                let (label, _) = limited(&jobs, &[rotate, fixed(20)], |style| {
                    style.resolution = resolution;
                    style.markdown = markdown;
                });
                let label = label.unwrap();
                assert_eq!((label.width(), label.height()), (width, 76));
            }
        }

        #[test]
        fn fr_lay_06_rotate_messages() {
            // Q-147 (2): too long along the length, too wide across the tape; -f clips
            let rotate = VerticalSetting::Rotate(true);
            let max = |mm| VerticalSetting::MaxLen(Some(Length::mm(mm)));
            let jobs = [text(&["Rack", "3", "Port", "12"])];
            let (label, _) = limited(&jobs, &[rotate, max(20)], |_| {});
            assert!(label.unwrap().width() <= 142);
            let (error, _) = limited(&jobs, &[rotate, max(3)], |_| {});
            assert_eq!(
                error.unwrap_err(),
                "text 'Rack' is longer than --max-length: 6.2 mm (44 px), --max-length 3.0 mm (21 px)"
            );
            let (clipped, events) = limited(&jobs, &[rotate, max(3)], |style| style.force = true);
            assert_eq!(clipped.unwrap().width(), 21);
            assert!(events.iter().any(|event| matches!(
                event,
                RenderEvent::Text(TextEvent::Forced(TextError::TooLong { .. }))
            )));
            let size = |style: &mut LabelStyle| style.font_size = FontSize::points(30);
            let (error, _) = limited(&[text(&["Rack 3"])], &[rotate], size);
            assert_eq!(error.unwrap_err(), "Font size 30 too large for 1 lines");
            let (clipped, events) = limited(&[text(&["Rack 3"])], &[rotate], |style| {
                size(style);
                style.force = true;
            });
            assert_eq!(clipped.unwrap().height(), 76);
            assert!(events.iter().any(|event| matches!(
                event,
                RenderEvent::Text(TextEvent::Forced(TextError::TooLarge { .. }))
            )));
            // the warning stays when --fixed-length lays the block out again
            let (clipped, events) = limited(
                &[text(&["Rack 3"])],
                &[rotate, VerticalSetting::FixedLen(Some(Length::mm(20)))],
                |style| {
                    size(style);
                    style.force = true;
                },
            );
            assert_eq!(clipped.unwrap().width(), 142);
            assert!(events.iter().any(|event| matches!(
                event,
                RenderEvent::Text(TextEvent::Forced(TextError::TooLarge { .. }))
            )));
            let (error, _) = limited(
                &[text(&["Kommunikationsverteiler"])],
                &[
                    rotate,
                    max(3),
                    VerticalSetting::MinFontSize(FontSize::points(20)),
                ],
                |_| {},
            );
            assert_eq!(error.unwrap_err(), "could not estimate needed font size");
        }

        /// `--vertical` at `--font-size 9` with `settings`, and `-a`.
        fn upright(lines: &[&str], align: Align, settings: &[VerticalSetting]) -> Bitmap {
            let settings = [&[VerticalSetting::Upright(true)], settings].concat();
            let (label, _) = limited(&[text(lines)], &settings, |style| {
                style.align = Some(align);
                style.font_size = FontSize::points(9);
            });
            label.unwrap()
        }

        /// The first and last black column (along the label) and row (across the tape).
        fn ink(label: &Bitmap) -> (u32, u32, u32, u32) {
            let (mut left, mut right, mut top, mut bottom) = (u32::MAX, 0, u32::MAX, 0);
            for y in 0..label.height() {
                for x in (0..label.width()).filter(|&x| label.get(x, y)) {
                    (left, right) = (left.min(x), right.max(x));
                    (top, bottom) = (top.min(y), bottom.max(y));
                }
            }
            (left, right, top, bottom)
        }

        #[test]
        fn fr_lay_09_vertical() {
            use crate::{LineDistribution, LineSpacing};
            // the label of the photo of Q-155, -a, spread over --fixed-length, 270, combining marks
            let upright = VerticalSetting::Upright(true);
            let spacing = VerticalSetting::Spacing(LineSpacing::parse("1.2"));
            let photo = text(&["Vertikal", "01234567890"]);
            let jobs = [
                Job::Vertical(upright),
                Job::Vertical(VerticalSetting::MaxFontSize(Some(FontSize::points(9)))),
                Job::Vertical(spacing),
                photo.clone(),
                Job::Cutmark,
                Job::Vertical(VerticalSetting::Spacing(None)),
                Job::Align(Align::Center),
                photo,
                Job::Cutmark,
                Job::Vertical(VerticalSetting::Distribution(LineDistribution::Between)),
                Job::Vertical(VerticalSetting::FixedLen(Some(Length::mm(20)))),
                Job::Vertical(VerticalSetting::Angle(crate::Angle::ThreeQuarters)),
                text(&["fi p", "A\u{308}g"]),
            ];
            assert_golden("fr-lay-09-vertical", &label(&jobs, &tape_12mm()));
        }

        #[test]
        fn fr_lay_09_align_and_valign() {
            use crate::VAlign;
            // Q-155 (2), (5): -a along the label, --valign across the tape
            let fixed = VerticalSetting::FixedLen(Some(Length::mm(30)));
            let block = upright(&["HHHH"], Align::Left, &[]);
            let length = block.width();
            assert_eq!(ink(&block).0, 0, "from the first");
            assert_eq!(ink(&block).1, length - 1, "to the last dot");
            let start = |align| ink(&upright(&["HHHH"], align, &[fixed])).0;
            assert_eq!(start(Align::Left), 0);
            assert_eq!(start(Align::Center), (213 - length) / 2);
            assert_eq!(start(Align::Right), 213 - length);
            let rows = |valign| {
                let (_, _, top, bottom) = ink(&upright(
                    &["H"],
                    Align::Left,
                    &[VerticalSetting::VAlign(valign)],
                ));
                (top, bottom)
            };
            assert_eq!(rows(VAlign::Top).0, 0);
            assert_eq!(rows(VAlign::Bottom).1, 75);
            let (top, bottom) = rows(VAlign::Center);
            assert!(top.abs_diff(75 - bottom) <= 1, "{top} {bottom}");
            // the shorter column, at the bottom edge of the tape with 90 degrees: one letter of
            // H HH half a row off the other column
            let short = |align| {
                let label = upright(&["H", "HH"], align, &[]);
                let (_, _, _, last) = ink(&label);
                let inked: Vec<u32> = (0..label.width()).filter(|&x| label.get(x, last)).collect();
                (inked[0], label.width() - 1 - inked[inked.len() - 1])
            };
            assert_eq!(short(Align::Left).0, 0);
            assert_eq!(short(Align::Right).1, 0);
            let (before, after) = short(Align::Center);
            assert!(before.abs_diff(after) <= 1, "{before} {after}");
        }

        #[test]
        fn fr_lay_09_distances() {
            use crate::{LineDistribution, LineSpacing, VBox};
            // Q-155 (2), (3): the options of FR-TXT-07 act on the letters, --column-gap on the
            // columns
            let length =
                |settings: &[VerticalSetting]| upright(&["HHHHH"], Align::Left, settings).width();
            let spacing = |factor| VerticalSetting::Spacing(LineSpacing::parse(factor));
            let gap = VerticalSetting::Gap(Some(Length::Px(3)));
            let one = length(&[spacing("1")]);
            assert_eq!(length(&[spacing("1"), gap]), one + 4 * 3);
            assert!(length(&[spacing("1.2")]) > one);
            assert_eq!(
                length(&[VerticalSetting::Distribution(LineDistribution::Stack)]),
                one
            );
            assert!(length(&[VerticalSetting::TightLines(true)]) < length(&[]));
            let measure = VerticalSetting::VBox(VBox::Measure);
            let (label, _) = limited(
                &[text(&["HHHHH"])],
                &[VerticalSetting::Upright(true), measure],
                |style| {
                    style.font_size = FontSize::points(9);
                    style.measure_extra = "ÄÖÜ".into();
                },
            );
            assert!(label.unwrap().width() > length(&[measure]), "Q-141");
            // the rows over the whole --fixed-length
            let fixed = VerticalSetting::FixedLen(Some(Length::mm(40)));
            for vbox in [VBox::Ink, VBox::Cap] {
                let between = VerticalSetting::Distribution(LineDistribution::Between);
                let settings = [fixed, between, VerticalSetting::VBox(vbox)];
                let label = upright(&["ÄHHp"], Align::Left, &settings);
                let (first, last, ..) = ink(&label);
                assert!(first <= 8 && last >= 283 - 12, "{vbox:?} {first} {last}");
            }
            let height = |gap| {
                let (_, _, top, bottom) = ink(&upright(
                    &["H", "H"],
                    Align::Left,
                    &[VerticalSetting::ColumnGap(gap)],
                ));
                bottom - top
            };
            let none = height(Some(Length::Px(0)));
            assert_eq!(height(Some(Length::Px(20))), none + 20);
            // the default: half of 9 pt at 180 dpi (22.5 px)
            assert_eq!(height(None), none + 11);
        }

        #[test]
        fn fr_lay_09_font_size_and_messages() {
            use crate::LineSpacing;
            let upright = VerticalSetting::Upright(true);
            let max = |mm| VerticalSetting::MaxLen(Some(Length::mm(mm)));
            let jobs = [text(&["Rack", "A12"])];
            let (free, events) = limited(&jobs, &[upright], |_| {});
            let free_size = size_of(&events).unwrap();
            let (_, _, top, bottom) = ink(&free.unwrap());
            assert!(bottom - top >= 70, "as wide as the tape: {top} {bottom}");
            let (label, events) = limited(&jobs, &[upright, max(20)], |_| {});
            assert!(label.unwrap().width() <= 142);
            assert!(size_of(&events).unwrap() < free_size);
            let vmargin = VerticalSetting::VMargin(crate::Ends::both(Length::Px(10)));
            let (label, _) = limited(&jobs, &[upright, vmargin], |_| {});
            let (_, _, top, bottom) = ink(&label.unwrap());
            assert!(top >= 10 && bottom < 66, "{top} {bottom}");
            // exactly --fixed-length, also in high resolution
            for (resolution, width) in
                [(Resolution::square(180), 142), (Resolution::high(180), 283)]
            {
                let fixed = VerticalSetting::FixedLen(Some(Length::mm(20)));
                let (label, _) = limited(&jobs, &[upright, fixed], |style| {
                    style.resolution = resolution;
                });
                let label = label.unwrap();
                assert_eq!((label.width(), label.height()), (width, 76));
            }
            let (error, _) = limited(&jobs, &[upright, max(2)], |_| {});
            let error = error.unwrap_err();
            assert!(
                error.starts_with("text 'Rack' is longer than --max-length: "),
                "{error}"
            );
            let size =
                |points| move |style: &mut LabelStyle| style.font_size = FontSize::points(points);
            let (error, _) = limited(&jobs, &[upright], size(40));
            assert_eq!(error.unwrap_err(), "Font size 40 too large for 2 lines");
            let gap = VerticalSetting::ColumnGap(Some(Length::Px(80)));
            let (error, _) = limited(&jobs, &[upright, gap], |_| {});
            assert_eq!(error.unwrap_err(), "could not estimate needed font size");
            let half = VerticalSetting::Spacing(LineSpacing::parse("0.5"));
            let (error, _) = limited(&jobs, &[upright, half], size(12));
            assert_eq!(error.unwrap_err(), "letters 3 and 4 of 'Rack' overlap");
            // -f: warnings, clipped
            let (label, events) = limited(&jobs, &[upright, half, max(5)], |style| {
                size(40)(style);
                style.force = true;
            });
            let label = label.unwrap();
            assert_eq!((label.width(), label.height()), (35, 76));
            let forced = events
                .iter()
                .filter(|event| matches!(event, RenderEvent::Text(TextEvent::Forced(_))))
                .count();
            assert!(forced >= 3, "{events:?}");
            // nothing to see
            let jobs = [text(&[" "]), Job::Pad(Length::Px(3))];
            let (label, _) = limited(&jobs, &[upright], |_| {});
            assert_eq!(label.unwrap().width(), 3);
        }

        #[test]
        fn fr_lay_07_rotate_repeat() {
            // M11.10: the copies continue the line grid (period = lines · P), the last one cut at
            // the length (Q-147 (3))
            use crate::vertical::Angle;
            let repeat = VerticalSetting::RotateRepeat(true);
            let max = VerticalSetting::MaxLen(Some(Length::mm(40)));
            assert_golden(
                "fr-lay-07-rotate-repeat",
                &label(
                    &[
                        Job::Vertical(repeat),
                        Job::Vertical(max),
                        text(&["Rack 3"]),
                        Job::Cutmark,
                        text(&["Rack", "3"]),
                        Job::Cutmark,
                        Job::Vertical(VerticalSetting::Angle(Angle::Half)),
                        text(&["Rack 3"]),
                    ],
                    &tape_12mm(),
                ),
            );
            let rotate = VerticalSetting::Rotate(true);
            let width = |lines: &[&str]| {
                let (label, _) = limited(&[text(lines)], &[rotate], |_| {});
                label.unwrap().width()
            };
            let period = width(&["Rack", "3", "Rack", "3"]) - width(&["Rack", "3"]);
            let (label, _) = limited(&[text(&["Rack", "3"])], &[repeat, max], |_| {});
            let label = label.unwrap();
            assert_eq!(label.width(), 283);
            for x in 0..label.width() - period {
                for y in 0..label.height() {
                    assert_eq!(label.get(x, y), label.get(x + period, y), "{x} {y}");
                }
            }
            // --fixed-length gives the same length
            let fixed = VerticalSetting::FixedLen(Some(Length::mm(40)));
            let (same, _) = limited(&[text(&["Rack", "3"])], &[repeat, fixed], |_| {});
            assert_eq!(same.unwrap(), label);
        }

        #[test]
        fn fr_lay_08_flag() {
            // M11.11: the copies in the halves, -a mirrored, fold marks at the inner ends; with
            // -r turned towards the wrap area (Q-148)
            let flag = VerticalSetting::Flag(true);
            let max = |mm| VerticalSetting::MaxLen(Some(Length::mm(mm)));
            assert_golden(
                "fr-lay-08-flag",
                &label(
                    &[
                        Job::Vertical(flag),
                        Job::Vertical(max(50)),
                        text(&["Rack 3"]),
                        Job::Cutmark,
                        Job::Align(Align::Right),
                        Job::Vertical(VerticalSetting::CableDiameter(Some(Length::mm(4)))),
                        text(&["Rack 3"]),
                        Job::Cutmark,
                        Job::Vertical(VerticalSetting::Rotate(true)),
                        Job::Vertical(VerticalSetting::FoldMarks(false)),
                        text(&["Rack", "3"]),
                    ],
                    &tape_12mm(),
                ),
            );
            // exactly the length; the copies the same, mirrored by -a
            let (label, _) = limited(&[text(&["Rack 3"])], &[flag, max(50)], |_| {});
            let label = label.unwrap();
            // 50 mm = 354 px, w = 35, h = 159, m = 2, 1 mm = 7, t = 150
            assert_eq!((label.width(), label.height()), (354, 76));
            let columns = |range: std::ops::Range<u32>| -> Vec<Vec<bool>> {
                range
                    .map(|x| (12..64).map(|y| label.get(x, y)).collect())
                    .collect()
            };
            let left = columns(0..150);
            let right = columns(204..354);
            let ink = |columns: &Vec<Vec<bool>>| {
                columns
                    .iter()
                    .position(|column| column.contains(&true))
                    .unwrap()
            };
            // -a left: the left copy at the outer start, the right one at the outer end
            assert_eq!(ink(&left), 0);
            assert!(right.last().unwrap().contains(&true));
            // fold marks at the inner ends, top and bottom rows only
            for x in [157, 158, 195, 196] {
                assert!(label.get(x, 0) && label.get(x, 75), "{x}");
                assert!(!label.get(x, 38), "{x}");
            }
            // --vmargin leaves the fold marks at the edges of the tape
            let (margins, _) = limited(
                &[text(&["Rack 3"])],
                &[
                    flag,
                    max(50),
                    VerticalSetting::VMargin(crate::Ends::both(Length::Px(10))),
                ],
                |_| {},
            );
            let margins = margins.unwrap();
            assert!(margins.get(157, 0) && margins.get(157, 75));
            assert!(
                (0..354).all(|x| !(0..10).any(|y| margins.get(x, y) && !(157..197).contains(&x)))
            );
            // with -r the right copy is the left one turned by 180°
            let (rotated, _) = limited(
                &[text(&["Rack", "3"])],
                &[
                    flag,
                    max(50),
                    VerticalSetting::Rotate(true),
                    VerticalSetting::FoldMarks(false),
                ],
                |_| {},
            );
            let rotated = rotated.unwrap();
            for x in 0..150 {
                for y in 0..76 {
                    assert_eq!(rotated.get(x, y), rotated.get(353 - x, 75 - y), "{x} {y}");
                }
            }
        }

        #[test]
        fn fr_lay_08_flag_messages() {
            // Q-148 (2), (3): too short for the wrap area, a copy longer than its half; -f clips
            // with the outer ends kept
            let flag = VerticalSetting::Flag(true);
            let max = |mm| VerticalSetting::MaxLen(Some(Length::mm(mm)));
            let (error, _) = limited(
                &[text(&["x"])],
                &[
                    flag,
                    max(20),
                    VerticalSetting::CableDiameter(Some(Length::mm(10))),
                ],
                |_| {},
            );
            assert_eq!(
                error.unwrap_err(),
                "flag label of 20.0 mm (142 px) is too short for a wrap area of 31.5 mm (223 px)"
            );
            let jobs = [text(&["Kommunikation"])];
            let size = |style: &mut LabelStyle| style.font_size = FontSize::points(12);
            let (error, _) = limited(&jobs, &[flag, max(20)], size);
            assert!(
                error
                    .unwrap_err()
                    .starts_with("text 'Kommunikation' is longer than half of the flag: "),
            );
            let (clipped, events) = limited(&jobs, &[flag, max(20)], |style| {
                size(style);
                style.force = true;
            });
            let clipped = clipped.unwrap();
            assert_eq!(clipped.width(), 142);
            assert!(events.iter().any(|event| matches!(
                event,
                RenderEvent::Text(TextEvent::Forced(TextError::LongerThanHalf { .. }))
            )));
            // the outer ends keep their ink
            assert!((0..76).any(|y| clipped.get(0, y) || clipped.get(1, y)));
            assert!((0..76).any(|y| clipped.get(141, y) || clipped.get(140, y)));
            // with -r the length of the unrotated block, named along the tape
            let (error, _) = limited(
                &[text(&["a", "b", "c", "d"])],
                &[flag, max(20), VerticalSetting::Rotate(true)],
                size,
            );
            let error = error.unwrap_err();
            assert!(
                error.starts_with("text 'a' is longer than half of the flag: ")
                    && error.ends_with("half 7.8 mm (55 px)"),
                "{error}"
            );
        }

        #[test]
        fn fr_lay_03_font_size_limits() {
            // the grid starts at --min-font-size; --max-font-size is never chosen between two
            // sizes of it (Q-144 (4))
            let jobs = [text(&["Rack"])];
            let size = |settings: &[VerticalSetting]| size_of(&limited(&jobs, settings, |_| {}).1);
            let pt = |text: &str| FontSize::parse(text).unwrap();
            assert_eq!(
                size(&[VerticalSetting::MaxFontSize(Some(pt("9.25")))]),
                Some(pt("9.2"))
            );
            assert_eq!(
                size(&[VerticalSetting::MaxFontSize(Some(pt("9")))]),
                Some(pt("9"))
            );
            assert_eq!(
                size(&[
                    VerticalSetting::MinFontSize(pt("6.55")),
                    VerticalSetting::MaxFontSize(Some(pt("9.5")))
                ]),
                Some(pt("9.45"))
            );
            let tall = [text(&["a", "b", "c", "d", "e", "f"])];
            let (error, _) = limited(&tall, &[VerticalSetting::MinFontSize(pt("8"))], |_| {});
            assert_eq!(error.unwrap_err(), "6 lines do not fit on a tape of 76 px");
            assert!(limited(&tall, &[], |_| {}).0.is_ok());
            // `none` returns to no limit
            assert_eq!(
                size(&[
                    VerticalSetting::MaxFontSize(Some(pt("9"))),
                    VerticalSetting::MaxFontSize(None)
                ]),
                size(&[])
            );
        }

        #[test]
        fn fr_txt_07_tight_lines() {
            // M11.6, Q-143: descenders reach down to the capitals of the next line
            use crate::vertical::{LineDistribution as D, VBox};
            let tight = VerticalSetting::TightLines(true);
            let lines = ["Hgj", "Agy", "Tpq", "Lyg"];
            assert_golden(
                "fr-txt-07-tight-lines",
                &label(&[text(&lines)], &vertical_style(&[tight], false)),
            );
            assert_golden(
                "fr-txt-07-tight-lines-stack",
                &label(
                    &[text(&lines)],
                    &vertical_style(&[tight, VerticalSetting::Distribution(D::Stack)], false),
                ),
            );
            assert_golden(
                "fr-txt-07-tight-lines-markdown",
                &label(&[text(&["**Hg**", "Ay"])], &vertical_style(&[tight], true)),
            );
            // larger on a 128 px tape; never smaller; no effect with `cap`
            assert!(chosen_size(&lines, &[tight], 128) > chosen_size(&lines, &[], 128));
            assert!(chosen_size(&lines, &[tight], 76) >= chosen_size(&lines, &[], 76));
            let cap = VerticalSetting::VBox(VBox::Cap);
            assert_eq!(
                chosen_size(&lines, &[cap, tight], 128),
                chosen_size(&lines, &[cap], 128)
            );
        }

        #[test]
        fn fr_txt_07_tight_lines_overlap() {
            // Q-143 (3): the automatic size shrinks until no pixel is inked twice; with
            // --font-size an error
            let tight = VerticalSetting::TightLines(true);
            let lines = ["ggjj", "Äg"];
            let plain = ["ggjj", "Hg"];
            assert!(chosen_size(&lines, &[tight], 76) < chosen_size(&plain, &[tight], 76));
            let mut fonts = SystemFonts::from_paths([concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fonts"
            )]);
            let size = chosen_size(&plain, &[tight], 76);
            for markdown in [false, true] {
                let error = render_label(
                    &[text(&lines)],
                    &LabelStyle {
                        font_size: FontSize::parse(&size.to_string()).unwrap(),
                        ..vertical_style(&[tight], markdown)
                    },
                    &mut fonts,
                    &mut OneImage(test_png()),
                    &mut Vec::new(),
                )
                .unwrap_err();
                assert_eq!(error.to_string(), "lines 1 and 2 overlap");
            }
        }

        fn vmargin(text: &str) -> Job {
            Job::Vertical(VerticalSetting::VMargin(crate::Ends::parse(text).unwrap()))
        }

        #[test]
        fn fr_out_06_vmargin() {
            // text, -I and QR codes go between the margins; the cut mark keeps the whole width;
            // `--vmargin` applies from its position on
            let style = tape_12mm();
            let image = Job::Image {
                path: "x.png".into(),
                scaled: true,
            };
            let jobs = [
                text(&["HHH"]),
                vmargin("2"),
                text(&["HHH"]),
                Job::Cutmark,
                vmargin("0:4mm"),
                text(&["Hg", "Hg"]),
                image,
                Job::QrCode("x".into()),
            ];
            assert_golden("fr-out-06-vmargin", &label(&jobs, &style));
            // 2 mm = 14 px at 180 dpi: the text is the text of a 48 px tape, 14 px lower
            let narrow = LabelStyle {
                print_width: 48,
                ..tape_12mm()
            };
            let inner = label(&[text(&["HHH"])], &narrow);
            let outer = label(&[vmargin("2"), text(&["HHH"])], &style);
            for y in 0..48 {
                for x in 0..inner.width() {
                    assert_eq!(inner.get(x, y), outer.get(x, y + 14), "{x} {y}");
                }
            }
            assert!(
                (0..14)
                    .chain(62..76)
                    .all(|y| (0..outer.width()).all(|x| !outer.get(x, y)))
            );
        }

        #[test]
        fn fr_out_07_invert() {
            let invert = |on| Job::Vertical(VerticalSetting::Invert(on));
            let pad = || Job::Pad(Length::mm(1));
            let image = || Job::Image {
                path: "x.png".into(),
                scaled: true,
            };
            let jobs = [
                text(&["A"]),
                invert(true),
                pad(),
                text(&["Hg", "Hg"]),
                pad(),
                Job::VLine(Length::Px(2)),
                image(),
                Job::QrCode("x".into()),
                invert(false),
                text(&["B"]),
            ];
            assert_golden("fr-out-07-invert", &label(&jobs, &tape_12mm()));
            // exactly the normal image with black and white exchanged
            for job in [text(&["Hg"]), image()] {
                let normal = label(std::slice::from_ref(&job), &tape_12mm());
                let inverted = label(&[invert(true), job], &tape_12mm());
                assert_eq!(inverted, normal.inverted(76));
            }
        }

        #[test]
        fn fr_out_06_no_room_and_image() {
            let mut fonts = SystemFonts::from_paths(Vec::<std::path::PathBuf>::new());
            let mut render = |jobs: &[Job], style: &LabelStyle, events: &mut Vec<RenderEvent>| {
                render_label(jobs, style, &mut fonts, &mut OneImage(test_png()), events)
            };
            let error = render(
                &[vmargin("38px:38px"), text(&["x"])],
                &tape_12mm(),
                &mut Vec::new(),
            )
            .unwrap_err();
            assert_eq!(
                error.to_string(),
                "--vmargin of 38 px and 38 px leaves no dot on a tape of 76 px"
            );
            // the cut mark needs no space between the margins
            assert!(
                render(
                    &[vmargin("38px"), Job::Cutmark],
                    &tape_12mm(),
                    &mut Vec::new()
                )
                .is_ok()
            );
            let image = Job::Image {
                path: "x.png".into(),
                scaled: false,
            };
            let small = Job::Image {
                path: "x.png".into(),
                scaled: true,
            };
            let error = render(
                &[vmargin("1px"), image.clone()],
                &tape_12mm(),
                &mut Vec::new(),
            )
            .unwrap_err();
            assert_eq!(
                error.to_string(),
                "image 'x.png' is higher than the space between the --vmargin margins: 100 px, \
                 space 74 px"
            );
            let mut events = Vec::new();
            let forced = LabelStyle {
                force: true,
                ..tape_12mm()
            };
            let clipped = render(&[vmargin("1px"), image], &forced, &mut events)
                .unwrap()
                .unwrap();
            assert_eq!(clipped.height(), 76);
            assert!(matches!(
                events.as_slice(),
                [RenderEvent::ImageClipped(ImageTooHigh {
                    vmargin: true,
                    space: 74,
                    ..
                })]
            ));
            // -I is scaled to the space between the margins
            let scaled = render(&[vmargin("10px"), small], &tape_12mm(), &mut Vec::new())
                .unwrap()
                .unwrap();
            assert_eq!(scaled.height(), 76);
        }

        /// Renders `jobs` with `-f`: the image and the events.
        fn forced(jobs: &[Job], style: &LabelStyle) -> (Bitmap, Vec<RenderEvent>) {
            let mut fonts = SystemFonts::from_paths([concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fonts"
            )]);
            let mut events = Vec::new();
            let image = render_label(
                jobs,
                &LabelStyle {
                    force: true,
                    ..style.clone()
                },
                &mut fonts,
                &mut OneImage(test_png()),
                &mut events,
            )
            .unwrap()
            .unwrap();
            (image, events)
        }

        fn warnings(events: &[RenderEvent]) -> Vec<TextError> {
            events
                .iter()
                .filter_map(|event| match event {
                    RenderEvent::Text(TextEvent::Forced(error)) => Some(error.clone()),
                    _ => None,
                })
                .collect()
        }

        #[test]
        fn fr_cli_14_text_too_large() {
            // a fixed size too large: placed by --valign and clipped, with a warning
            use crate::vertical::VAlign;
            let too_large = TextError::TooLarge {
                size: FontSize::points(30),
                lines: 2,
            };
            for (name, valign) in [
                ("center", VAlign::Center),
                ("top", VAlign::Top),
                ("bottom", VAlign::Bottom),
            ] {
                let style = LabelStyle {
                    font_size: FontSize::points(30),
                    ..vertical_style(&[VerticalSetting::VAlign(valign)], false)
                };
                let jobs = [text(&["Hg", "Hg"])];
                let mut fonts = SystemFonts::from_paths([concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../tests/fonts"
                )]);
                let error = render_label(
                    &jobs,
                    &style,
                    &mut fonts,
                    &mut OneImage(test_png()),
                    &mut Vec::new(),
                )
                .unwrap_err();
                assert_eq!(error, RenderError::Text(too_large.clone()));
                for markdown in [false, true] {
                    let (image, events) = forced(
                        &jobs,
                        &LabelStyle {
                            markdown,
                            ..style.clone()
                        },
                    );
                    assert_eq!(
                        warnings(&events),
                        std::slice::from_ref(&too_large),
                        "{name}"
                    );
                    assert_eq!(image.height(), 76);
                    if !markdown {
                        assert_golden(&format!("fr-cli-14-too-large-{name}"), &image);
                    }
                }
            }
        }

        #[test]
        fn fr_cli_14_overlap() {
            // overlapping lines and a rule over a line: drawn, with a warning each
            let style = vertical_style(
                &[VerticalSetting::Spacing(Some(crate::LineSpacing::MIN))],
                false,
            );
            let (_, events) = forced(&[text(&["gjp", "ÄÖÜ"])], &style);
            assert_eq!(
                warnings(&events),
                [TextError::LinesOverlap {
                    first: 1,
                    second: 2
                }]
            );
            let cap = LabelStyle {
                font_size: FontSize::points(16),
                ..vertical_style(&[VerticalSetting::VBox(crate::VBox::Cap)], true)
            };
            let (_, events) = forced(&[text(&["Hg", "---", "Äb"])], &cap);
            assert!(
                warnings(&events).contains(&TextError::RuleOverlaps { line: 1 }),
                "{events:?}"
            );
        }

        #[test]
        fn fr_cli_14_cap_at_the_smallest_size() {
            // `cap` does not fit even at 4 pt: an error without -f, 4 pt and clipped with it;
            // -f does not change the automatic size otherwise
            let style = LabelStyle {
                print_width: 8,
                ..vertical_style(&[VerticalSetting::VBox(crate::VBox::Cap)], false)
            };
            let jobs = [text(&["Äg"])];
            let mut fonts = SystemFonts::from_paths([concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fonts"
            )]);
            let error = render_label(
                &jobs,
                &style,
                &mut fonts,
                &mut OneImage(test_png()),
                &mut Vec::new(),
            )
            .unwrap_err();
            assert_eq!(error, RenderError::Text(TextError::FontSizeNotFound));
            let (image, events) = forced(&jobs, &style);
            assert_eq!(image.height(), 8);
            assert!(
                events.contains(&RenderEvent::Text(TextEvent::ChoosingFontSize(
                    FontSize::points(4)
                )))
            );
            assert!(
                matches!(warnings(&events)[..], [TextError::TooLarge { .. }]),
                "{events:?}"
            );
            let fits = vertical_style(&[], false);
            assert_eq!(
                forced(&[text(&["Hallo"])], &fits).0,
                label(&[text(&["Hallo"])], &fits)
            );
        }

        #[test]
        fn fr_txt_07_overlap() {
            let style = vertical_style(
                &[VerticalSetting::Spacing(Some(crate::LineSpacing::MIN))],
                false,
            );
            let mut fonts = SystemFonts::from_paths([concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fonts"
            )]);
            for markdown in [false, true] {
                let error = render_label(
                    &[text(&["gjp", "ÄÖÜ"])],
                    &LabelStyle {
                        markdown,
                        ..style.clone()
                    },
                    &mut fonts,
                    &mut OneImage(test_png()),
                    &mut Vec::new(),
                )
                .unwrap_err();
                assert_eq!(error.to_string(), "lines 1 and 2 overlap");
            }
        }

        #[test]
        fn fr_qr_01_ecc_h() {
            let style = LabelStyle {
                qr_ecc: QrEcc::H,
                ..tape_12mm()
            };
            assert_golden(
                "fr-qr-01-ecc-h",
                &label(&[Job::QrCode("https://example.ch".into())], &style),
            );
        }
    }
}
