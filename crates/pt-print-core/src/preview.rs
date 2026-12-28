// SPDX-License-Identifier: GPL-3.0-only
//! Preview before any output (FR-PRV-01).

use pt_print_protocol::MaximumLength;
use pt_print_render::{Bitmap, Resolution};

use crate::output::{Ports, UseCaseError};
use crate::request::Settings;

/// Shows the image and asks whether to go on (port; the CLI implements it, NFR-14).
pub trait Preview {
    /// Checks that a preview is possible: interactive terminal, graphical environment.
    ///
    /// # Errors
    /// [`PreviewError::NotInteractive`] or [`PreviewError::NoGraphicalEnvironment`].
    fn check(&mut self) -> Result<(), PreviewError>;

    /// Shows the PNG, the length of each label and asks `Print this image? [Y|n]`; `true` if
    /// confirmed.
    ///
    /// # Errors
    /// [`PreviewError::Viewer`] if the image viewer cannot be started.
    fn confirm(&mut self, png: &[u8], lengths: &LabelLengths) -> Result<bool, PreviewError>;

    /// Shows the PNG and the length of each label without a question and returns when the user
    /// closes the preview (Q-191 (1)).
    ///
    /// # Errors
    /// [`PreviewError::Viewer`] if the image viewer cannot be started.
    fn show(&mut self, png: &[u8], lengths: &LabelLengths) -> Result<(), PreviewError>;
}

/// Lengths shown with the preview (FR-PRV-01, Q-97).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelLengths {
    /// Resolution of the labels.
    pub dpi: u32,
    /// Length of each label (section, FR-CUT) in pixels.
    pub sections: Vec<u32>,
    /// Shortest label without blank tape after it, if known (Q-97, Q-103).
    pub minimum: Option<MinimumLength>,
    /// Longest label the printer prints (FR-PRN-06).
    pub maximum: MaximumLength,
    /// Strips of several copies when printing (FR-OUT-05); `None` if every copy is cut.
    pub strips: Option<Strips>,
}

/// Copies printed together without a cut between them (FR-OUT-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strips {
    /// Number of copies.
    pub copies: u32,
    /// Copies per strip; the last strip may have fewer.
    pub size: u32,
}

impl Strips {
    /// The strips of `copies` with `--cut-every`; with several sections every copy is cut
    /// (Q-123 (3)), `0` or a value ≥ `copies` gives one strip.
    pub fn new(copies: u32, cut_every: u32, sections: u32) -> Self {
        let copies = copies.max(1);
        let size = if sections > 1 {
            1
        } else if cut_every == 0 || cut_every >= copies {
            copies
        } else {
            cut_every
        };
        Self { copies, size }
    }

    /// Whether a strip holds more than one copy.
    pub fn several(self) -> bool {
        self.size > 1
    }

    /// Whether the copy `copy` (from 0) is the last one of its strip.
    pub fn ends_strip(self, copy: u32) -> bool {
        (copy + 1).is_multiple_of(self.size) || copy + 1 == self.copies
    }

    /// Number of full strips and the copies of the last, shorter strip (0 if none).
    pub fn counts(self) -> (u32, u32) {
        (self.copies / self.size, self.copies % self.size)
    }
}

impl LabelLengths {
    /// The labels longer than the maximum (FR-PRN-06), in order.
    pub fn too_long(&self) -> impl Iterator<Item = LongLabel> + '_ {
        let several = self.sections.len() > 1;
        self.sections
            .iter()
            .enumerate()
            .filter(|(_, px)| **px > self.maximum.dots)
            .map(move |(index, &px)| LongLabel {
                number: several.then_some(index + 1),
                px,
                dpi: self.dpi,
                maximum: self.maximum,
            })
    }
}

/// A label longer than the printer prints (FR-PRN-06, Q-120).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LongLabel {
    /// Number of the section if there are several (FR-CUT).
    pub number: Option<usize>,
    /// Length in pixels.
    pub px: u32,
    /// Resolution along the tape.
    pub dpi: u32,
    /// The maximum.
    pub maximum: MaximumLength,
}

impl LongLabel {
    /// `label` or `label <n>`.
    pub fn name(&self) -> String {
        self.number
            .map_or_else(|| "label".to_owned(), |number| format!("label {number}"))
    }
}

/// `label is too long: 1043.2 mm (7391 px), the maximum is 1000 mm (7086 px)`.
impl std::fmt::Display for LongLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mm = f64::from(self.px) * 25.4 / f64::from(self.dpi.max(1));
        let of = if self.maximum.heat_shrink {
            "the maximum for heat shrink tube"
        } else {
            "the maximum"
        };
        write!(
            f,
            "{} is too long: {mm:.1} mm ({} px), {of} is {} mm ({} px)",
            self.name(),
            self.px,
            self.maximum.mm(),
            self.maximum.dots
        )
    }
}

/// The shortest label that needs no blank tape after it (Q-97, Q-103).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MinimumLength {
    /// Length of the label in pixels: the minimum tape length minus both margins.
    pub px: u32,
    /// Tape the printer feeds at least, margins included, in hundredths of a millimetre.
    pub tape_cmm: u32,
}

/// Why there is no output after `--preview`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PreviewError {
    /// stdin is not a terminal.
    #[error("--preview requires an interactive terminal")]
    NotInteractive,
    /// Neither `DISPLAY` nor `WAYLAND_DISPLAY` (Q-06).
    #[error("--preview requires a graphical environment")]
    NoGraphicalEnvironment,
    /// The viewer could not be started.
    #[error("cannot open image viewer: {0}")]
    Viewer(String),
    /// Not confirmed (Q-64).
    #[error("aborted")]
    Aborted,
}

/// Checks the environment before any output if `--preview` is set.
pub(crate) fn check(settings: &Settings, ports: &mut Ports<'_>) -> Result<(), UseCaseError> {
    if settings.preview {
        ports.preview.check()?;
    }
    Ok(())
}

/// The image for the viewer: in high resolution every row is doubled, so that it shows the real
/// proportions (FR-PRN-07).
fn viewer_png(label: &Bitmap, resolution: Resolution) -> Result<Vec<u8>, PreviewError> {
    label
        .clone()
        .stretch_across(resolution.stretch())
        .encode_png(Some(Resolution::square(resolution.along)))
        .map_err(|error| PreviewError::Viewer(error.to_string()))
}

/// Only shows the label: the preview without output (Q-190).
pub(crate) fn show(
    label: &Bitmap,
    lengths: &LabelLengths,
    resolution: Resolution,
    ports: &mut Ports<'_>,
) -> Result<(), UseCaseError> {
    let png = viewer_png(label, resolution)?;
    ports.preview.show(&png, lengths)?;
    Ok(())
}

/// Shows the unrotated label if `--preview` is set; error unless confirmed.
pub(crate) fn confirm(
    settings: &Settings,
    label: &Bitmap,
    lengths: &LabelLengths,
    resolution: Resolution,
    ports: &mut Ports<'_>,
) -> Result<(), UseCaseError> {
    if !settings.preview {
        return Ok(());
    }
    let png = viewer_png(label, resolution)?;
    if ports.preview.confirm(&png, lengths)? {
        Ok(())
    } else {
        Err(PreviewError::Aborted.into())
    }
}

/// A [`Preview`] for requests without `--preview`: never asked.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoPreview;

impl Preview for NoPreview {
    fn check(&mut self) -> Result<(), PreviewError> {
        Err(PreviewError::NotInteractive)
    }

    fn confirm(&mut self, _png: &[u8], _lengths: &LabelLengths) -> Result<bool, PreviewError> {
        Err(PreviewError::NotInteractive)
    }

    fn show(&mut self, _png: &[u8], _lengths: &LabelLengths) -> Result<(), PreviewError> {
        Err(PreviewError::NotInteractive)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_out_05_strips() {
        let strips = Strips::new(7, 3, 1);
        assert_eq!((strips.size, strips.counts()), (3, (2, 1)));
        let ends: Vec<_> = (0..7).filter(|&copy| strips.ends_strip(copy)).collect();
        assert_eq!(ends, [2, 5, 6]);
        assert_eq!(Strips::new(7, 0, 1).size, 7);
        assert_eq!(Strips::new(7, 99, 1).size, 7);
        assert!(!Strips::new(7, 1, 1).several());
        // -C decides alone (Q-123 (3)).
        assert!(!Strips::new(7, 3, 2).several());
        assert!(!Strips::new(1, 0, 1).several());
    }
}
