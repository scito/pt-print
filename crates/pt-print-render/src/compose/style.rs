// SPDX-License-Identifier: GPL-3.0-only
//! The settings of a label and what follows from them for one job: margins, space and font
//! (FR-OUT-06, FR-CLI-03).

use std::borrow::Cow;

use super::message::{MarginTooSmall, RenderError, RenderEvent};
use crate::font_size::FontSize;
use crate::frame::Frame;
use crate::job::{FontSetting, Job};
use crate::literal::plain;
use crate::qr::QrEcc;
use crate::resolution::Resolution;
use crate::symbol_fonts::SymbolFonts;
use crate::text::{Align, TextStyle};
use crate::vertical::Vertical;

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
    /// that of `--max-font-size` (FR-EXT-08); see [`Label::font_sizes`](super::Label::font_sizes).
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
    pub(super) fn for_job(&self, job: &Job, index: usize) -> Cow<'_, Self> {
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
    pub(super) fn apply_font(&mut self, setting: &FontSetting) {
        match setting {
            FontSetting::Font(font) => self.font.clone_from(font),
            FontSetting::CodeFont(font) => self.code_font.clone_from(font),
            FontSetting::SymbolFonts(fonts) => self.symbol_fonts.clone_from(fonts),
            FontSetting::Size(size) => self.font_size = *size,
        }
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

impl LabelStyle {
    /// A margin other than 0 inside the strip that is not printed is an error, with `-f` a
    /// warning, the same one only once (FR-OUT-06, Q-168).
    pub(super) fn check_margins(&self, events: &mut Vec<RenderEvent>) -> Result<(), RenderError> {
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
    pub(super) fn margins(&self, vertical: &Vertical) -> (u32, u32) {
        let (top, bottom) = vertical.vmargin.to_px(self.resolution.across);
        (
            top.saturating_sub(self.edge),
            bottom.saturating_sub(self.edge),
        )
    }

    /// The margins of a job: `--vmargin`, or up to the content of its `frame` if that is more
    /// (FR-OUT-09).
    pub(super) fn margins_inside(&self, vertical: &Vertical, frame: Option<&Frame>) -> (u32, u32) {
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
    pub(super) fn white_around(
        &self,
        (top, bottom): (u32, u32),
        frame: Option<&Frame>,
    ) -> (u32, u32) {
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
    pub(super) fn space(&self, top: u32, bottom: u32) -> Result<u32, RenderError> {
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
