// SPDX-License-Identifier: GPL-3.0-only
//! Measuring and drawing text with a face, and the font size for a height (FR-TXT-04, FR-TXT-05).

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use skrifa::instance::{Location, Size};
use skrifa::outline::{
    Engine, HintingInstance, HintingOptions, OutlineGlyphCollection, OutlineGlyphFormat, SmoothMode,
};
use skrifa::raw::TableProvider;
use skrifa::raw::tables::head;
use skrifa::{GlyphId, MetadataProvider};
use swash::shape::cluster::Glyph;
use swash::shape::{Direction as ShapeDirection, ShapeContext};
use swash::text::Script;
use swash::zeno::{Command, Mask, Transform};

use super::MIN_FONT_SIZE;
use super::face::{Face, Ligatures};
use super::glyph::{GlyphMask, outline_commands, widened};
use super::message::TextError;
use crate::bitmap::Bitmap;
use crate::font_size::FontSize;
use crate::line::{self, LineFont};
use crate::numeric::{round_i32, round_i64, round_u32, single};
use crate::resolution::Resolution;
use crate::vertical::Measures;
use crate::{bidi, size_search};

/// Appended to each line for the font size search, so that every line gets the same ascenders
/// and descenders (FR-TXT-04).
pub const MEASURE_SUFFIX: &str = "!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnoprqstuvwxyz{|}~";

/// Safety limit of the automatic search without `--max-font-size`; far above any tape width.
pub(crate) const LARGEST_FONT_SIZE: FontSize = FontSize::points(1000);

/// Default of `--text-threshold`: coverage in percent from which a dot of text is black, as libgd
/// (8 levels, black from level 4, FR-TXT-06).
pub const DEFAULT_TEXT_THRESHOLD: u8 = 44;

/// Default of `--text-threshold` in high resolution: lower, so that text keeps about the weight of
/// the normal resolution (FR-TXT-06, provisional until device test T2).
pub const DEFAULT_TEXT_THRESHOLD_HIGH_RESOLUTION: u8 = 36;

/// Largest `--text-threshold` (FR-TXT-06).
pub const MAX_TEXT_THRESHOLD: u8 = 100;

/// Character whose top edge is the cap height of `--vbox cap` (FR-TXT-07).
const CAP_REFERENCE: &str = "H";

/// Character whose bottom edge defines the baseline (FR-TXT-05).
const BASELINE_REFERENCE: &str = "z";

/// Bounding rectangle of the inked pixels relative to the baseline origin (y down). Without ink
/// there is none (D16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextBox {
    /// Leftmost pixel column.
    pub left: i32,
    /// Topmost pixel row (negative above the baseline).
    pub top: i32,
    /// One past the rightmost column.
    pub right: i32,
    /// One past the lowest row.
    pub bottom: i32,
}

impl TextBox {
    /// Width (`brect[2] − brect[0]` in libgd).
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    /// Height (`brect[1] − brect[5]` in libgd).
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    /// The rectangle of the dots `dots`.
    pub(crate) fn around(dots: impl IntoIterator<Item = (i32, i32)>) -> Option<Self> {
        dots.into_iter().fold(None, |bounds, (x, y)| {
            Self::join(
                bounds,
                Some(Self {
                    left: x,
                    top: y,
                    right: x + 1,
                    bottom: y + 1,
                }),
            )
        })
    }

    /// The rectangle around both, of which any may have no ink.
    pub(crate) fn join(one: Option<Self>, other: Option<Self>) -> Option<Self> {
        let (Some(a), Some(b)) = (one, other) else {
            return one.or(other);
        };
        Some(Self {
            left: a.left.min(b.left),
            top: a.top.min(b.top),
            right: a.right.max(b.right),
            bottom: a.bottom.max(b.bottom),
        })
    }

    /// Top and bottom of the ink of a line; a line without ink lies on its baseline.
    pub(crate) fn rows(ink: Option<Self>) -> (i64, i64) {
        ink.map_or((0, 0), |ink| (i64::from(ink.top), i64::from(ink.bottom)))
    }
}

/// A face at a size and a resolution: what text is measured and drawn with.
#[derive(Debug, Clone, Copy)]
pub struct SizedFace<'a> {
    pub(crate) face: &'a Face,
    pub(crate) size: FontSize,
    pub(crate) resolution: Resolution,
}

impl Face {
    /// The face at `size` and `resolution`.
    pub fn at(&self, size: FontSize, resolution: Resolution) -> SizedFace<'_> {
        SizedFace {
            face: self,
            size,
            resolution,
        }
    }
}

/// A part of a line in one face and one direction.
struct LinePart<'a> {
    font: SizedFace<'a>,
    text: &'a str,
    ligatures: Ligatures,
    rtl: bool,
    script: Script,
}

/// A glyph of a formula at `px` pixels (FR-TEX-03).
pub(crate) struct FormulaGlyph<'a> {
    pub face: &'a Face,
    pub id: u32,
    pub px: f32,
    /// Strokes of this many em become at least 1 dot thick.
    pub hairline: f32,
}

/// Measures and draws text; keeps the shaping context and the hinting instances.
pub struct TextEngine {
    shape: ShapeContext,
    /// `--text-threshold` in percent; `None`: the default of the resolution (FR-TXT-06).
    threshold: Option<u8>,
    /// Hinting instances by face, weight and pixel size (the font size search measures often).
    hinting: HashMap<HintingKey, Option<HintingInstance>>,
    /// Characters no font has in the texts drawn so far, with the font as chosen, each once.
    missing: Vec<(char, Arc<str>)>,
}

/// Face (data address, index, weight) and pixel size in 1/64 px.
type HintingKey = ((usize, u32, u16), u32);

impl Default for TextEngine {
    fn default() -> Self {
        Self::with_threshold(None)
    }
}

/// The threshold in percent: the given one unchanged, otherwise the default of `resolution`
/// (44, in high resolution 36; FR-TXT-06).
pub fn text_threshold(threshold: Option<u8>, resolution: Resolution) -> u8 {
    threshold.unwrap_or(if resolution.stretch() > 1 {
        DEFAULT_TEXT_THRESHOLD_HIGH_RESOLUTION
    } else {
        DEFAULT_TEXT_THRESHOLD
    })
}

/// Coverage (0–255) from which a dot is black: `round(T · 255 / 100)` with `T` from
/// [`text_threshold`] (FR-TXT-06).
#[allow(clippy::cast_possible_truncation)]
pub fn coverage_threshold(threshold: Option<u8>, resolution: Resolution) -> u8 {
    let percent = u32::from(text_threshold(threshold, resolution).clamp(1, MAX_TEXT_THRESHOLD));
    ((percent * 255 * 2 + 100) / 200) as u8
}

impl std::fmt::Debug for TextEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextEngine").finish_non_exhaustive()
    }
}

/// The pixel size follows the resolution across the tape; along the tape the outlines are
/// scaled by the stretch of the resolution before rasterization (FR-PRN-07).
fn stretch(resolution: Resolution) -> f32 {
    single(resolution.stretch())
}

impl TextEngine {
    /// A new engine with the default threshold.
    pub fn new() -> Self {
        Self::default()
    }

    /// A new engine with `--text-threshold` in percent; `None` for the default of the resolution
    /// (FR-TXT-06).
    pub fn with_threshold(threshold: Option<u8>) -> Self {
        Self {
            shape: ShapeContext::new(),
            threshold,
            hinting: HashMap::new(),
            missing: Vec::new(),
        }
    }

    /// The characters no font has in the texts drawn since the last call, each once per font
    /// (FR-TXT-03, Q-210): [`TextError::NoGlyph`].
    pub(crate) fn take_missing(&mut self) -> Vec<TextError> {
        let missing = std::mem::take(&mut self.missing).into_iter();
        missing
            .map(|(character, font)| TextError::NoGlyph {
                character,
                font: font.to_string(),
            })
            .collect()
    }

    /// Calls `f` with the mask and the pixel origin of every glyph of `text` (FR-TXT-06): lines
    /// are shaped by `swash`, every glyph origin is rounded to a whole dot, the outline is hinted
    /// across the tape and stretched along it. Characters the font lacks come from the embedded
    /// fonts for symbols (Q-213).
    pub(super) fn for_each_glyph(
        &mut self,
        font: SizedFace<'_>,
        text: &str,
        mut f: impl FnMut(&GlyphMask, i32, i32),
    ) {
        let mut pen = 0.0f32;
        let line = font.face;
        for run in &bidi::visual_runs(text, line.direction) {
            let mut parts = line.parts(&run.text);
            if run.rtl {
                parts.reverse();
            }
            for (face, text) in parts {
                let part = LinePart {
                    font: SizedFace { face, ..font },
                    text,
                    ligatures: line.ligatures,
                    rtl: run.rtl,
                    script: run.script,
                };
                self.for_each_glyph_of_part(&part, &mut pen, &mut f);
            }
        }
    }

    /// The glyphs of a part of a line in one face from `pen` on, which moves to its end.
    fn for_each_glyph_of_part(
        &mut self,
        part: &LinePart<'_>,
        pen: &mut f32,
        f: &mut impl FnMut(&GlyphMask, i32, i32),
    ) {
        let SizedFace {
            face,
            size,
            resolution,
        } = part.font;
        let (Some(font), Some(outline_font)) = (face.font_ref(), face.outline_font()) else {
            return;
        };
        let outlines = outline_font.outline_glyphs();
        let px = pixel_size(&outline_font, &outlines, size.to_px(resolution.across));
        let along = stretch(resolution);
        let variations = [("wght", face.weight())];
        let mut glyphs = Vec::new();
        let mut shaper = self
            .shape
            .builder(font)
            .size(px)
            .script(part.script)
            .direction(if part.rtl {
                ShapeDirection::RightToLeft
            } else {
                ShapeDirection::LeftToRight
            })
            .variations(variations.iter().copied())
            .features((part.ligatures == Ligatures::All).then_some(("dlig", 1)))
            .build();
        shaper.add_str(part.text);
        // `swash` keeps the reading order of the clusters also from right to left (FR-EXT-18);
        // within a cluster the glyphs stay in order, for the marks.
        let mut clusters: Vec<Vec<Glyph>> = Vec::new();
        shaper.shape_with(|cluster| clusters.push(cluster.glyphs.to_vec()));
        if part.rtl {
            clusters.reverse();
        }
        for glyph in clusters.into_iter().flatten() {
            glyphs.push((glyph.id, (*pen + glyph.x) * along, glyph.y));
            *pen += glyph.advance;
        }
        let location = outline_font.axes().location(variations.iter().copied());
        let hinting = self.hinting(face, &outlines, px, &location);
        for (id, x, y) in glyphs {
            let Some(outline) = outlines.get(GlyphId::new(u32::from(id))) else {
                continue;
            };
            let Some(commands) = outline_commands(&outline, hinting, px, &location, along) else {
                continue;
            };
            if let Some(mask) = GlyphMask::new(Mask::new(&commands[..]).render()) {
                f(&mask, round_i32(x), -round_i32(y));
            }
        }
    }

    /// The hinting instance of `face` at `px`, made on first use; `None` if it is drawn unhinted.
    fn hinting(
        &mut self,
        face: &Face,
        outlines: &OutlineGlyphCollection<'_>,
        px: f32,
        location: &Location,
    ) -> Option<&HintingInstance> {
        self.hinting
            .entry((face.key(), round_u32(px * 64.0)))
            .or_insert_with(|| hinting_instance(outlines, px, location))
            .as_ref()
    }

    /// The black dots of one glyph of a formula relative to its origin (FR-TEX-03): rasterized as
    /// text.
    pub(crate) fn for_each_dot_of_glyph(
        &mut self,
        glyph: &FormulaGlyph<'_>,
        resolution: Resolution,
        f: impl FnMut(i32, i32),
    ) {
        let &FormulaGlyph {
            face,
            id,
            px,
            hairline,
        } = glyph;
        let Some(font) = face.outline_font() else {
            return;
        };
        let outlines = font.outline_glyphs();
        let Some(outline) = outlines.get(GlyphId::new(id)) else {
            return;
        };
        let px = pixel_size(&font, &outlines, px);
        let location = font.axes().location([("wght", face.weight())]);
        let hinting = self.hinting(face, &outlines, px, &location);
        if let Some(commands) = outline_commands(&outline, hinting, px, &location, 1.0) {
            let hairline = if hairline > 0.0 { hairline * px } else { 1.0 };
            self.for_each_dot_of_outline(&commands, resolution, hairline, f);
        }
    }

    /// The black dots of a filled outline in dots, y up, not stretched yet; strokes of `hairline`
    /// dots become at least 1 dot thick (FR-TEX-03).
    pub(crate) fn for_each_dot_of_outline(
        &self,
        commands: &[Command],
        resolution: Resolution,
        hairline: f32,
        mut f: impl FnMut(i32, i32),
    ) {
        let along = stretch(resolution);
        let mask = if hairline < 1.0 {
            widened(commands, 1.0 - hairline, along)
        } else {
            let transform = Some(Transform::scale(along, 1.0));
            GlyphMask::new(Mask::new(commands).transform(transform).render())
        };
        let threshold = coverage_threshold(self.threshold, resolution);
        if let Some(mask) = mask {
            mask.for_each_dot(threshold, 0, 0, &mut f);
        }
    }

    /// The black dots of every glyph of `text` relative to the baseline origin.
    #[allow(clippy::cast_possible_wrap)]
    fn for_each_dot(&mut self, font: SizedFace<'_>, text: &str, mut f: impl FnMut(i32, i32)) {
        let threshold = coverage_threshold(self.threshold, font.resolution);
        self.for_each_glyph(font, text, |mask, gx, gy| {
            mask.for_each_dot(threshold, gx, gy, &mut f);
        });
    }

    /// Bounding rectangle of the black dots of `text` (libgd `brect`, FR-TXT-06: measured with the
    /// same rasterization as drawn); `None` without a black dot, e.g. for spaces.
    pub fn measure(&mut self, font: SizedFace<'_>, text: &str) -> Option<TextBox> {
        let mut bounds = None;
        self.for_each_dot(font, text, |x, y| {
            bounds = TextBox::join(bounds, TextBox::around([(x, y)]));
        });
        bounds
    }

    /// Right edge of the ink of `text`, 0 without ink.
    pub(crate) fn right_edge(&mut self, font: SizedFace<'_>, text: &str) -> i32 {
        self.measure(font, text).map_or(0, |ink| ink.right)
    }

    /// Draws `text` in black with the baseline origin at (`x`, `y`); no antialiasing.
    pub fn draw(
        &mut self,
        font: SizedFace<'_>,
        text: &str,
        bitmap: &mut Bitmap,
        (x, y): (i32, i32),
    ) {
        for character in font.face.missing(text) {
            let entry = (character, Arc::clone(&font.face.name));
            if !self.missing.contains(&entry) {
                self.missing.push(entry);
            }
        }
        self.for_each_dot(font, text, |dx, dy| {
            bitmap.dot(x + dx, y + dy);
        });
    }

    /// Automatic font size whose measure text fits into `want_px` (FR-TXT-04, see
    /// [`find_size`](Self::find_size)).
    pub fn find_font_size(
        &mut self,
        face: &Face,
        line: &str,
        want_px: i64,
        resolution: Resolution,
    ) -> Option<FontSize> {
        let text = format!("{line}{MEASURE_SUFFIX}");
        self.find_size(
            want_px,
            FontSize::points(MIN_FONT_SIZE),
            LARGEST_FONT_SIZE,
            |engine, size| {
                let (top, bottom) = TextBox::rows(engine.measure(face.at(size, resolution), &text));
                bottom - top
            },
        )
    }

    /// Automatic font size for which `height(size)` is at most `want_px`, in two stages
    /// (FR-TXT-04, FR-MD-06, M9.11): from `min` (`--min-font-size`, default 4 pt) up in whole
    /// points, as the C version, the size N before the first one that is too high; then N.1 …
    /// N.9 in steps of 0.1 pt, the size before the first one that is too high. Only sizes up to
    /// `max` (`--max-font-size`, FR-LAY-03; Q-144 (4): only sizes of this grid). `None` if `min`
    /// is already too high.
    pub fn find_size(
        &mut self,
        want_px: i64,
        min: FontSize,
        max: FontSize,
        mut height: impl FnMut(&mut Self, FontSize) -> i64,
    ) -> Option<FontSize> {
        size_search::upwards(min, max, |size| height(self, size) <= want_px)
    }

    /// The measures of the font (FR-TXT-07): the normal line spacing N (ascender −
    /// descender + line gap, from the `OS/2` typo metrics if the font sets `USE_TYPO_METRICS`,
    /// otherwise from `hhea`), ascender and descender (rounded px, at the pixel size of
    /// [`measure`](Self::measure)), the top of `H` and the bottom of `z`.
    pub(crate) fn font_measures(&mut self, font: SizedFace<'_>) -> Measures {
        let mut rows = |text| TextBox::rows(self.measure(font, text));
        let SizedFace {
            face,
            size,
            resolution,
        } = font;
        let (cap_top, z_bottom) = (rows(CAP_REFERENCE).0, rows(BASELINE_REFERENCE).1);
        let Some(font) = face.outline_font() else {
            return Measures {
                cap_top,
                z_bottom,
                ..Measures::default()
            };
        };
        let px = pixel_size(&font, &font.outline_glyphs(), size.to_px(resolution.across));
        let location = font.axes().location([("wght", face.weight())]);
        let metrics = font.metrics(Size::new(px), &location);
        Measures {
            normal: round_i64(metrics.ascent - metrics.descent + metrics.leading),
            ascent: round_i64(metrics.ascent),
            descent: round_i64(-metrics.descent),
            cap_top,
            z_bottom,
            ..Measures::default()
        }
    }

    /// The measures of the lines of a block with the fonts `fonts` at the automatic size `size`:
    /// those of their font and of the measuring texts of all lines with the same font and size
    /// (FR-TXT-04, FR-TXT-07, Q-214). `texts` measures the texts of the lines with the given
    /// indices in the given font.
    pub(crate) fn line_measures(
        &mut self,
        fonts: &[&LineFont],
        size: FontSize,
        resolution: Resolution,
        mut texts: impl FnMut(&mut Self, &[usize], SizedFace<'_>) -> Vec<Option<TextBox>>,
    ) -> Vec<Measures> {
        let settings: Vec<_> = fonts.iter().map(|font| Rc::clone(&font.settings)).collect();
        line::by_font(&settings, |same| {
            let font = fonts[same[0]].at(size, resolution);
            let boxes = texts(self, same, font);
            self.font_measures(font)
                .with_measuring_texts(boxes.into_iter().map(TextBox::rows))
        })
    }

    /// Advance of `text` including trailing spaces: width of `text + "|"` minus width of `"|"`
    /// (FR-MD-06).
    pub fn advance(&mut self, font: SizedFace<'_>, text: &str) -> i32 {
        let with_bar = self.right_edge(font, &format!("{text}|"));
        with_bar - self.right_edge(font, "|")
    }

    /// Bounding rectangle of runs in different faces set one after the other; each run starts at
    /// the [`advance`](Self::advance) of the previous ones (FR-MD-06, FR-MD-07).
    pub fn measure_runs(
        &mut self,
        runs: &[(Face, String)],
        size: FontSize,
        resolution: Resolution,
    ) -> Option<TextBox> {
        let mut bounds = None;
        let mut pen = 0;
        for (face, text) in runs {
            let font = face.at(size, resolution);
            let run = self.measure(font, text);
            let moved = |run: TextBox| TextBox {
                left: run.left + pen,
                right: run.right + pen,
                ..run
            };
            bounds = TextBox::join(bounds, run.map(moved));
            pen += self.advance(font, text);
        }
        bounds
    }
}

/// The pixel size of the outlines: TrueType fonts with hinting instructions that demand integer
/// sizes (`head` flags bit 3) are scaled at the rounded size, as `FreeType` does; the automatic
/// hinter keeps the exact size (FR-TXT-06).
pub(super) fn pixel_size(
    font: &skrifa::FontRef<'_>,
    outlines: &OutlineGlyphCollection<'_>,
    px: f32,
) -> f32 {
    let integer = outlines.format() == Some(OutlineGlyphFormat::Glyf)
        && outlines.prefer_interpreter()
        && font
            .head()
            .is_ok_and(|head| head.flags().contains(head::Flags::FORCE_INTEGER_PPEM));
    if integer { px.round() } else { px }
}

/// Hinting instance for normal hinting at `px` (FR-TXT-06); `None` if the font cannot be hinted,
/// it is then drawn unhinted.
fn hinting_instance(
    outlines: &OutlineGlyphCollection<'_>,
    px: f32,
    location: &Location,
) -> Option<HintingInstance> {
    let options = HintingOptions {
        engine: Engine::AutoFallback,
        target: SmoothMode::Normal.into(),
    };
    HintingInstance::new(outlines, Size::new(px), location, options).ok()
}
