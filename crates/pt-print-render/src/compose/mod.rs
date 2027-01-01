// SPDX-License-Identifier: GPL-3.0-only
//! Rendering a whole label: jobs in order, joined horizontally (FR-OUT-01), middle mark.

mod context;
mod elements;
mod message;
mod parts;
mod rows;
mod style;

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::bitmap::Bitmap;
use crate::contents::{Contents, Notes, Side};
use crate::drawing::{DrawError, DrawStyle};
use crate::font::FontProvider;
use crate::font_size::FontSize;
use crate::frame::Frame;
use crate::image::ImageSource;
use crate::job::{Job, Overlay, TextBlock};
use crate::line::{Line, lines_of};
use crate::literal::plain;
use crate::max_len::Limit;
use crate::qr::{Across, Neighbours, QrError};
use crate::settings::LayoutMode;
use crate::text::{Rendered, Row, TextEngine, TextError, TextEvent, TextStyle, render_text};
use crate::{
    bidi, contents, drawing, flag, image, markdown, marks, math, max_len, qr, rotate, upright, wrap,
};
use elements::{Element, PrintCommand, elements, neighbours};
use parts::{Drawn, Parts};
use rows::{Place, places};

pub(crate) use context::{Attempt, Context, FaceCache};
pub(crate) use message::tolerated;
pub use message::{ImageSpace, ImageTooHigh, MarginTooSmall, RenderError, RenderEvent};
pub use parts::join;
pub use style::{LabelStyle, Margins};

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
    pub font_sizes: BTreeMap<usize, FontSize>,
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
        force: style.force,
        notes: Notes::default(),
    };
    let mut parts = Parts {
        print_width: style.print_width,
        overlap: style.overlap,
        ..Parts::default()
    };
    let mut font_sizes = BTreeMap::new();
    let elements = elements(jobs, style);
    for at in 0..elements.len() {
        draw_element(&mut context, &elements, at, &mut parts, &mut font_sizes)?;
    }
    check_glyphs(&mut context)?;
    Ok(finish(parts, style, font_sizes))
}

/// Draws the element `at` with those on top of it (FR-OUT-10) or below it (FR-OUT-11) and adds it
/// to `parts`.
fn draw_element(
    context: &mut Context<'_>,
    elements: &[Element<'_>],
    at: usize,
    parts: &mut Parts,
    font_sizes: &mut BTreeMap<usize, FontSize>,
) -> Result<(), RenderError> {
    let Some(element) = elements.get(at) else {
        return Ok(());
    };
    // the frame ends where the option stands, one inside of an element behind all of it
    let before = at.checked_sub(1).and_then(|before| elements.get(before));
    if element.base.frame_given || before.is_some_and(Element::changes_frame) {
        parts.close_frame();
    }
    let frame = parts.start_element(element)?;
    let sides = frame.as_ref().is_some_and(Frame::has_sides);
    let around = Around {
        frame,
        neighbours: neighbours(elements, at, sides),
    };
    let places = places(element, around.frame.as_ref())?;
    let commands = std::iter::once((Overlay::Black, &element.base));
    let joined = element.joined.iter();
    let commands = commands.chain(joined.map(|(joint, command)| (joint.ink(), command)));
    let mut layers = Vec::with_capacity(places.len());
    for ((ink, command), place) in commands.zip(&places) {
        context.events.extend(ignored_distribution(command));
        let (drawn, size) = draw_command(context, command, place, &around)?;
        font_sizes.extend(size.map(|size| (command.index, size)));
        layers.push((drawn, ink, command.place));
    }
    parts.push_element(Drawn::joined(layers), element.is_inverted());
    Ok(())
}

/// What surrounds the print commands of an element.
struct Around {
    frame: Option<Frame>,
    /// The neighbours of a QR code.
    neighbours: Neighbours,
}

/// The warning about a `--line-distribution` that `--valign` overrides for a text block
/// (FR-TXT-07, Q-138).
fn ignored_distribution(command: &PrintCommand<'_>) -> Option<RenderEvent> {
    command.job.text()?;
    let (distribution, valign) = command.style.settings.ignored_distribution()?;
    Some(RenderEvent::Text(TextEvent::DistributionIgnored {
        distribution,
        valign,
    }))
}

/// Letters that would print wrong (FR-EXT-18): with `--vertical` those of a joined script, an
/// error, with `-f` a warning; Hebrew vowel points, a warning.
fn check_letters(context: &mut Context<'_>, command: &PrintCommand<'_>) -> Result<(), RenderError> {
    let lines = command.job.text().map_or(&[][..], |block| &block.lines);
    for line in lines.iter().map(|line| plain(line)) {
        if command.style.settings.upright && line.chars().any(bidi::is_joined) {
            context.tolerate(TextError::NotJoined { line: line.clone() })?;
        }
        if bidi::has_vowel_points(&line) {
            let warning = RenderEvent::Text(TextEvent::VowelPoints(line));
            context.events.push(warning);
        }
    }
    Ok(())
}

/// Characters no font has are an error, with `-f` a warning each (FR-TXT-03, FR-CLI-14, Q-210).
fn check_glyphs(context: &mut Context<'_>) -> Result<(), RenderError> {
    for error in context.engine.take_missing() {
        context.tolerate(error)?;
    }
    Ok(())
}

/// The image of one print command, black on white, with the rows beyond the edges of the tape,
/// and its contents; the automatic font size of a text block.
fn draw_command(
    context: &mut Context<'_>,
    command: &PrintCommand<'_>,
    place: &Place,
    around: &Around,
) -> Result<(Drawn, Option<FontSize>), RenderError> {
    let PrintCommand { job, style, .. } = command;
    // the margins of the first row count for the stack
    let own_margins = place.row.is_none_or(|row| row == 0);
    if command.vmargin_given && own_margins && !matches!(job, Job::Cutmark | Job::Pad(_)) {
        style.check_margins(context)?;
    }
    check_letters(context, command)?;
    let margins = place.margins;
    let events = context.events.len();
    context.notes = Notes::default();
    let (image, size) = match job {
        Job::Cutmark => {
            let mark = marks::cutmark(style.print_width);
            (mark.stretch_along(style.resolution.stretch()), None)
        }
        Job::Pad(length) => {
            let length = length.to_px(style.resolution.along).max(1);
            (marks::padding(style.print_width, length), None)
        }
        _ => between_margins(context, job, style, place, around)?,
    };
    // A line goes on beyond the edges of the tape where --vmargin leaves no space (FR-OUT-08).
    let (top, bottom) = margins;
    let line = |margin: u32| matches!(job, Job::VLine(_)) && margin == 0;
    let contents = contents::of_job(
        &style.settings,
        style.align(),
        &image,
        margins,
        context.events.get(events..).unwrap_or_default(),
        std::mem::take(&mut context.notes),
    );
    let image = image.with_overlap(style.overlap, line(top), line(bottom));
    Ok((Drawn { image, contents }, size))
}

/// The label of all parts, with middle mark and mirrored.
fn finish(
    mut parts: Parts,
    style: &LabelStyle,
    font_sizes: BTreeMap<usize, FontSize>,
) -> Option<Label> {
    let label = parts.label();
    let label = if style.middlemark {
        Some(marks::middlemark(
            label,
            style.print_width,
            style.resolution,
            style.overlap,
            |x| parts.ground_is_black(x),
        ))
    } else {
        label
    };
    // FR-OUT-04: the whole label, after the middle mark.
    label.map(|mut image| {
        let mut margins: Vec<Margins> = parts.list.iter().map(|part| part.margins).collect();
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

/// Text, an image, a QR code, a vertical line or a drawing, rendered into the space between the
/// `--vmargin` margins and placed below the top one (FR-OUT-06). `style` carries the alignment and
/// the vertical placement in effect, `place` the space at the top and bottom, with `--frame` up
/// to the content of the frame (FR-OUT-09), with `--below` up to the row (FR-OUT-11). Also the
/// automatic font size of a text block.
fn between_margins(
    context: &mut Context<'_>,
    job: &Job,
    style: &LabelStyle,
    place: &Place,
    around: &Around,
) -> Result<(Bitmap, Option<FontSize>), RenderError> {
    let frame = around.frame.as_ref();
    let (top, bottom) = place.margins;
    let space = style.space(top, bottom)?;
    let inner = LabelStyle {
        print_width: space,
        ..style.clone()
    };
    let part = match job {
        Job::Text(lines) => {
            let margins = (top, bottom);
            let text = text_job(context, lines, &inner, style.print_width, margins, frame)?;
            return Ok((text.bitmap, text.size));
        }
        // Images and QR codes keep their size on the tape (FR-PRN-07).
        Job::Image { path, scaled } => image_job(context, path, *scaled, &inner, place)?,
        Job::QrCode(text) => qr_job(context, text, &inner, place, around.neighbours)?,
        // px count raster lines, as for `--pad` (FR-MRK-04, Q-152 (3)).
        Job::VLine(length) => marks::vline(space, length.to_px(style.resolution.along).max(1)),
        Job::SvgPath(data) => drawing_job(context, data, &inner)?,
        // `draw_command` draws marks and padding over the whole width of the tape, and `elements`
        // makes no print commands of the others
        Job::Cutmark | Job::Pad(_) | Job::Overlay(_) | Job::Below(_) | Job::Setting(_) => {
            return Ok((Bitmap::new(0, 0), None));
        }
    };
    Ok((with_margins(part, top, bottom), None))
}

/// An image (FR-IMG); `style` with the space for it as print width.
fn image_job(
    context: &mut Context<'_>,
    path: &std::path::Path,
    scaled: bool,
    style: &LabelStyle,
    place: &Place,
) -> Result<Bitmap, RenderError> {
    let space = style.print_width;
    let image = image::load(
        context.images,
        path,
        scaled.then_some(space),
        style.settings.image_conversion(),
        style.resolution.stretch(),
    )?;
    let limit = match place.row {
        Some(_) => ImageSpace::Row,
        None if place.margins != (0, 0) => ImageSpace::Margins,
        None => ImageSpace::Tape,
    };
    let image = fit_image(context, image, path, style, limit)?;
    if place.row.is_none() {
        return Ok(image);
    }
    // centered in its row, otherwise at the top (Q-257 (6))
    let above = (space - image.height()) / 2;
    Ok(image.placed(image.width(), space, 0, above))
}

/// A QR code (FR-QR-01); `style` with the space for it as print width.
fn qr_job(
    context: &mut Context<'_>,
    text: &str,
    style: &LabelStyle,
    place: &Place,
    neighbours: Neighbours,
) -> Result<Bitmap, RenderError> {
    let (above, below) = place.white;
    let across = Across {
        space: style.print_width,
        above,
        below,
    };
    let code = qr::render_qr(text, style.qr_ecc, across, neighbours)?;
    context.notes.qr_module = Some(code.module);
    if code.module == 1 {
        context.tolerate_once(QrError::SmallModules {
            dpi: style.resolution.across,
        })?;
    }
    Ok(code.bitmap.stretch_along(style.resolution.stretch()))
}

/// A drawing from SVG path data (FR-EXT-06); `style` with the space for it as print width.
fn drawing_job(
    context: &mut Context<'_>,
    data: &str,
    style: &LabelStyle,
) -> Result<Bitmap, RenderError> {
    let settings = &style.settings;
    let draw = DrawStyle {
        viewbox: settings.draw_viewbox,
        stroke: settings.draw_stroke,
        fill: settings.draw_fill,
        resolution: style.resolution,
        force: style.force,
    };
    let (drawing, outside) = drawing::render_path(data, style.print_width, &draw)?;
    if !outside.is_empty() {
        context.notes.sides = outside;
        context.tolerate(DrawError::Outside(data.to_owned()))?;
    }
    Ok(drawing)
}

/// A text block between the margins (FR-LAY); `style` with the space between them as print width,
/// `print_width` with the margins.
fn text_job(
    context: &mut Context<'_>,
    lines: &TextBlock,
    style: &LabelStyle,
    print_width: u32,
    (top, bottom): (u32, u32),
    frame: Option<&Frame>,
) -> Result<Rendered, RenderError> {
    let lines = lines_of(lines, style);
    let limit = Limit::of(&style.settings);
    let text = match style.settings.layout_mode() {
        LayoutMode::Normal => max_len::within_length(context, &lines, style, limit)?,
        LayoutMode::Rotated(rotation) => {
            rotate::render_rotated(context, &lines, style, rotation, limit)?
        }
        LayoutMode::Vertical(angle) => upright::render_upright(context, &lines, style, angle)?,
        // over the whole width of the tape, with margins of its own
        LayoutMode::Flag { rotated } => {
            let halves = flag::Halves {
                rotated,
                top,
                frame,
            };
            return flag::render_flag(context, &lines, style, print_width, &halves);
        }
    };
    Ok(text.map(|bitmap| with_margins(bitmap, top, bottom)))
}

/// A text block, with `-m` as Markdown, with `--latex` with formulas (FR-TXT, FR-MD, FR-TEX);
/// `limit`: the length that `-W` wraps the lines into (FR-LAY-05); `compact`: as high as the
/// block ([`TextStyle::compact`], FR-LAY-06).
pub(crate) fn text_block(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    limit: Option<Limit>,
    compact: bool,
) -> Result<Rendered, RenderError> {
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
    // V16: `-W` needs a length
    if let (true, Some(limit)) = (style.settings.wrap, limit) {
        return wrap::render_wrapped(context, lines, style, limit);
    }
    plain_text(context, lines, style, compact)
}

/// A text block without Markdown, formulas and `-W` (FR-TXT-04, FR-TXT-05, FR-TXT-07).
pub(crate) fn plain_text(
    context: &mut Context<'_>,
    lines: &[Line],
    style: &LabelStyle,
    compact: bool,
) -> Result<Rendered, RenderError> {
    let mut rows = Vec::with_capacity(lines.len());
    for line in lines {
        let mut font = context.line_font(&line.font, style.settings.ligatures)?;
        font.face = font.face.with_direction(line.direction);
        rows.push(Row {
            text: line.text.clone(),
            font,
        });
    }
    let style = TextStyle {
        compact,
        ..style.text_style()
    };
    render_text(context.engine, &rows, &style, context.events)
}

/// `part` with `top` white rows above and `bottom` below it (`--vmargin`, FR-OUT-06). The rows
/// below count too: the label is centred on the print head by its height (FR-PRN-01).
fn with_margins(part: Bitmap, top: u32, bottom: u32) -> Bitmap {
    if top == 0 && bottom == 0 {
        return part;
    }
    part.placed(part.width(), part.height() + top + bottom, 0, top)
}

/// An image higher than the tape, the space between the `--vmargin` margins or its row, is an
/// error, with `-f` it is cut evenly at the top and bottom, an odd pixel at the bottom (FR-IMG-01,
/// FR-CLI-14, FR-OUT-06).
fn fit_image(
    context: &mut Context<'_>,
    image: Bitmap,
    path: &std::path::Path,
    style: &LabelStyle,
    limit: ImageSpace,
) -> Result<Bitmap, RenderError> {
    let (height, print_width) = (image.height(), style.print_width);
    if height <= print_width {
        return Ok(image);
    }
    let too_high = ImageTooHigh {
        path: path.to_owned(),
        height,
        space: print_width,
        limit,
    };
    context.tolerate(RenderError::ImageTooHigh(too_high))?;
    let top = (height - print_width) / 2;
    context.notes.sides = if top > 0 {
        vec![Side::Top, Side::Bottom]
    } else {
        vec![Side::Bottom]
    };
    Ok(image.placed(image.width(), print_width, 0, -i64::from(top)))
}

#[cfg(test)]
mod tests {
    use std::slice::from_ref;

    use super::*;
    use crate::Length;
    use crate::compose::context::load_face;
    use crate::font::{FontError, FontSpec, NamedFont, SystemFonts};
    use crate::frame::FrameStyle;
    use crate::image::FileImageSource;
    use crate::qr::QrEcc;
    use crate::resolution::Resolution;
    use crate::settings::{FontSetting, JobSettings, Setting};
    use crate::text::Align;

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

    #[test]
    fn fr_txt_03_event_for_the_closest_font() {
        let mut events = Vec::new();
        load_face(
            &NamedFont::text("Robot:bold").unwrap(),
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

    /// The messages about a font stay if the block is rendered again in a smaller size.
    #[test]
    fn fr_txt_03_event_for_the_closest_font_with_a_length() {
        let style = LabelStyle {
            print_width: 76,
            ..style()
        }
        .with([Setting::Font(FontSetting::Font("Robot".into()))]);
        let closest = RenderEvent::ClosestFont {
            font: "Robot".into(),
            family: "Roboto".into(),
        };
        for (setting, sizes) in [
            (Setting::MaxLen(Some(Length::mm(100))), 1),
            (Setting::MaxLen(Some(Length::mm(5))), 1),
            (Setting::Rotate(true), 1),
        ] {
            let mut events = Vec::new();
            let jobs = [
                Job::Setting(setting.clone()),
                Job::Text(vec!["Hello".into()].into()),
            ];
            render_label(
                &jobs,
                &style,
                &mut Closest(SystemFonts::default()),
                &mut FileImageSource::new(std::io::empty()),
                &mut events,
            )
            .unwrap();
            let count = |wanted: &dyn Fn(&RenderEvent) -> bool| {
                events.iter().filter(|event| wanted(event)).count()
            };
            assert_eq!(count(&|event| *event == closest), 1, "{setting:?}");
            assert_eq!(count(&RenderEvent::is_font_size), sizes, "{setting:?}");
        }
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

    /// The sizes above the texts in the preview stand where `-a` places the texts (Q-259).
    #[test]
    fn fr_prv_01_sizes_of_an_overlay_placed_by_align() {
        let text = || Job::Text(vec!["A".into()].into());
        let align = |align| Job::Setting(Setting::Align(align));
        let sizes = |jobs: &[Job]| -> Vec<(u32, u32)> {
            let label = render_with_margins(
                jobs,
                &style(),
                &mut SystemFonts::default(),
                &mut FileImageSource::new(std::io::empty()),
                &mut Vec::new(),
            );
            let sizes = label.unwrap().unwrap().contents.sizes;
            sizes.into_iter().map(|(columns, _)| columns).collect()
        };
        let alone = sizes(&[text()]);
        let width = alone[0].1;
        assert!(width > 0 && width < 50);
        let over = || Job::Overlay(Overlay::Black);
        let base = || Job::Pad(Length::Px(100));
        let ends = [
            base(),
            align(Align::Left),
            over(),
            text(),
            align(Align::Right),
            over(),
            text(),
        ];
        assert_eq!(sizes(&ends), [(0, width), (100 - width, 100)]);
        let start = (100 - width) / 2;
        assert_eq!(sizes(&[base(), over(), text()]), [(start, start + width)]);
    }

    /// The contents of a stack for the preview: the text in each row with its size, and the dots
    /// cut off by `-f` at the edges of its row.
    #[test]
    fn fr_prv_01_contents_of_a_stack() {
        let stack = [
            Job::Text(vec!["H".into()].into()),
            Job::Below(None),
            Job::Text(vec!["HHH".into()].into()),
        ];
        let contents = |settings: Vec<Setting>| {
            let style = LabelStyle {
                print_width: 76,
                force: true,
                ..style()
            }
            .with(settings);
            let label = render_with_margins(
                &stack,
                &style,
                &mut SystemFonts::default(),
                &mut FileImageSource::new(std::io::empty()),
                &mut Vec::new(),
            );
            label.unwrap().unwrap().contents
        };
        let fitting = contents(Vec::new());
        let [(first, size), (second, other)] = &fitting.sizes[..] else {
            panic!("{fitting:?}");
        };
        // the same size, the shorter one centered above the longer one: one bracket
        assert!(matches!(size, crate::Size::Font(_)) && size == other);
        let free = second.1 - (first.1 - first.0);
        assert_eq!((second.0, first.0), (0, free / 2));
        assert!(!fitting.clipped && fitting.cuts.is_empty());

        let large = FontSetting::Size(crate::FontSize::points(40));
        let clipped = contents(vec![Setting::Font(large)]);
        assert!(clipped.clipped);
        // rows 0..37 and 39..76
        let mut edges: Vec<(Side, (u32, u32))> = clipped
            .cuts
            .iter()
            .map(|cut| (cut.side, cut.rows))
            .collect();
        edges.dedup();
        assert_eq!(
            edges,
            [
                (Side::Top, (0, 1)),
                (Side::Bottom, (36, 37)),
                (Side::Top, (39, 40)),
                (Side::Bottom, (75, 76)),
            ]
        );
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

    /// The label of `settings` and an image of `rows` black rows, which `-i -` reads.
    fn with_image(rows: u32, settings: &[Setting], style: &LabelStyle) -> Bitmap {
        let png = marks::vline(rows, 30).to_png().unwrap();
        let path = "-".into();
        let settings = settings.iter().cloned().map(Job::Setting);
        let image = Job::Image {
            path,
            scaled: false,
        };
        let label = render_label(
            &settings.chain([image]).collect::<Vec<_>>(),
            style,
            &mut SystemFonts::from_paths(Vec::<std::path::PathBuf>::new()),
            &mut FileImageSource::new(std::io::Cursor::new(png)),
            &mut Vec::new(),
        );
        label.unwrap().unwrap()
    }

    /// The black rows in the column `x`.
    fn black_rows(label: &Bitmap, x: u32) -> Vec<u32> {
        (0..label.height()).filter(|&y| label.get(x, y)).collect()
    }

    #[test]
    fn fr_out_09_frame_around_a_lower_image() {
        // also without lines at the sides the frame is as high as the tape; 2 px, 4 px free
        for frame in [FrameStyle::Lines, FrameStyle::Square] {
            for overlap in [0, 4] {
                let wide = LabelStyle { overlap, ..style() };
                let label = with_image(4, &[Setting::Frame(Some(frame))], &wide);
                let label = label.without_overlap(overlap);
                assert_eq!(label.height(), 20, "{frame:?}");
                let rows = black_rows(&label, label.width() / 2);
                assert_eq!(rows, [0, 1, 6, 7, 8, 9, 18, 19], "{frame:?}");
            }
        }
    }

    #[test]
    fn fr_mrk_03_at_the_edges_of_the_tape_around_a_lower_image() {
        for (overlap, rows) in [(0, 4), (4, 4), (0, 5)] {
            let wide = LabelStyle {
                overlap,
                middlemark: true,
                ..style()
            };
            let label = with_image(rows, &[], &wide).without_overlap(overlap);
            assert_eq!(label.height(), 20);
            // the image stays in the middle of the tape, where it is printed without the mark
            let top = 20 - rows - (10 - rows / 2);
            let image: Vec<u32> = (top..top + rows).collect();
            assert_eq!(black_rows(&label, 1), image);
            let marks = [vec![3, 4, 5], image, vec![16, 17, 18]].concat();
            assert_eq!(black_rows(&label, 15), marks, "{overlap} {rows}");
        }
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
        let margins = Job::Setting(crate::Setting::VMargin(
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
            let margins = Setting::VMargin(crate::Ends::parse(margins).unwrap());
            let jobs = [Job::Setting(margins), Job::VLine(Length::Px(1))];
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
            Job::Setting(Setting::VMargin(crate::Ends::parse("24px:0").unwrap())),
            Job::VLine(Length::Px(1)),
        ];
        assert_eq!(
            render(&jobs, &style).unwrap_err().to_string(),
            "--vmargin of 24 px and 4 px leaves no dot on a tape of 28 px"
        );
    }

    const INVERT: Job = Job::Setting(Setting::Invert(true));
    const NO_INVERT: Job = Job::Setting(Setting::Invert(false));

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
            settings: JobSettings {
                invert: true,
                ..JobSettings::default()
            },
            ..style()
        };
        assert_eq!(columns(&[Job::Pad(Length::Px(3))], &inverted), "###");
    }

    #[test]
    fn fr_out_07_vmargin_is_black() {
        let margins = Job::Setting(Setting::VMargin(crate::Ends::both(Length::Px(3))));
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
        let style = LabelStyle {
            print_width: 76,
            ..style()
        };
        assert_eq!(
            render(&[INVERT, code()], &style).unwrap(),
            render(&[code()], &style).unwrap()
        );
    }

    #[test]
    fn fr_out_08_overlap() {
        let pad = || Job::Pad(Length::Px(2));
        let line = || Job::VLine(Length::Px(1));
        let vmargin = |ends| Job::Setting(Setting::VMargin(ends));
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
                let style = tape_12mm().with([Setting::Align(align)]);
                assert_golden(
                    &format!("fr-txt-05-align-{name}"),
                    &label(&[text(&["Hallo Welt", "x"])], &style),
                );
            }
        }

        #[test]
        fn fr_txt_04_fixed_size_and_style() {
            let style = tape_12mm().with([
                Setting::Font(FontSetting::Font("Roboto:bold:italic".into())),
                Setting::Font(FontSetting::Size(FontSize::points(20))),
            ]);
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
            let normal = label(from_ref(&image), &tape_12mm());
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
                [RenderEvent::Forced(RenderError::ImageTooHigh(
                    ImageTooHigh {
                        path: "x.png".into(),
                        height: 100,
                        space: 76,
                        limit: ImageSpace::Tape,
                    }
                ))]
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
            let style = markdown().with([Setting::Align(Align::Right)]);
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
            let fixed = latex().with([Setting::Font(FontSetting::Size(FontSize::points(25)))]);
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
        fn q_91_alignment_per_block() {
            // Two blocks, the first left (style), the second right: like two labels joined.
            let style = tape_12mm();
            let jobs = [
                text(&["Lang", "x"]),
                Job::Setting(Setting::Align(Align::Right)),
                text(&["Lang", "x"]),
            ];
            let left = label(&[text(&["Lang", "x"])], &style);
            let right = label(
                &[text(&["Lang", "x"])],
                &style.clone().with([Setting::Align(Align::Right)]),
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
                &md.clone().with([Setting::Align(Align::Right)]),
            );
            assert_eq!(
                label(
                    &[
                        Job::Setting(Setting::Align(Align::Right)),
                        text(&["**Lang**", "x"])
                    ],
                    &md
                ),
                md_right
            );
            // An -a without a following text block changes nothing.
            assert_eq!(
                label(
                    &[text(&["a"]), Job::Setting(Setting::Align(Align::Center))],
                    &style
                ),
                label(&[text(&["a"])], &style)
            );
        }

        fn vertical_style(setting: &[Setting], markdown: bool) -> LabelStyle {
            let mut settings = JobSettings::default();
            for setting in setting {
                settings.apply(setting.clone());
            }
            LabelStyle {
                markdown,
                settings,
                ..tape_12mm()
            }
        }

        #[test]
        fn q_212_fonts_of_blocks() {
            let mono = || Job::Setting(Setting::Font(FontSetting::Font("Roboto Mono".into())));
            let size =
                |points| Job::Setting(Setting::Font(FontSetting::Size(FontSize::points(points))));
            let styled = |font: &str, font_size| {
                tape_12mm().with([
                    Setting::Font(FontSetting::Font(font.into())),
                    Setting::Font(FontSetting::Size(font_size)),
                ])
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
                Job::Setting(Setting::Font(FontSetting::Font("Roboto".into()))),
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
            let code = Job::Setting(Setting::Font(FontSetting::CodeFont("Roboto".into())));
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
            let with = |settings: &[Setting], job: Job| {
                let settings = settings.iter().cloned().map(Job::Setting);
                label(&settings.chain([job]).collect::<Vec<_>>(), &wide)
            };
            assert_golden("q-214-title", &with(&[], title()));
            let stack = Setting::Distribution(LineDistribution::Stack);
            assert_golden("q-214-stack", &with(&[stack], title()));
            let length = Setting::MaxLen(Some(Length::Px(200)));
            let long = sized(&[
                ("A long title here", 0),
                ("and a small subtitle below it", 8),
            ]);
            assert_golden("q-214-wrap", &with(&[length, Setting::Wrap(true)], long));
            assert_golden("q-214-rotate", &with(&[Setting::Rotate(true)], title()));
            assert_golden(
                "q-214-vertical",
                &with(&[Setting::Upright(true)], sized(&[("ABC", 0), ("DEF", 8)])),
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
            let mono = tape_12mm().with([Setting::Font(FontSetting::Font("Roboto Mono".into()))]);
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
            let mono =
                tape_12mm().with([Setting::Font(FontSetting::Font("Roboto Mono:bold".into()))]);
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
            let mono = tape_12mm().with([
                Setting::Font(FontSetting::Font("Roboto Mono".into())),
                Setting::Font(FontSetting::Size(FontSize::points(12))),
            ]);
            let roboto = mono
                .clone()
                .with([Setting::Font(FontSetting::Font("Roboto".into()))]);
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
                let upright = Job::Setting(Setting::Upright(upright));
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
                let fixed = style
                    .clone()
                    .with([Setting::Font(FontSetting::Size(FontSize::points(12)))]);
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
            let all = Setting::Ligatures(Ligatures::All);
            let differs = |lines: &[&str], settings: &[Setting], markdown: bool| {
                let code_font = |settings: &[Setting]| {
                    vertical_style(settings, markdown)
                        .with([Setting::Font(FontSetting::CodeFont("Roboto".into()))])
                };
                let with = [settings, from_ref(&all)].concat();
                label(&[text(lines)], &code_font(settings))
                    != label(&[text(lines)], &code_font(&with))
            };
            let max = Setting::MaxLen(Some(crate::Length::mm(30)));
            assert!(differs(&["Stoff"], &[], false));
            assert!(!differs(&["Stab"], &[], false));
            assert!(differs(
                &["Stoff Stoff"],
                &[Setting::Wrap(true), max],
                false
            ));
            assert!(differs(&["Stoff"], &[Setting::Rotate(true)], false));
            assert!(differs(&["**Stoff**"], &[], true));
            assert!(differs(&["`Stoff`"], &[], true));
            assert!(!differs(&["f**f**"], &[], true));
            assert!(!differs(&["Stoff"], &[Setting::Upright(true)], false));
        }

        #[test]
        fn fr_txt_07_distributions() {
            use crate::vertical::{LineDistribution as D, VAlign as V};
            let lines = text(&["Hxg", "Abc"]);
            for (name, settings) in [
                ("evenly", vec![Setting::Distribution(D::Evenly)]),
                ("between", vec![Setting::Distribution(D::Between)]),
                ("stack", vec![Setting::Distribution(D::Stack)]),
                (
                    "stack-top",
                    vec![Setting::Distribution(D::Stack), Setting::VAlign(V::Top)],
                ),
                (
                    "stack-bottom-spacing",
                    vec![
                        Setting::Distribution(D::Stack),
                        Setting::VAlign(V::Bottom),
                        Setting::Spacing(crate::LineSpacing::parse("0.9")),
                    ],
                ),
                ("around-gap", vec![Setting::Gap(Some(crate::Length::Px(6)))]),
            ] {
                assert_golden(
                    &format!("fr-txt-07-{name}"),
                    &label(from_ref(&lines), &vertical_style(&settings, false)),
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
                    &vertical_style(&[Setting::Distribution(D::Between)], true),
                ),
            );
            assert_golden(
                "fr-txt-07-markdown-stack-image",
                &label_with(
                    &[text(&["![a](x.png) Logo", "---", "zwei"])],
                    &vertical_style(&[Setting::Distribution(D::Stack)], true),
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
                        &[Setting::Distribution(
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
            let stack = Setting::Distribution(D::Stack);
            let top = Setting::VAlign(V::Top);
            let jobs = [
                text(&["a", "b"]),
                Job::Setting(stack.clone()),
                text(&["a", "b"]),
                Job::Setting(top.clone()),
                text(&["a", "b"]),
            ];
            let parts = [
                label(&[text(&["a", "b"])], &style),
                label(
                    &[text(&["a", "b"])],
                    &vertical_style(from_ref(&stack), false),
                ),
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
                let style = vertical_style(&[Setting::VBox(vbox)], false);
                assert_golden(
                    &format!("fr-txt-07-vbox-{name}"),
                    &label(&[text(&["HHH"]), text(&["Hxg", "Abc"])], &style),
                );
            }
            assert_golden(
                "fr-txt-07-vbox-cap-markdown",
                &label(
                    &[text(&["**Hg**", "---", "Äb"])],
                    &vertical_style(&[Setting::VBox(VBox::Cap)], true),
                ),
            );
            assert_golden(
                "fr-txt-07-vbox-measure-stack",
                &label(
                    &[text(&["Hxg", "Abc"])],
                    &vertical_style(
                        &[
                            Setting::VBox(VBox::Measure),
                            Setting::Distribution(D::Stack),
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
                let style = vertical_style(&[Setting::VBox(vbox)], false)
                    .with([Setting::Font(FontSetting::Size(FontSize::points(20)))]);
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
                        ..vertical_style(&[Setting::VBox(vbox)], false)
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
                    ..vertical_style(&[Setting::VBox(VBox::Measure)], true)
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
                    &vertical_style(&[Setting::VBox(VBox::Cap)], false),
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
        fn chosen_size(lines: &[&str], settings: &[Setting], print_width: u32) -> f64 {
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
            settings: &[Setting],
            change: impl FnOnce(&mut LabelStyle),
        ) -> (Result<Bitmap, String>, Vec<RenderEvent>) {
            let (label, events) = limited_or_none(jobs, settings, change);
            (label.map(Option::unwrap), events)
        }

        /// As [`limited`], `None` if there is nothing to print.
        fn limited_or_none(
            jobs: &[Job],
            settings: &[Setting],
            change: impl FnOnce(&mut LabelStyle),
        ) -> (Result<Option<Bitmap>, String>, Vec<RenderEvent>) {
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
            let max = Setting::MaxLen(Some(crate::Length::mm(20)));
            let jobs = [text(&["Rack 3 Port 12"])];
            for markdown in [false, true] {
                let (label, events) =
                    limited(&jobs, from_ref(&max), |style| style.markdown = markdown);
                let label = label.unwrap();
                // 20 mm at 180 dpi
                assert!(label.width() <= 142, "{}", label.width());
                let size = size_of(&events).unwrap();
                let bigger = FontSize::centi_points(size.as_centi_points() + 10);
                let (wider, _) = limited(&jobs, &[], |style| {
                    style.markdown = markdown;
                    style.settings.fonts.size = bigger;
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
                        Job::Setting(max),
                        text(&["Rack 3", "Port 12"]),
                    ],
                    &tape_12mm(),
                ),
            );
            // images, QR codes and marks are not limited
            let (qr, _) = limited(
                &[Job::QrCode("https://example.ch".into())],
                &[Setting::MaxLen(Some(crate::Length::Px(5)))],
                |_| {},
            );
            assert!(qr.unwrap().width() > 5);
        }

        #[test]
        fn fr_lay_02_too_long() {
            // Q-144 (2): at --min-font-size or with --font-size; -f clips by -a
            let max = Setting::MaxLen(Some(crate::Length::mm(5)));
            let jobs = [text(&["Rack 3 Port 12"])];
            let (error, _) = limited(&jobs, from_ref(&max), |_| {});
            assert_eq!(
                error.unwrap_err(),
                "text 'Rack 3 Port 12' is longer than --max-length: 8.9 mm (63 px), --max-length 5.0 mm \
                 (35 px)"
            );
            let (error, _) = limited(&jobs, from_ref(&max), |style| {
                style.settings.fonts.size = FontSize::points(8);
            });
            assert!(
                error
                    .unwrap_err()
                    .starts_with("text 'Rack 3 Port 12' is longer")
            );
            // the height first (Q-144 (5))
            let (error, _) = limited(
                &[text(&["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"])],
                from_ref(&max),
                |_| {},
            );
            assert_eq!(error.unwrap_err(), "10 lines do not fit on a tape of 76 px");
            let (whole, _) = limited(&jobs, &[], |style| {
                style.settings.fonts.size = FontSize::points(4);
            });
            let whole = whole.unwrap();
            for align in [Align::Left, Align::Center, Align::Right] {
                let (clipped, events) = limited(&jobs, from_ref(&max), |style| {
                    style.force = true;
                    style.settings.align = Some(align);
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
                    RenderEvent::Forced(RenderError::Text(TextError::TooLong { .. }))
                )));
            }
        }

        #[test]
        fn fr_lay_04_fixed_len() {
            // M11.8: limited as --max-length, then padded to exactly the length by -a (Q-145 (4))
            let fixed = |length| Setting::FixedLen(Some(Length::mm(length)));
            let align = |align| Job::Setting(Setting::Align(align));
            assert_golden(
                "fr-lay-04-fixed-len",
                &label(
                    &[
                        Job::Setting(fixed(20)),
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
                    Job::Setting(fixed(20)),
                    Job::Setting(Setting::FixedLen(None)),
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
            let wrap = Setting::Wrap(true);
            let max = |mm| Setting::MaxLen(Some(Length::mm(mm)));
            assert_golden(
                "fr-lay-05-wrap",
                &label(
                    &[
                        Job::Setting(wrap.clone()),
                        Job::Setting(max(30)),
                        text(&["Server Rack Room 3"]),
                        Job::Cutmark,
                        Job::Setting(max(20)),
                        Job::Setting(Setting::Align(Align::Center)),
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
            let (label, events) = limited(
                &[text(&["Server Rack Room 3"])],
                &[wrap.clone(), max(30)],
                |_| {},
            );
            let label = label.unwrap();
            assert!(label.width() <= 213);
            assert_eq!(lines_of(&label), 2);
            assert_eq!(size_of(&events), FontSize::parse("14.3"));
            // larger than without -W
            let (_, plain) = limited(&[text(&["Server Rack Room 3"])], &[max(30)], |_| {});
            assert!(size_of(&plain) < size_of(&events));
            // --fixed-length pads, --font-size takes the fewest lines that fit
            let fixed = Setting::FixedLen(Some(Length::mm(40)));
            let (label, _) = limited(
                &[text(&["Server Rack Room 3"])],
                &[wrap.clone(), fixed],
                |_| {},
            );
            assert_eq!(label.unwrap().width(), 283);
            let (label, _) = limited(
                &[text(&["Server Rack Room 3"])],
                &[wrap, max(30)],
                |style| {
                    style.settings.fonts.size = FontSize::points(8);
                },
            );
            assert_eq!(lines_of(&label.unwrap()), 1);
        }

        #[test]
        fn fr_lay_05_word_too_long() {
            // Q-146 (2): the first word that is too long; -f clips; the height first
            let wrap = Setting::Wrap(true);
            let max = Setting::MaxLen(Some(Length::mm(10)));
            let jobs = [text(&["Hi Kommunikationsverteiler 3"])];
            let (error, _) = limited(&jobs, &[wrap.clone(), max.clone()], |_| {});
            assert_eq!(
                error.unwrap_err(),
                "word 'Kommunikationsverteiler' is longer than --max-length: 15.7 mm (111 px), \
                 --max-length 10.0 mm (71 px)"
            );
            let (clipped, events) = limited(&jobs, &[wrap.clone(), max.clone()], |style| {
                style.force = true;
            });
            assert_eq!(clipped.unwrap().width(), 71);
            assert_eq!(size_of(&events), Some(FontSize::points(4)));
            assert!(events.iter().any(|event| matches!(
                event,
                RenderEvent::Forced(RenderError::Text(TextError::WordTooLong { .. }))
            )));
            let tall: Vec<&str> = vec!["a"; 12];
            let (error, _) = limited(&[text(&tall)], &[wrap.clone(), max.clone()], |_| {});
            assert_eq!(error.unwrap_err(), "12 lines do not fit on a tape of 76 px");
            // every word fits, but the lines they need do not; also with a line in another size
            let words = ["word"; 30].join(" ");
            let (error, _) = limited(&[text(&[&words])], &[wrap.clone(), max.clone()], |_| {});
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
            let rotate = Setting::Rotate(true);
            let angle = Setting::Angle;
            let fixed = |mm| Setting::FixedLen(Some(Length::mm(mm)));
            assert_golden(
                "fr-lay-06-rotate",
                &label(
                    &[
                        Job::Setting(rotate.clone()),
                        text(&["Rack 3"]),
                        Job::Cutmark,
                        Job::Setting(Setting::Align(Align::Center)),
                        text(&["Rack", "3"]),
                        Job::Cutmark,
                        Job::Setting(angle(Angle::ThreeQuarters)),
                        Job::Setting(fixed(20)),
                        Job::Setting(Setting::VAlign(VAlign::Top)),
                        text(&["Rack 3"]),
                        Job::Cutmark,
                        Job::Setting(angle(Angle::Half)),
                        Job::Setting(Setting::FixedLen(None)),
                        text(&["Rack 3"]),
                    ],
                    &tape_12mm(),
                ),
            );
            let jobs = [text(&["Rack 3", "Port"])];
            let (quarter, events) = limited(&jobs, from_ref(&rotate), |_| {});
            let quarter = quarter.unwrap();
            assert_eq!(quarter.height(), 76);
            // the largest size of the grid: 0.1 pt more does not fit across the tape
            let size = size_of(&events).unwrap();
            let larger = FontSize::centi_points(size.as_centi_points() + 10);
            let (error, _) = limited(
                &jobs,
                &[rotate.clone(), Setting::MinFontSize(larger)],
                |_| {},
            );
            assert_eq!(error.unwrap_err(), "could not estimate needed font size");
            // 270 is 90 upside down; 180 is the normal block upside down
            let (three, _) = limited(
                &jobs,
                &[rotate.clone(), angle(Angle::ThreeQuarters)],
                |_| {},
            );
            assert_eq!(three.unwrap(), quarter.rotate_half());
            let (half, _) = limited(&jobs, &[rotate.clone(), angle(Angle::Half)], |_| {});
            let (normal, _) = limited(&jobs, &[], |_| {});
            assert_eq!(half.unwrap(), normal.unwrap().rotate_half());
            // --vmargin stays at the edges of the tape
            let (margins, _) = limited(
                &jobs,
                &[
                    rotate.clone(),
                    Setting::VMargin(crate::Ends::both(Length::Px(10))),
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
                let (label, _) = limited(&jobs, &[rotate.clone(), fixed(20)], |style| {
                    style.resolution = resolution;
                    style.markdown = markdown;
                });
                let label = label.unwrap();
                assert_eq!((label.width(), label.height()), (width, 76));
            }
        }

        #[test]
        fn fr_prn_07_px_count_raster_lines_also_in_turned_blocks() {
            let turned = [Setting::Rotate(true), Setting::Upright(true)];
            let repeat = Setting::RotateRepeat(true);
            let jobs = [text(&["One", "Two", "Six"])];
            let high = |style: &mut LabelStyle| style.resolution = Resolution::high(180);
            let (px, mm) = (Length::Px(200), Length::CentiMm(1411));
            for layout in turned.iter().chain([&repeat]) {
                for (length, dots) in [(px, 200), (mm, 200), (Length::Px(201), 201)] {
                    let max = [layout.clone(), Setting::MaxLen(Some(length))];
                    let label = limited(&jobs, &max, high).0.unwrap();
                    assert!(label.width() <= dots, "{layout:?} {length:?}");
                    let fixed = [layout.clone(), Setting::FixedLen(Some(length))];
                    let label = limited(&jobs, &fixed, high).0.unwrap();
                    assert_eq!(label.width(), dots, "{layout:?} {length:?}");
                    // nothing is cut off at the end
                    if *layout != repeat {
                        let last = (0..76).filter(|&y| label.get(dots - 1, y)).count();
                        assert_eq!(last, 0, "{layout:?} {length:?}");
                    }
                }
                // the same label as with the length in mm
                let of = |length| {
                    let fixed = [layout.clone(), Setting::FixedLen(Some(length))];
                    limited(&jobs, &fixed, high).0.unwrap()
                };
                assert_eq!(of(px), of(mm), "{layout:?}");
            }
            // the message names raster lines of the label
            let max = [turned[0].clone(), Setting::MaxLen(Some(Length::Px(30)))];
            let error = limited(&jobs, &max, high).0.unwrap_err();
            assert!(error.ends_with("--max-length 2.1 mm (30 px)"), "{error}");
        }

        #[test]
        fn fr_lay_02_largest_size_far_below_the_one_without_a_length() {
            let max = Setting::MaxLen(Some(Length::mm(10)));
            let wide = |style: &mut LabelStyle| style.print_width = 200;
            for jobs in [
                [text(&["Hello"])],
                [text(&["Hello", "W"])],
                // the line with a size of its own does not get shorter
                [sized(&[("Hi", 12), ("Hello", 0)])],
            ] {
                let (label, events) = limited(&jobs, from_ref(&max), wide);
                let label = label.unwrap();
                let automatic = |event: &RenderEvent| match event {
                    RenderEvent::Text(TextEvent::ChoosingFontSize(size)) => Some(*size),
                    _ => None,
                };
                let size = events.iter().find_map(automatic).unwrap();
                assert!(label.width() <= 71 && size < FontSize::points(20), "{size}");
                // 0.1 pt more is too long
                let larger = FontSize::centi_points(size.as_centi_points() + 10);
                let settings = [max.clone(), Setting::MinFontSize(larger)];
                assert!(limited(&jobs, &settings, wide).0.is_err(), "{size}");
            }
        }

        #[test]
        fn fr_txt_01_tab_prints_as_a_space() {
            for (settings, markdown, latex) in [
                (vec![], false, false),
                (vec![Setting::Rotate(true)], false, false),
                (vec![Setting::Upright(true)], false, false),
                (vec![], true, false),
                (vec![], false, true),
            ] {
                let of = |tab: &str| {
                    let lines = [
                        format!("Port:{tab}12"),
                        format!("a{tab}{tab}`b`{tab}$x{tab}y$"),
                    ];
                    let jobs = [text(&[&lines[0], &lines[1]])];
                    let label = limited(&jobs, &settings, |style| {
                        (style.markdown, style.latex) = (markdown, latex);
                    });
                    label.0.unwrap()
                };
                assert_eq!(of("\t"), of(" "), "{settings:?} {markdown} {latex}");
                assert_ne!(of("\t"), of(""), "{settings:?} {markdown} {latex}");
            }
        }

        #[test]
        fn fr_lay_06_rotate_with_ink_outside_of_the_boxes() {
            // --vbox cap and font: descenders and high accents have space along the label
            use crate::vertical::VBox;
            let rotate = Setting::Rotate(true);
            let cap = Setting::VBox(VBox::Cap);
            let of = |lines: &[&str], settings: &[Setting]| {
                let (label, events) = limited(&[text(lines)], settings, |_| {});
                (label.unwrap(), size_of(&events).unwrap())
            };
            for word in ["Regal", "Kabel", "gb", "Ägypten"] {
                let (normal, size) = of(&[word], from_ref(&rotate));
                for vbox in [VBox::Cap, VBox::Font] {
                    let settings = [rotate.clone(), Setting::VBox(vbox)];
                    let (label, found) = of(&[word], &settings);
                    assert_eq!(found, size, "{word} {vbox:?}");
                    assert_eq!(label.count_black(), normal.count_black(), "{word} {vbox:?}");
                }
            }
            // as high as the boxes and the ink outside of them: nothing free with `cap`
            let (label, _) = of(&["gb"], &[rotate.clone(), cap.clone()]);
            let (left, right, ..) = ink(&label);
            assert_eq!((left, right), (0, label.width() - 1));
            // at most --max-length with this ink
            for max in 5..12 {
                let max = Setting::MaxLen(Some(Length::mm(max)));
                let (label, _) = of(&["gb", "gb"], &[rotate.clone(), cap.clone(), max.clone()]);
                let Setting::MaxLen(Some(length)) = max else {
                    unreachable!()
                };
                assert!(label.width() <= length.to_px(180));
            }
            // too long also at the smallest size: one message, with -f one warning
            let max = Setting::MaxLen(Some(Length::mm(1)));
            let settings = [rotate.clone(), cap.clone(), max];
            let jobs = [text(&["gb"])];
            let error = limited(&jobs, &settings, |_| {}).0.unwrap_err();
            assert!(
                error.starts_with("text 'gb' is longer than --max-length"),
                "{error}"
            );
            let (label, events) = limited(&jobs, &settings, |style| style.force = true);
            assert_eq!(label.unwrap().width(), 7);
            let forced = |event: &&RenderEvent| matches!(event, RenderEvent::Forced(_));
            assert_eq!(events.iter().filter(forced).count(), 1, "{events:?}");
            // lines that share dots at every size allowed: no message about the width of a tape
            let min = Setting::MinFontSize(FontSize::points(20));
            let (error, _) = limited(&[text(&["gg", "bb"])], &[rotate, cap, min], |_| {});
            assert_eq!(error.unwrap_err(), "could not estimate needed font size");
        }

        #[test]
        fn fr_lay_06_rotate_messages() {
            // Q-147 (2): too long along the length, too wide across the tape; -f clips
            let rotate = Setting::Rotate(true);
            let max = |mm| Setting::MaxLen(Some(Length::mm(mm)));
            let jobs = [text(&["Rack", "3", "Port", "12"])];
            let (label, _) = limited(&jobs, &[rotate.clone(), max(20)], |_| {});
            assert!(label.unwrap().width() <= 142);
            let (error, _) = limited(&jobs, &[rotate.clone(), max(3)], |_| {});
            assert_eq!(
                error.unwrap_err(),
                "text 'Rack' is longer than --max-length: 6.2 mm (44 px), --max-length 3.0 mm (21 px)"
            );
            let (clipped, events) =
                limited(&jobs, &[rotate.clone(), max(3)], |style| style.force = true);
            assert_eq!(clipped.unwrap().width(), 21);
            assert!(events.iter().any(|event| matches!(
                event,
                RenderEvent::Forced(RenderError::Text(TextError::TooLong { .. }))
            )));
            let size = |style: &mut LabelStyle| style.settings.fonts.size = FontSize::points(30);
            let (error, _) = limited(&[text(&["Rack 3"])], from_ref(&rotate), size);
            assert_eq!(error.unwrap_err(), "Font size 30 too large for 1 lines");
            let (clipped, events) = limited(&[text(&["Rack 3"])], from_ref(&rotate), |style| {
                size(style);
                style.force = true;
            });
            assert_eq!(clipped.unwrap().height(), 76);
            assert!(events.iter().any(|event| matches!(
                event,
                RenderEvent::Forced(RenderError::Text(TextError::TooLarge { .. }))
            )));
            // the warning stays when --fixed-length lays the block out again
            let (clipped, events) = limited(
                &[text(&["Rack 3"])],
                &[rotate.clone(), Setting::FixedLen(Some(Length::mm(20)))],
                |style| {
                    size(style);
                    style.force = true;
                },
            );
            assert_eq!(clipped.unwrap().width(), 142);
            assert!(events.iter().any(|event| matches!(
                event,
                RenderEvent::Forced(RenderError::Text(TextError::TooLarge { .. }))
            )));
            let (error, _) = limited(
                &[text(&["Kommunikationsverteiler"])],
                &[rotate, max(3), Setting::MinFontSize(FontSize::points(20))],
                |_| {},
            );
            assert_eq!(error.unwrap_err(), "could not estimate needed font size");
        }

        /// `--vertical` at `--font-size 9` with `settings`, and `-a`.
        fn upright(lines: &[&str], align: Align, settings: &[Setting]) -> Bitmap {
            let settings = [&[Setting::Upright(true)], settings].concat();
            let (label, _) = limited(&[text(lines)], &settings, |style| {
                style.settings.align = Some(align);
                style.settings.fonts.size = FontSize::points(9);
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
            let upright = Setting::Upright(true);
            let spacing = Setting::Spacing(LineSpacing::parse("1.2"));
            let photo = text(&["Vertikal", "01234567890"]);
            let jobs = [
                Job::Setting(upright),
                Job::Setting(Setting::MaxFontSize(Some(FontSize::points(9)))),
                Job::Setting(spacing),
                photo.clone(),
                Job::Cutmark,
                Job::Setting(Setting::Spacing(None)),
                Job::Setting(Setting::Align(Align::Center)),
                photo,
                Job::Cutmark,
                Job::Setting(Setting::Distribution(LineDistribution::Between)),
                Job::Setting(Setting::FixedLen(Some(Length::mm(20)))),
                Job::Setting(Setting::Angle(crate::Angle::ThreeQuarters)),
                text(&["fi p", "A\u{308}g"]),
            ];
            assert_golden("fr-lay-09-vertical", &label(&jobs, &tape_12mm()));
        }

        #[test]
        fn fr_lay_09_align_and_valign() {
            use crate::VAlign;
            // Q-155 (2), (5): -a along the label, --valign across the tape
            let fixed = Setting::FixedLen(Some(Length::mm(30)));
            let block = upright(&["HHHH"], Align::Left, &[]);
            let length = block.width();
            assert_eq!(ink(&block).0, 0, "from the first");
            assert_eq!(ink(&block).1, length - 1, "to the last dot");
            let start = |align| ink(&upright(&["HHHH"], align, from_ref(&fixed))).0;
            assert_eq!(start(Align::Left), 0);
            assert_eq!(start(Align::Center), (213 - length) / 2);
            assert_eq!(start(Align::Right), 213 - length);
            let rows = |valign| {
                let (_, _, top, bottom) =
                    ink(&upright(&["H"], Align::Left, &[Setting::VAlign(valign)]));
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
            let length = |settings: &[Setting]| upright(&["HHHHH"], Align::Left, settings).width();
            let spacing = |factor| Setting::Spacing(LineSpacing::parse(factor));
            let gap = Setting::Gap(Some(Length::Px(3)));
            let one = length(&[spacing("1")]);
            assert_eq!(length(&[spacing("1"), gap]), one + 4 * 3);
            assert!(length(&[spacing("1.2")]) > one);
            assert_eq!(
                length(&[Setting::Distribution(LineDistribution::Stack)]),
                one
            );
            assert!(length(&[Setting::TightLines(true)]) < length(&[]));
            let measure = Setting::VBox(VBox::Measure);
            let (label, _) = limited(
                &[text(&["HHHHH"])],
                &[Setting::Upright(true), measure.clone()],
                |style| {
                    style.settings.fonts.size = FontSize::points(9);
                    style.measure_extra = "ÄÖÜ".into();
                },
            );
            assert!(label.unwrap().width() > length(&[measure]), "Q-141");
            // the rows over the whole --fixed-length
            let fixed = Setting::FixedLen(Some(Length::mm(40)));
            for vbox in [VBox::Ink, VBox::Cap] {
                let between = Setting::Distribution(LineDistribution::Between);
                let settings = [fixed.clone(), between, Setting::VBox(vbox)];
                let label = upright(&["ÄHHp"], Align::Left, &settings);
                let (first, last, ..) = ink(&label);
                assert!(first <= 8 && last >= 283 - 12, "{vbox:?} {first} {last}");
            }
            let height = |gap| {
                let (_, _, top, bottom) = ink(&upright(
                    &["H", "H"],
                    Align::Left,
                    &[Setting::ColumnGap(gap)],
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
            let upright = Setting::Upright(true);
            let max = |mm| Setting::MaxLen(Some(Length::mm(mm)));
            let jobs = [text(&["Rack", "A12"])];
            let (free, events) = limited(&jobs, from_ref(&upright), |_| {});
            let free_size = size_of(&events).unwrap();
            let (_, _, top, bottom) = ink(&free.unwrap());
            assert!(bottom - top >= 70, "as wide as the tape: {top} {bottom}");
            let (label, events) = limited(&jobs, &[upright.clone(), max(20)], |_| {});
            assert!(label.unwrap().width() <= 142);
            assert!(size_of(&events).unwrap() < free_size);
            let vmargin = Setting::VMargin(crate::Ends::both(Length::Px(10)));
            let (label, _) = limited(&jobs, &[upright.clone(), vmargin], |_| {});
            let (_, _, top, bottom) = ink(&label.unwrap());
            assert!(top >= 10 && bottom < 66, "{top} {bottom}");
            // exactly --fixed-length, also in high resolution
            for (resolution, width) in
                [(Resolution::square(180), 142), (Resolution::high(180), 283)]
            {
                let fixed = Setting::FixedLen(Some(Length::mm(20)));
                let (label, _) = limited(&jobs, &[upright.clone(), fixed], |style| {
                    style.resolution = resolution;
                });
                let label = label.unwrap();
                assert_eq!((label.width(), label.height()), (width, 76));
            }
            let (error, _) = limited(&jobs, &[upright.clone(), max(2)], |_| {});
            let error = error.unwrap_err();
            assert!(
                error.starts_with("text 'Rack' is longer than --max-length: "),
                "{error}"
            );
            let size = |points| {
                move |style: &mut LabelStyle| style.settings.fonts.size = FontSize::points(points)
            };
            let (error, _) = limited(&jobs, from_ref(&upright), size(40));
            assert_eq!(error.unwrap_err(), "Font size 40 too large for 2 lines");
            let gap = Setting::ColumnGap(Some(Length::Px(80)));
            let (error, _) = limited(&jobs, &[upright.clone(), gap], |_| {});
            assert_eq!(error.unwrap_err(), "could not estimate needed font size");
            let half = Setting::Spacing(LineSpacing::parse("0.5"));
            let (error, _) = limited(&jobs, &[upright.clone(), half.clone()], size(12));
            assert_eq!(error.unwrap_err(), "letters 3 and 4 of 'Rack' overlap");
            // -f: warnings, clipped
            let (label, events) = limited(&jobs, &[upright.clone(), half, max(5)], |style| {
                size(40)(style);
                style.force = true;
            });
            let label = label.unwrap();
            assert_eq!((label.width(), label.height()), (35, 76));
            let forced = events
                .iter()
                .filter(|event| matches!(event, RenderEvent::Forced(_)))
                .count();
            assert!(forced >= 3, "{events:?}");
            // nothing to see
            let jobs = [text(&[" "]), Job::Pad(Length::Px(3))];
            let (label, _) = limited(&jobs, &[upright], |_| {});
            assert_eq!(label.unwrap().width(), 3);
        }

        #[test]
        fn fr_lay_06_text_without_ink() {
            // Q-248: no length, as without -r; only --fixed-length gives blank tape. Quick, as no
            // ink limits the size
            use crate::vertical::Angle;
            let mm = |mm| Some(Length::mm(mm));
            let size = |points| Setting::Font(FontSetting::Size(FontSize::points(points)));
            for rotation in [Setting::Rotate(true), Setting::RotateRepeat(true)] {
                for angle in [Angle::Quarter, Angle::Half, Angle::ThreeQuarters] {
                    let with = |job: Job, settings: &[Setting]| {
                        let first = [rotation.clone(), Setting::Angle(angle)];
                        let settings = [&first, settings].concat();
                        let (label, _) = limited_or_none(&[job], &settings, |_| {});
                        label
                            .unwrap()
                            .map(|label| (label.width(), label.count_black()))
                    };
                    for lines in [&[""][..], &[" "], &["", "  "]] {
                        let blank = |settings: &[Setting]| with(text(lines), settings);
                        let case = format!("{rotation:?} {angle:?} {lines:?}");
                        assert_eq!(blank(&[Setting::MaxLen(mm(30))]), None, "{case}");
                        let short = [Setting::MaxLen(mm(1)), size(8)];
                        assert_eq!(blank(&short), None, "{case}");
                        let fixed = blank(&[Setting::FixedLen(mm(30))]);
                        assert_eq!(fixed, Some((213, 0)), "{case}");
                        if rotation == Setting::Rotate(true) {
                            assert_eq!(blank(&[]), None, "{case}");
                            assert_eq!(blank(&[size(20)]), None, "{case}");
                        }
                    }
                }
            }
        }

        #[test]
        fn fr_lay_06_little_ink_is_no_blank_text() {
            // Q-248: a dot without ink at the smallest size is still text
            let rotate = Setting::Rotate(true);
            let min = Setting::MinFontSize(FontSize::points(1));
            let dot = |settings: &[Setting]| {
                let max = Setting::MaxFontSize(Some(FontSize::points(60)));
                let settings = [settings, &[rotate.clone(), max]].concat();
                limited(&[text(&["."])], &settings, |_| {}).0.unwrap()
            };
            assert!(dot(&[]).count_black() > 0);
            assert_eq!(dot(&[min]), dot(&[]));
        }

        #[test]
        fn fr_lay_07_rotate_repeat() {
            // M11.10: the copies continue the line grid (period = lines · P), the last one cut at
            // the length (Q-147 (3))
            use crate::vertical::Angle;
            let repeat = Setting::RotateRepeat(true);
            let max = Setting::MaxLen(Some(Length::mm(40)));
            assert_golden(
                "fr-lay-07-rotate-repeat",
                &label(
                    &[
                        Job::Setting(repeat.clone()),
                        Job::Setting(max.clone()),
                        text(&["Rack 3"]),
                        Job::Cutmark,
                        text(&["Rack", "3"]),
                        Job::Cutmark,
                        Job::Setting(Setting::Angle(Angle::Half)),
                        text(&["Rack 3"]),
                    ],
                    &tape_12mm(),
                ),
            );
            let rotate = Setting::Rotate(true);
            let width = |lines: &[&str]| {
                let (label, _) = limited(&[text(lines)], from_ref(&rotate), |_| {});
                label.unwrap().width()
            };
            let period = width(&["Rack", "3", "Rack", "3"]) - width(&["Rack", "3"]);
            let (label, _) = limited(&[text(&["Rack", "3"])], &[repeat.clone(), max], |_| {});
            let label = label.unwrap();
            assert_eq!(label.width(), 283);
            for x in 0..label.width() - period {
                for y in 0..label.height() {
                    assert_eq!(label.get(x, y), label.get(x + period, y), "{x} {y}");
                }
            }
            // --fixed-length gives the same length
            let fixed = Setting::FixedLen(Some(Length::mm(40)));
            let (same, _) = limited(&[text(&["Rack", "3"])], &[repeat, fixed], |_| {});
            assert_eq!(same.unwrap(), label);
        }

        #[test]
        fn fr_lay_07_copies_smaller_than_one_alone() {
            // --vbox cap: two copies would share dots at the size of one alone (Q-139); the period
            // is that of the smaller size
            use crate::vertical::VBox;
            let cap = Setting::VBox(VBox::Cap);
            let rotate = [Setting::Rotate(true), cap.clone()];
            let (_, events) = limited(&[text(&["gb"])], &rotate, |_| {});
            let alone = size_of(&events).unwrap();
            let max = Setting::MaxLen(Some(Length::mm(40)));
            let repeat = [Setting::RotateRepeat(true), cap, max];
            let (label, events) = limited(&[text(&["gb"])], &repeat, |_| {});
            let (label, size) = (label.unwrap(), size_of(&events).unwrap());
            assert!(size < alone, "{size} {alone}");
            let width = |lines: &[&str]| {
                let largest = [&rotate[..], &[Setting::MaxFontSize(Some(size))]].concat();
                limited(&[text(lines)], &largest, |_| {}).0.unwrap().width()
            };
            let period = width(&["gb", "gb"]) - width(&["gb"]);
            assert_eq!(label.width(), 283);
            // without the first copy, into which no descenders of an earlier one reach
            for x in period..label.width() - period {
                for y in 0..label.height() {
                    assert_eq!(label.get(x, y), label.get(x + period, y), "{x} {y}");
                }
            }
            // no more copies than needed: one warning for each two of them, at 4 pt with -f
            let (label, events) = limited(&[text(&["Ç"])], &repeat, |style| style.force = true);
            assert_eq!(label.unwrap().width(), 283);
            let forced = |event: &&RenderEvent| matches!(event, RenderEvent::Forced(_));
            let warnings = events.iter().filter(forced).count();
            assert!((1..60).contains(&warnings), "{warnings}");
        }

        #[test]
        fn fr_lay_08_flag() {
            // M11.11: the copies in the halves, -a mirrored, fold marks at the inner ends; with
            // -r turned towards the wrap area (Q-148)
            let flag = Setting::Flag(true);
            let max = |mm| Setting::MaxLen(Some(Length::mm(mm)));
            assert_golden(
                "fr-lay-08-flag",
                &label(
                    &[
                        Job::Setting(flag.clone()),
                        Job::Setting(max(50)),
                        text(&["Rack 3"]),
                        Job::Cutmark,
                        Job::Setting(Setting::Align(Align::Right)),
                        Job::Setting(Setting::CableDiameter(Some(Length::mm(4)))),
                        text(&["Rack 3"]),
                        Job::Cutmark,
                        Job::Setting(Setting::Rotate(true)),
                        Job::Setting(Setting::FoldMarks(false)),
                        text(&["Rack", "3"]),
                    ],
                    &tape_12mm(),
                ),
            );
            // exactly the length; the copies the same, mirrored by -a
            let (label, _) = limited(&[text(&["Rack 3"])], &[flag.clone(), max(50)], |_| {});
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
                    flag.clone(),
                    max(50),
                    Setting::VMargin(crate::Ends::both(Length::Px(10))),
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
                    Setting::Rotate(true),
                    Setting::FoldMarks(false),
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
            let flag = Setting::Flag(true);
            let max = |mm| Setting::MaxLen(Some(Length::mm(mm)));
            let (error, _) = limited(
                &[text(&["x"])],
                &[
                    flag.clone(),
                    max(20),
                    Setting::CableDiameter(Some(Length::mm(10))),
                ],
                |_| {},
            );
            assert_eq!(
                error.unwrap_err(),
                "flag label of 20.0 mm (142 px) is too short for a wrap area of 31.5 mm (223 px)"
            );
            let jobs = [text(&["Kommunikation"])];
            let size = |style: &mut LabelStyle| style.settings.fonts.size = FontSize::points(12);
            let (error, _) = limited(&jobs, &[flag.clone(), max(20)], size);
            assert!(
                error
                    .unwrap_err()
                    .starts_with("text 'Kommunikation' is longer than half of the flag: "),
            );
            let (clipped, events) = limited(&jobs, &[flag.clone(), max(20)], |style| {
                size(style);
                style.force = true;
            });
            let clipped = clipped.unwrap();
            assert_eq!(clipped.width(), 142);
            assert!(events.iter().any(|event| matches!(
                event,
                RenderEvent::Forced(RenderError::Text(TextError::TooLong { .. }))
            )));
            // the outer ends keep their ink
            assert!((0..76).any(|y| clipped.get(0, y) || clipped.get(1, y)));
            assert!((0..76).any(|y| clipped.get(141, y) || clipped.get(140, y)));
            // with -r the length of the unrotated block, named along the tape
            let (error, _) = limited(
                &[text(&["a", "b", "c", "d"])],
                &[flag, max(20), Setting::Rotate(true)],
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
            let size = |settings: &[Setting]| size_of(&limited(&jobs, settings, |_| {}).1);
            let pt = |text: &str| FontSize::parse(text).unwrap();
            assert_eq!(
                size(&[Setting::MaxFontSize(Some(pt("9.25")))]),
                Some(pt("9.2"))
            );
            assert_eq!(size(&[Setting::MaxFontSize(Some(pt("9")))]), Some(pt("9")));
            assert_eq!(
                size(&[
                    Setting::MinFontSize(pt("6.55")),
                    Setting::MaxFontSize(Some(pt("9.5")))
                ]),
                Some(pt("9.45"))
            );
            let tall = [text(&["a", "b", "c", "d", "e", "f"])];
            let (error, _) = limited(&tall, &[Setting::MinFontSize(pt("8"))], |_| {});
            assert_eq!(error.unwrap_err(), "6 lines do not fit on a tape of 76 px");
            assert!(limited(&tall, &[], |_| {}).0.is_ok());
            // `none` returns to no limit
            assert_eq!(
                size(&[
                    Setting::MaxFontSize(Some(pt("9"))),
                    Setting::MaxFontSize(None)
                ]),
                size(&[])
            );
        }

        #[test]
        fn fr_txt_07_tight_lines() {
            // M11.6, Q-143: descenders reach down to the capitals of the next line
            use crate::vertical::{LineDistribution as D, VBox};
            let tight = Setting::TightLines(true);
            let lines = ["Hgj", "Agy", "Tpq", "Lyg"];
            assert_golden(
                "fr-txt-07-tight-lines",
                &label(&[text(&lines)], &vertical_style(from_ref(&tight), false)),
            );
            assert_golden(
                "fr-txt-07-tight-lines-stack",
                &label(
                    &[text(&lines)],
                    &vertical_style(&[tight.clone(), Setting::Distribution(D::Stack)], false),
                ),
            );
            assert_golden(
                "fr-txt-07-tight-lines-markdown",
                &label(
                    &[text(&["**Hg**", "Ay"])],
                    &vertical_style(from_ref(&tight), true),
                ),
            );
            // larger on a 128 px tape; never smaller; no effect with `cap`
            assert!(chosen_size(&lines, from_ref(&tight), 128) > chosen_size(&lines, &[], 128));
            assert!(chosen_size(&lines, from_ref(&tight), 76) >= chosen_size(&lines, &[], 76));
            let cap = Setting::VBox(VBox::Cap);
            assert_eq!(
                chosen_size(&lines, &[cap.clone(), tight], 128),
                chosen_size(&lines, &[cap], 128)
            );
        }

        #[test]
        fn fr_txt_07_tight_lines_overlap() {
            // Q-143 (3): the automatic size shrinks until no pixel is inked twice; with
            // --font-size an error
            let tight = Setting::TightLines(true);
            let lines = ["ggjj", "Äg"];
            let plain = ["ggjj", "Hg"];
            assert!(
                chosen_size(&lines, from_ref(&tight), 76)
                    < chosen_size(&plain, from_ref(&tight), 76)
            );
            let mut fonts = SystemFonts::from_paths([concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fonts"
            )]);
            let size = chosen_size(&plain, from_ref(&tight), 76);
            for markdown in [false, true] {
                let error = render_label(
                    &[text(&lines)],
                    &vertical_style(from_ref(&tight), markdown).with([Setting::Font(
                        FontSetting::Size(FontSize::parse(&size.to_string()).unwrap()),
                    )]),
                    &mut fonts,
                    &mut OneImage(test_png()),
                    &mut Vec::new(),
                )
                .unwrap_err();
                assert_eq!(error.to_string(), "lines 1 and 2 overlap");
            }
        }

        fn vmargin(text: &str) -> Job {
            Job::Setting(Setting::VMargin(crate::Ends::parse(text).unwrap()))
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
            let invert = |on| Job::Setting(Setting::Invert(on));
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
                let normal = label(from_ref(&job), &tape_12mm());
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
                [RenderEvent::Forced(RenderError::ImageTooHigh(
                    ImageTooHigh {
                        limit: ImageSpace::Margins,
                        space: 74,
                        ..
                    }
                ))]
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
                    RenderEvent::Forced(RenderError::Text(error)) => Some(error.clone()),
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
                let style = vertical_style(&[Setting::VAlign(valign)], false)
                    .with([Setting::Font(FontSetting::Size(FontSize::points(30)))]);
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
                    assert_eq!(warnings(&events), from_ref(&too_large), "{name}");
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
            let style = vertical_style(&[Setting::Spacing(Some(crate::LineSpacing::MIN))], false);
            let (_, events) = forced(&[text(&["gjp", "ÄÖÜ"])], &style);
            assert_eq!(
                warnings(&events),
                [TextError::LinesOverlap {
                    first: 1,
                    second: 2
                }]
            );
            let cap = vertical_style(&[Setting::VBox(crate::VBox::Cap)], true)
                .with([Setting::Font(FontSetting::Size(FontSize::points(16)))]);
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
                ..vertical_style(&[Setting::VBox(crate::VBox::Cap)], false)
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
            let style = vertical_style(&[Setting::Spacing(Some(crate::LineSpacing::MIN))], false);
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
