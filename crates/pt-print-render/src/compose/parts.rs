// SPDX-License-Identifier: GPL-3.0-only
//! The parts of a label in order, with the frames around them (FR-OUT-01, FR-OUT-09).

use super::elements::{Element, PrintCommand};
use super::message::RenderError;
use super::style::{LabelStyle, Margins};
use crate::bitmap::Bitmap;
use crate::contents::Contents;
use crate::frame::Frame;
use crate::job::{Job, Overlay};
use crate::settings::LayoutMode;
use crate::text::Align;

/// A drawn print command, or several on top of each other.
pub(super) struct Drawn {
    /// Black on white, with the rows beyond the edges of the tape (FR-OUT-08).
    pub(super) image: Bitmap,
    pub(super) contents: Contents,
}

impl Drawn {
    /// The `layers` of an element on top of each other, from the lowest one on: as long as the
    /// longest, the shorter ones at their place along the tape (FR-OUT-10, Q-259).
    pub(super) fn joined(layers: Vec<(Self, Overlay, Align)>) -> Self {
        let images = || layers.iter().map(|(drawn, ..)| &drawn.image);
        let width = images().map(Bitmap::width).max().unwrap_or(0);
        let height = images().map(Bitmap::height).max().unwrap_or(0);
        let mut image = Bitmap::new(width, height);
        let mut contents = Contents::default();
        for (drawn, ink, place) in layers {
            let start = place.offset(width - drawn.image.width());
            image.paint(&drawn.image, start, 0, ink == Overlay::Black);
            contents.append(drawn.contents, start);
        }
        Self { image, contents }
    }
}

/// A part of the label: an element, or the space for the line of a frame.
pub(super) struct Part {
    image: Bitmap,
    /// Whether the ground is black (FR-OUT-07).
    inverted: bool,
    /// `--vmargin`, for the preview.
    pub(super) margins: Margins,
}

/// The parts of a label in order, with the frames around them (FR-OUT-01, FR-OUT-09).
#[derive(Default)]
pub(super) struct Parts {
    pub(super) print_width: u32,
    pub(super) overlap: u32,
    pub(super) list: Vec<Part>,
    /// What the parts contain, for the preview.
    pub(super) contents: Contents,
    /// `--vmargin` of the next parts, top and bottom.
    pub(super) vmargin: (u32, u32),
    /// Finished frames with their first column and their width.
    pub(super) frames: Vec<(Frame, u32, u32)>,
    /// The frame around the following parts with its first column.
    pub(super) open: Option<(Frame, u32)>,
}

impl Parts {
    /// The frame around the next element.
    pub(super) fn start_element(
        &mut self,
        element: &Element<'_>,
    ) -> Result<Option<Frame>, RenderError> {
        let PrintCommand { job, style, .. } = &element.base;
        // The cut mark keeps the whole width of the tape (FR-OUT-06).
        self.vmargin = if matches!(job, Job::Cutmark) {
            (0, 0)
        } else {
            style.margins()
        };
        self.frame_for(job, style, element.is_inverted())
    }

    /// The drawn element, white on black with `inverted` (FR-OUT-07).
    pub(super) fn push_element(&mut self, Drawn { image, contents }: Drawn, inverted: bool) {
        self.contents.append(contents, self.width());
        let image = if inverted {
            image.inverted(self.print_width + 2 * self.overlap)
        } else {
            image
        };
        self.push(image, inverted);
    }

    fn push(&mut self, image: Bitmap, inverted: bool) {
        let (top, bottom) = self.vmargin;
        let margins = Margins {
            width: image.width(),
            top,
            bottom,
        };
        self.list.push(Part {
            image,
            inverted,
            margins,
        });
    }

    fn width(&self) -> u32 {
        self.list.iter().map(|part| part.image.width()).sum()
    }

    /// The frame around `job`, opened before it if none is open: one around all jobs up to
    /// `--no-frame`; a flag ends it and has frames of its own (FR-OUT-09). `inverted`: the ground
    /// of the job, which goes on up to the edge of the frame.
    fn frame_for(
        &mut self,
        job: &Job,
        style: &LabelStyle,
        inverted: bool,
    ) -> Result<Option<Frame>, RenderError> {
        let settings = &style.settings;
        let Some(frame_style) = settings.frame else {
            return Ok(None);
        };
        let flag = matches!(settings.layout_mode(), LayoutMode::Flag { .. })
            && matches!(job, Job::Text(_));
        if flag {
            self.close_frame();
        }
        if let Some((frame, _)) = self.open {
            return Ok(Some(frame));
        }
        let (top, bottom) = style.margins();
        let space = style.space(top, bottom)?;
        let stroke = settings.frame_stroke;
        let frame = Frame::new(frame_style, stroke, style.resolution, top, space)?;
        if !flag {
            self.open = Some((frame, self.width()));
            self.push_side(&frame, inverted);
        }
        Ok(Some(frame))
    }

    pub(super) fn close_frame(&mut self) {
        if let Some((frame, start)) = self.open.take() {
            let inverted = self.list.last().is_some_and(|part| part.inverted);
            self.push_side(&frame, inverted);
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
    pub(super) fn label(&mut self) -> Option<Bitmap> {
        self.close_frame();
        let mut label = join_all(self.list.iter().map(|part| &part.image))?;
        let rows = self.print_width + 2 * self.overlap;
        if !self.frames.is_empty() && label.height() < rows {
            // the lower line of a frame without lines at its sides around lower images
            label = label.placed(label.width(), rows, 0, 0);
        }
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
    pub(super) fn ground_is_black(&self, x: u32) -> bool {
        let mut end = 0;
        self.list
            .iter()
            .find(|part| {
                end += part.image.width();
                x < end
            })
            .is_some_and(|part| part.inverted)
    }
}

/// Joins images horizontally; height = highest part, top-aligned (FR-OUT-01).
pub fn join(parts: &[Bitmap]) -> Option<Bitmap> {
    join_all(parts.iter())
}

fn join_all<'a>(parts: impl Iterator<Item = &'a Bitmap> + Clone) -> Option<Bitmap> {
    let width: u32 = parts.clone().map(Bitmap::width).sum();
    let height = parts.clone().map(Bitmap::height).max().unwrap_or(0);
    if width == 0 || height == 0 {
        return None;
    }
    let mut label = Bitmap::new(width, height);
    let mut offset = 0;
    for part in parts {
        label.draw(part, offset, 0);
        offset += part.width();
    }
    Some(label)
}
