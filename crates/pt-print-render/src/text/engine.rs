// SPDX-License-Identifier: GPL-3.0-only
//! Measuring and drawing text with a face, and the font size for a height (FR-TXT-04, FR-TXT-05).

use std::collections::HashMap;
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

use super::face::{Face, Ligatures};
use super::glyph::{GlyphMask, outline_commands, widened};
use super::message::TextError;
use super::{MIN_FONT_SIZE, Row, fonts_of};
use crate::bitmap::Bitmap;
use crate::font_size::FontSize;
use crate::numeric::{round_i32, round_i64, round_u32, single};
use crate::resolution::Resolution;
use crate::vertical::Measures;
use crate::{bidi, line};

/// Appended to each line for the font size search, so that every line gets the same ascenders
/// and descenders (FR-TXT-04).
pub const MEASURE_SUFFIX: &str = "!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnoprqstuvwxyz{|}~";

/// Safety limit of the automatic search in whole points; far above any tape width.
const MAX_FONT_SIZE: u32 = 1000;

/// Step of the second stage of the automatic search: 0.1 pt (FR-TXT-04, M9.11).
pub(super) const SEARCH_STEP: u32 = 10;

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

/// Bounding rectangle of the inked pixels relative to the baseline origin (y down).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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

    pub(crate) fn union(self, other: Self) -> Self {
        if self == Self::default() {
            return other;
        }
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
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
        face: &Face,
        text: &str,
        size: FontSize,
        resolution: Resolution,
        mut f: impl FnMut(&GlyphMask, i32, i32),
    ) {
        let mut pen = 0.0f32;
        let at = (size, resolution);
        if !bidi::needs_order(text, face.direction) {
            let shaping = (face.ligatures, false, Script::Latin);
            for (face, text) in face.parts(text) {
                self.for_each_glyph_of_part(face, text, at, shaping, &mut pen, &mut f);
            }
            return;
        }
        for run in bidi::visual_runs(text, face.direction) {
            let shaping = (face.ligatures, run.rtl, run.script);
            let mut parts = face.parts(&run.text);
            if run.rtl {
                parts.reverse();
            }
            for (face, text) in parts {
                self.for_each_glyph_of_part(face, text, at, shaping, &mut pen, &mut f);
            }
        }
    }

    /// The glyphs of a part of a line in one face from `pen` on, which moves to its end.
    fn for_each_glyph_of_part(
        &mut self,
        face: &Face,
        text: &str,
        (size, resolution): (FontSize, Resolution),
        (ligatures, rtl, script): (Ligatures, bool, Script),
        pen: &mut f32,
        f: &mut impl FnMut(&GlyphMask, i32, i32),
    ) {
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
            .script(script)
            .direction(if rtl {
                ShapeDirection::RightToLeft
            } else {
                ShapeDirection::LeftToRight
            })
            .variations(variations.iter().copied())
            .features((ligatures == Ligatures::All).then_some(("dlig", 1)))
            .build();
        shaper.add_str(text);
        // `swash` keeps the reading order of the clusters also from right to left (FR-EXT-18);
        // within a cluster the glyphs stay in order, for the marks.
        let mut clusters: Vec<Vec<Glyph>> = Vec::new();
        shaper.shape_with(|cluster| clusters.push(cluster.glyphs.to_vec()));
        if rtl {
            clusters.reverse();
        }
        for glyph in clusters.into_iter().flatten() {
            glyphs.push((glyph.id, (*pen + glyph.x) * along, glyph.y));
            *pen += glyph.advance;
        }
        let location = outline_font.axes().location(variations.iter().copied());
        let key = (face.key(), round_u32(px * 64.0));
        let hinting = self
            .hinting
            .entry(key)
            .or_insert_with(|| hinting_instance(&outlines, px, &location))
            .as_ref();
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

    /// The black dots of one glyph at `px` pixels relative to its origin, for formulas
    /// (FR-TEX-03): rasterized as text; strokes of `hairline` em become at least 1 dot thick.
    pub(crate) fn for_each_dot_of_glyph(
        &mut self,
        face: &Face,
        id: u32,
        px: f32,
        resolution: Resolution,
        hairline: f32,
        f: impl FnMut(i32, i32),
    ) {
        let Some(font) = face.outline_font() else {
            return;
        };
        let outlines = font.outline_glyphs();
        let Some(outline) = outlines.get(GlyphId::new(id)) else {
            return;
        };
        let px = pixel_size(&font, &outlines, px);
        let location = font.axes().location([("wght", face.weight())]);
        let key = (face.key(), round_u32(px * 64.0));
        let hinting = self
            .hinting
            .entry(key)
            .or_insert_with(|| hinting_instance(&outlines, px, &location))
            .as_ref();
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
    fn for_each_dot(
        &mut self,
        face: &Face,
        text: &str,
        size: FontSize,
        resolution: Resolution,
        mut f: impl FnMut(i32, i32),
    ) {
        let threshold = coverage_threshold(self.threshold, resolution);
        self.for_each_glyph(face, text, size, resolution, |mask, gx, gy| {
            mask.for_each_dot(threshold, gx, gy, &mut f);
        });
    }

    /// Bounding rectangle of the black dots of `text` at `size` points at `resolution`
    /// (libgd `brect`, FR-TXT-06: measured with the same rasterization as drawn).
    pub fn measure(
        &mut self,
        face: &Face,
        text: &str,
        size: FontSize,
        resolution: Resolution,
    ) -> TextBox {
        let mut bounds = TextBox::default();
        self.for_each_dot(face, text, size, resolution, |x, y| {
            bounds = bounds.union(TextBox {
                left: x,
                top: y,
                right: x + 1,
                bottom: y + 1,
            });
        });
        bounds
    }

    /// Draws `text` in black with the baseline origin at (`x`, `y`); no antialiasing.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        face: &Face,
        bitmap: &mut Bitmap,
        x: i32,
        y: i32,
        text: &str,
        size: FontSize,
        resolution: Resolution,
    ) {
        for character in face.missing(text) {
            let entry = (character, Arc::clone(&face.name));
            if !self.missing.contains(&entry) {
                self.missing.push(entry);
            }
        }
        self.for_each_dot(face, text, size, resolution, |dx, dy| {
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
            None,
            |engine, size| i64::from(engine.measure(face, &text, size, resolution).height()),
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
        max: Option<FontSize>,
        mut height: impl FnMut(&mut Self, FontSize) -> i64,
    ) -> Option<FontSize> {
        let limit = max
            .unwrap_or(FontSize::points(MAX_FONT_SIZE))
            .as_centi_points();
        let mut fits = |engine: &mut Self, size: u32| {
            size <= limit && height(engine, FontSize::centi_points(size)) <= want_px
        };
        let point = FontSize::points(1).as_centi_points();
        let mut found = None;
        let mut size = min.as_centi_points();
        while fits(self, size) {
            found = Some(size);
            size += point;
        }
        let whole = found?;
        for step in 1..point / SEARCH_STEP {
            let size = whole + step * SEARCH_STEP;
            if !fits(self, size) {
                break;
            }
            found = Some(size);
        }
        found.map(FontSize::centi_points)
    }

    /// The measures of the font at `size` (FR-TXT-07): the normal line spacing N (ascender −
    /// descender + line gap, from the `OS/2` typo metrics if the font sets `USE_TYPO_METRICS`,
    /// otherwise from `hhea`), ascender and descender (rounded px, at the pixel size of
    /// [`measure`](Self::measure)), the top of `H` and the bottom of `z`.
    pub(crate) fn font_measures(
        &mut self,
        face: &Face,
        size: FontSize,
        resolution: Resolution,
    ) -> Measures {
        let cap_top = i64::from(self.measure(face, CAP_REFERENCE, size, resolution).top);
        let z_bottom = i64::from(
            self.measure(face, BASELINE_REFERENCE, size, resolution)
                .bottom,
        );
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

    /// The measures of the lines of a block at the automatic size `size`: those of their font and
    /// of the measuring texts `texts` of all lines with the same font and size (FR-TXT-04,
    /// FR-TXT-07, Q-214).
    pub(super) fn measures(
        &mut self,
        rows: &[Row],
        texts: &[String],
        size: FontSize,
        resolution: Resolution,
    ) -> Vec<Measures> {
        line::by_font(&fonts_of(rows), |same| {
            let row = &rows[same[0]];
            let size = row.font.size_at(size);
            let boxes: Vec<(i64, i64)> = same
                .iter()
                .map(|&index| {
                    let bounds = self.measure(&row.face, &texts[index], size, resolution);
                    (i64::from(bounds.top), i64::from(bounds.bottom))
                })
                .collect();
            self.font_measures(&row.face, size, resolution)
                .with_measuring_texts(boxes)
        })
    }

    /// Advance of `text` including trailing spaces: width of `text + "|"` minus width of `"|"`
    /// (FR-MD-06).
    pub fn advance(
        &mut self,
        face: &Face,
        text: &str,
        size: FontSize,
        resolution: Resolution,
    ) -> i32 {
        let with_bar = self
            .measure(face, &format!("{text}|"), size, resolution)
            .right;
        with_bar - self.measure(face, "|", size, resolution).right
    }

    /// Bounding rectangle of runs in different faces set one after the other; each run starts at
    /// the [`advance`](Self::advance) of the previous ones (FR-MD-06, FR-MD-07).
    pub fn measure_runs(
        &mut self,
        runs: &[(Face, String)],
        size: FontSize,
        resolution: Resolution,
    ) -> TextBox {
        let mut bounds = TextBox::default();
        let mut pen = 0;
        for (face, text) in runs {
            let run = self.measure(face, text, size, resolution);
            if run != TextBox::default() {
                bounds = bounds.union(TextBox {
                    left: run.left + pen,
                    right: run.right + pen,
                    ..run
                });
            }
            pen += self.advance(face, text, size, resolution);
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
