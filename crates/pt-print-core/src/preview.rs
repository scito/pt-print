// SPDX-License-Identifier: GPL-3.0-only
//! Preview before any output (FR-PRV-01).

use pt_print_protocol::{MaximumLength, TapeInfo};
use pt_print_render::{Label, Piece, Resolution, TapePreview};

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

/// The tape as the header of the preview names it.
#[derive(Debug, Clone)]
pub(crate) struct Tape {
    /// E.g. `12 mm tape`, or the width in pixels.
    pub name: String,
    /// The printer, if known.
    pub model: Option<&'static str>,
    /// The strip at each edge outside the print width, 0 if not known (Q-193 (5)).
    pub edge: u32,
}

impl Tape {
    /// `tape` in the printer `model`.
    pub fn new(tape: Option<&TapeInfo>, heat_shrink: bool, edge: u32) -> Self {
        let kind = if heat_shrink {
            "heat shrink tube"
        } else {
            "tape"
        };
        Self {
            name: tape.map_or_else(
                || "unknown tape".to_owned(),
                |tape| format!("{} mm {kind}", tape.width_mm()),
            ),
            model: None,
            edge,
        }
    }

    /// A tape of which only the print width in pixels is known.
    pub fn of_width(px: u32) -> Self {
        Self {
            name: format!("{px} px wide"),
            model: None,
            edge: 0,
        }
    }
}

/// How the labels lie on the pieces of tape; lengths in dots along the tape.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Pieces {
    /// Margins before and after every label; `None` if not known (Q-193 (6)).
    pub margins: Option<(u32, u32)>,
    /// Blank tape at the start of the first label.
    pub blank_start: u32,
    /// Tape the printer feeds at least for a piece.
    pub minimum: u32,
    /// Copies of the label in one piece (FR-OUT-05).
    pub copies: u32,
    /// Whether the printer cuts before the label; `None` if nothing is printed.
    pub auto_cut: Option<bool>,
    /// `--chain`: no cut after the last label.
    pub open_end: bool,
}

/// The image of the preview (FR-PRV-01).
pub(crate) fn image(
    labels: &[Label],
    tape: &Tape,
    pieces: Pieces,
    resolution: Resolution,
) -> TapePreview {
    let (before, after) = pieces.margins.unwrap_or_default();
    let piece = |(index, label): (usize, &Label)| {
        let blank_before = if index == 0 { pieces.blank_start } else { 0 };
        let length = (before + label.image.width() + after) * pieces.copies.max(1);
        // The blank tape at the start already counts for the minimum (Q-198).
        let cut = !pieces.open_end || index + 1 < labels.len();
        let blank_after = if blank_before == 0 && cut {
            pieces.minimum.saturating_sub(length)
        } else {
            0
        };
        Piece {
            label: label.image.clone(),
            vmargins: label.margins.clone(),
            blank_before,
            before,
            after,
            blank_after,
        }
    };
    let pieces_shown: Vec<Piece> = labels.iter().enumerate().map(piece).collect();
    TapePreview {
        title: title(tape, resolution),
        details: details(&pieces_shown, pieces, resolution),
        resolution,
        edge: tape.edge,
        pieces: pieces_shown,
        open_end: pieces.open_end,
    }
}

/// `12 mm tape · PT-P710BT · 180 dpi`.
fn title(tape: &Tape, resolution: Resolution) -> String {
    let Resolution { across, along } = resolution;
    let mut parts = vec![tape.name.clone()];
    parts.extend(tape.model.map(str::to_owned));
    parts.push(if across == along {
        format!("{across} dpi")
    } else {
        format!("high resolution {across} × {along} dpi")
    });
    parts.join(" · ")
}

/// `1 mm = 7.09 px`, with high resolution across and along the tape.
fn conversion(Resolution { across, along }: Resolution) -> String {
    let factor = |dpi: u32| format!("{:.2} px", f64::from(dpi) / 25.4);
    if across == along {
        format!("1 mm = {}", factor(across))
    } else {
        format!("1 mm = {} across, {} along", factor(across), factor(along))
    }
}

/// Labels named one by one in the header.
const MAX_NAMED_LABELS: usize = 4;

/// The lengths of the labels, where the tape is cut and the conversion from mm to px.
fn details(shown: &[Piece], pieces: Pieces, resolution: Resolution) -> String {
    let length = |piece: &Piece| {
        let px = piece.label.width();
        let mm = f64::from(px) * 25.4 / f64::from(resolution.along.max(1));
        format!("{mm:.1} mm ({px} px)")
    };
    let labels = match shown {
        [piece] => format!("label {}", length(piece)),
        _ if shown.len() > MAX_NAMED_LABELS => format!("{} labels", shown.len()),
        _ => (1..)
            .zip(shown)
            .map(|(number, piece)| format!("label {number}: {}", length(piece)))
            .collect::<Vec<_>>()
            .join(", "),
    };
    let mut parts = vec![labels];
    let mut note = |given: bool, text: &str| {
        if given {
            parts.push(text.to_owned());
        }
    };
    let blank_start = pieces.blank_start > 0;
    note(
        blank_start && pieces.auto_cut == Some(false),
        "no auto cut: blank tape at the start",
    );
    note(
        !blank_start && pieces.auto_cut == Some(false),
        "no auto cut",
    );
    note(pieces.auto_cut == Some(true), "auto cut");
    note(shown.len() > 1, "cut between them (-C)");
    note(
        shown.iter().any(|piece| piece.blank_after > 0),
        "shorter than the minimum, blank tape after it",
    );
    note(pieces.open_end, "--chain: no cut at the end");
    parts.push(conversion(resolution));
    parts.join(" · ")
}

fn encode(image: &TapePreview) -> Result<Vec<u8>, PreviewError> {
    image
        .encode_png()
        .map_err(|error| PreviewError::Viewer(error.to_string()))
}

/// Only shows the labels: the preview without output (Q-190).
pub(crate) fn show(
    image: &TapePreview,
    lengths: &LabelLengths,
    ports: &mut Ports<'_>,
) -> Result<(), UseCaseError> {
    ports.preview.show(&encode(image)?, lengths)?;
    Ok(())
}

/// Shows the labels if `--preview` is set; error unless confirmed.
pub(crate) fn confirm(
    settings: &Settings,
    image: impl FnOnce() -> TapePreview,
    lengths: &LabelLengths,
    ports: &mut Ports<'_>,
) -> Result<(), UseCaseError> {
    if !settings.preview {
        return Ok(());
    }
    if ports.preview.confirm(&encode(&image())?, lengths)? {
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
