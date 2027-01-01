// SPDX-License-Identifier: GPL-3.0-only
//! Preview before any output (FR-PRV-01).

use pt_print_protocol::status::{tape_color, text_color};
use pt_print_protocol::{MaximumLength, TapeInfo};
use pt_print_render::{
    Label, LostLine, Note, Piece, Resolution, Side, Size, TapePreview, mm_and_px, px_per_mm,
    px_to_mm, short_mm,
};

use crate::global::Switch;
use crate::output::{Ports, UseCaseError};
use crate::request::Settings;

/// Shows the image and asks whether to go on (port; the CLI implements it, NFR-14).
pub trait Preview {
    /// Checks that an image can be shown: graphical environment.
    ///
    /// # Errors
    /// [`PreviewError::NoGraphicalEnvironment`].
    fn check(&mut self) -> Result<(), PreviewError>;

    /// Checks that [`Self::confirm`] is possible: interactive terminal, graphical environment.
    ///
    /// # Errors
    /// [`PreviewError::NotInteractive`] or [`PreviewError::NoGraphicalEnvironment`].
    fn check_question(&mut self) -> Result<(), PreviewError>;

    /// Shows the PNG, the length of each label and asks `Print this image? [Y|n]`; `true` if
    /// confirmed.
    ///
    /// # Errors
    /// [`PreviewError::Viewer`] if the image viewer cannot be started.
    fn confirm(&mut self, png: &[u8], lengths: &LabelLengths) -> Result<bool, PreviewError>;

    /// Shows the PNG and the length of each label without a question and returns at once
    /// (Q-238).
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
    /// The labels of a series (FR-EXT-08), of which there may be many.
    pub series: bool,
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
        let of = if self.maximum.heat_shrink {
            "the maximum for heat shrink tube"
        } else {
            "the maximum"
        };
        write!(
            f,
            "{} is too long: {}, {of} is {} mm ({} px)",
            self.name(),
            mm_and_px(self.px, self.dpi),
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

/// Checks before any output that the question of `--preview` is possible, if it is set.
pub(crate) fn check_question(
    settings: &Settings,
    ports: &mut Ports<'_>,
) -> Result<(), UseCaseError> {
    if settings.switches.is_on(Switch::Preview) {
        ports.preview.check_question()?;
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
    /// Colors of text and tape as the printer names them, e.g. `black on white`.
    pub colors: Option<String>,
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
                |tape| format!("{} mm {kind}", tape.width_mm),
            ),
            model: None,
            colors: None,
            edge,
        }
    }

    /// A tape of which only the print width in pixels is known.
    pub fn of_width(px: u32) -> Self {
        Self {
            name: format!("{px} px wide"),
            model: None,
            colors: None,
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
    /// The whole print job; `None` if nothing is printed.
    pub usage: Option<Usage>,
    /// The raster line lost at every cut, in dots after it (FR-PRN-10).
    pub lost: Option<LostLine>,
    /// `--compensate-cut` sends it twice.
    pub compensated: bool,
    /// Only the first labels are shown (FR-EXT-08); `None`: all.
    pub shown: Option<usize>,
}

/// How much tape a print job uses besides its labels (Q-192 (6)).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Usage {
    /// Copies and strips.
    pub strips: Strips,
    /// Blank tape between cutter and print head in dots along the tape; 0 if not known.
    pub blank: u32,
    /// How often it is used: at the start of every job sent to the printer.
    pub blanks: u32,
}

impl Usage {
    /// The pieces of tape without the blank tape at the start: how many of which length in dots.
    fn pieces(self, labels: &[u32], pieces: Pieces) -> Vec<(u32, u64)> {
        // a cut follows, and no blank tape at the start counts for the minimum (Q-198)
        let piece = |length: u64, attached: bool, open: bool| {
            if attached || open {
                length
            } else {
                length.max(u64::from(pieces.minimum))
            }
        };
        let attached = pieces.blank_start > 0;
        let (full, rest) = self.strips.counts();
        let count = full + u32::from(rest > 0);
        let length = |index: u32| -> u64 {
            let first = index == 0 && attached;
            let last = index + 1 == count && pieces.open_end;
            if let [label] = labels {
                let copies = if index < full { self.strips.size } else { rest };
                return piece(u64::from(*label) * u64::from(copies), first, last);
            }
            labels
                .iter()
                .enumerate()
                .map(|(section, label)| {
                    let last = last && section + 1 == labels.len();
                    piece(u64::from(*label), first && section == 0, last)
                })
                .sum()
        };
        // the ones between the first and the last two are equal
        let mut runs: Vec<(u32, u64)> = Vec::new();
        let mut add = |number: u32, length: u64| match runs.last_mut() {
            _ if number == 0 => {}
            Some((count, same)) if *same == length => *count += number,
            _ => runs.push((number, length)),
        };
        if count > 3 {
            add(1, length(0));
            add(count - 3, length(1));
            add(1, length(count - 2));
            add(1, length(count - 1));
        } else {
            (0..count).for_each(|index| add(1, length(index)));
        }
        runs
    }
}

/// The image of the preview (FR-PRV-01); `print_width`: rows of the tape that are printed.
pub(crate) fn image(
    labels: &[Label],
    print_width: u32,
    tape: &Tape,
    pieces: Pieces,
    resolution: Resolution,
) -> TapePreview {
    let (before, after) = pieces.margins.unwrap_or_default();
    let piece = |(index, label): (usize, &Label)| {
        let blank_before = if index == 0 { pieces.blank_start } else { 0 };
        let length = before
            .saturating_add(label.image.width())
            .saturating_add(after)
            .saturating_mul(pieces.copies.max(1));
        // The blank tape at the start already counts for the minimum (Q-198).
        let cut = !pieces.open_end || index + 1 < labels.len();
        let blank_after = if blank_before == 0 && cut {
            pieces.minimum.saturating_sub(length)
        } else {
            0
        };
        Piece {
            label: label.image.clone().centered_across(print_width),
            vmargins: label.margins.clone(),
            blank_before,
            before,
            after,
            blank_after,
            cuts: label.contents.cuts.clone(),
            notes: notes(label, resolution),
            lost: pieces
                .lost
                .filter(|lost| !pieces.compensated && in_label(*lost, before, label.image.width())),
        }
    };
    let mut all: Vec<Piece> = labels.iter().enumerate().map(piece).collect();
    // the header counts all labels, also those that are not shown
    let title = title(tape, used(&all, pieces), resolution);
    let details = details(&all, pieces, resolution);
    let contents = breakdown(used(&all, pieces), resolution.along).unwrap_or_default();
    let shown = pieces.shown.unwrap_or(all.len()).min(all.len());
    let is_part = shown < all.len();
    all.truncate(shown);
    TapePreview {
        title,
        details,
        contents,
        warning: warning(labels),
        resolution,
        edge: tape.edge,
        pieces: all,
        open_end: pieces.open_end && !is_part,
    }
}

/// Whether the lost raster line lies in a label with this margin before it.
fn in_label(lost: LostLine, before: u32, width: u32) -> bool {
    (before..before + width).contains(&lost.at)
}

/// The pieces of tape of the whole print job and its blank tape, as [`Usage::pieces`].
type Used = Option<(Usage, Vec<(u32, u64)>)>;

fn used(shown: &[Piece], pieces: Pieces) -> Used {
    let usage = pieces.usage?;
    let labels: Vec<u32> = shown
        .iter()
        .map(|piece| piece.before + piece.label.width() + piece.after)
        .collect();
    Some((usage, usage.pieces(&labels, pieces)))
}

/// `dots` in mm with one decimal, without `.0`.
#[allow(clippy::cast_precision_loss)] // lengths of tape
fn mm(dots: u64, dpi: u32) -> String {
    short_mm(dots as f64, dpi)
}

/// `black on white`; `None` if the printer does not name both colors.
pub(crate) fn colors(text: u8, tape: u8) -> Option<String> {
    let (text, tape) = (text_color(text).plain?, tape_color(tape).plain?);
    Some(format!("{text} on {tape}"))
}

/// `12 mm tape, black on white · PT-P710BT · 180 dpi · tape used 210 mm`.
fn title(tape: &Tape, used: Used, resolution: Resolution) -> String {
    let Resolution { across, along } = resolution;
    let mut parts = vec![match &tape.colors {
        Some(colors) => format!("{}, {colors}", tape.name),
        None => tape.name.clone(),
    }];
    parts.extend(tape.model.map(str::to_owned));
    parts.push(if across == along {
        format!("{across} dpi")
    } else {
        format!("high resolution {across} × {along} dpi")
    });
    if let Some((usage, pieces)) = used {
        let blank = u64::from(usage.blank) * u64::from(usage.blanks);
        let labels: u64 = pieces.iter().map(|(n, dots)| u64::from(*n) * dots).sum();
        parts.push(format!("tape used {} mm", mm(blank + labels, along)));
    }
    parts.join(" · ")
}

/// `1 mm = 7.09 px`, with high resolution across and along the tape.
fn conversion(Resolution { across, along }: Resolution) -> String {
    let factor = |dpi: u32| format!("{:.2} px", px_per_mm(dpi));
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
    let length = |piece: &Piece| mm_and_px(piece.label.width(), resolution.along);
    let labels = match shown {
        [piece] => format!("label {}", length(piece)),
        _ => match pieces.shown.filter(|&first| first < shown.len()) {
            Some(first) => format!("{} labels, the first {first} shown", shown.len()),
            None if shown.len() > MAX_NAMED_LABELS => format!("{} labels", shown.len()),
            None => (1..)
                .zip(shown)
                .map(|(number, piece)| format!("label {number}: {}", length(piece)))
                .collect::<Vec<_>>()
                .join(", "),
        },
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
    let compensated = pieces.compensated
        && pieces.lost.is_some_and(|lost| {
            let mut pieces = shown.iter();
            pieces.any(|piece| in_label(lost, piece.before, piece.label.width()))
        });
    note(pieces.auto_cut == Some(true) && !compensated, "auto cut");
    note(compensated, "auto cut, lost line compensated");
    let cut = if pieces.shown.is_some() {
        "cut between them"
    } else {
        "cut between them (-C)"
    };
    note(shown.len() > 1, cut);
    note(
        shown.iter().any(|piece| piece.blank_after > 0),
        "shorter than the minimum, blank tape after it",
    );
    note(pieces.open_end, "--chain: no cut at the end");
    parts.push(conversion(resolution));
    parts.join(" · ")
}

/// The sizes that share one note.
struct SizeGroup<'a> {
    columns: (u32, u32),
    /// With their places in the order of the print commands.
    sizes: Vec<(usize, &'a Size)>,
}

/// The font sizes and the modules of the QR codes above their places in the label; elements on
/// top of each other (FR-OUT-10) or below each other (FR-OUT-11) have one note with the sizes in
/// the order of their print commands (Q-262).
fn notes(label: &Label, resolution: Resolution) -> Vec<Note> {
    let mut sizes: Vec<_> = label.contents.sizes.iter().enumerate().collect();
    sizes.sort_by_key(|(_, ((from, _), _))| *from);
    let mut groups: Vec<SizeGroup> = Vec::new();
    for (index, &(columns, ref size)) in sizes {
        match groups.last_mut() {
            Some(last) if columns.0 < last.columns.1 => {
                last.columns.1 = last.columns.1.max(columns.1);
                last.sizes.push((index, size));
            }
            _ => groups.push(SizeGroup {
                columns,
                sizes: vec![(index, size)],
            }),
        }
    }
    let note = |mut group: SizeGroup| {
        group.sizes.sort_by_key(|(index, _)| *index);
        let sizes = group.sizes.iter();
        let texts: Vec<String> = sizes.map(|(_, size)| size_text(size, resolution)).collect();
        Note {
            columns: group.columns,
            text: texts.join(", "),
        }
    };
    groups.into_iter().map(note).collect()
}

/// `14.3 pt`, with lines in different sizes `14/8 pt`; `module 0.42 mm (3 px)`.
fn size_text(size: &Size, resolution: Resolution) -> String {
    match size {
        Size::Font(sizes) => {
            let sizes: Vec<String> = sizes.iter().map(ToString::to_string).collect();
            format!("{} pt", sizes.join("/"))
        }
        Size::QrModule(px) => {
            let mm = px_to_mm(*px, resolution.across);
            format!("module {mm:.2} mm ({px} px)")
        }
    }
}

/// `3 copies: 3 × 62.7 mm + 22 mm blank tape at the start`; `None` if the used tape is just the
/// piece shown.
fn breakdown(used: Used, dpi: u32) -> Option<String> {
    let (usage, pieces) = used?;
    let copies = usage.strips.copies;
    if copies == 1 && usage.blank == 0 {
        return None;
    }
    let mut terms: Vec<String> = pieces
        .iter()
        .map(|&(count, dots)| match count {
            1 if copies == 1 => format!("{} mm", mm(dots, dpi)),
            _ => format!("{count} × {} mm", mm(dots, dpi)),
        })
        .collect();
    let blank = mm(u64::from(usage.blank), dpi);
    match usage.blanks {
        _ if usage.blank == 0 => {}
        1 => terms.push(format!("{blank} mm blank tape at the start")),
        blanks => terms.push(format!("{blanks} × {blank} mm blank tape")),
    }
    let terms = terms.join(" + ");
    Some(if copies == 1 {
        terms
    } else {
        format!("{copies} copies: {terms}")
    })
}

/// `clipped at the top and bottom`; only `clipped` if no dots reach the cut.
fn warning(labels: &[Label]) -> Option<String> {
    if !labels.iter().any(|label| label.contents.clipped) {
        return None;
    }
    let mut cuts = labels.iter().flat_map(|label| &label.contents.cuts);
    let sides: Vec<&str> = [
        (Side::Top, "top"),
        (Side::Bottom, "bottom"),
        (Side::Start, "start"),
        (Side::End, "end"),
    ]
    .into_iter()
    .filter_map(|(side, name)| cuts.clone().any(|cut| cut.side == side).then_some(name))
    .collect();
    Some(match (cuts.next(), sides.split_last()) {
        (Some(_), Some((last, []))) => format!("clipped at the {last}"),
        (Some(_), Some((last, others))) => {
            format!("clipped at the {} and {last}", others.join(", "))
        }
        _ => "clipped".to_owned(),
    })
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
    if !settings.switches.is_on(Switch::Preview) {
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
        Err(PreviewError::NoGraphicalEnvironment)
    }

    fn check_question(&mut self) -> Result<(), PreviewError> {
        Err(PreviewError::NotInteractive)
    }

    fn confirm(&mut self, _png: &[u8], _lengths: &LabelLengths) -> Result<bool, PreviewError> {
        Err(PreviewError::NotInteractive)
    }

    fn show(&mut self, _png: &[u8], _lengths: &LabelLengths) -> Result<(), PreviewError> {
        Err(PreviewError::NoGraphicalEnvironment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pt_print_render::{Bitmap, Contents, Cut, FontSize};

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

    /// A label of `width` dots.
    fn label(width: u32, contents: Contents) -> Label {
        Label {
            image: Bitmap::new(width, 76),
            margins: Vec::new(),
            contents,
            font_sizes: std::collections::BTreeMap::new(),
        }
    }

    /// A job on the PT-P710BT with auto cut: 14 dots margin, 156 dots blank tape, at least 174.
    fn job(copies: u32, size: u32) -> Pieces {
        Pieces {
            margins: Some((14, 14)),
            minimum: 174,
            copies: size,
            auto_cut: Some(true),
            usage: Some(Usage {
                strips: Strips { copies, size },
                blank: 156,
                blanks: 1,
            }),
            ..Pieces::default()
        }
    }

    #[test]
    fn fr_ext_08_header_names_the_labels_shown() {
        let labels = vec![label(100, Contents::default()); 7];
        let details = |shown| {
            let pieces = Pieces {
                shown,
                ..Pieces::default()
            };
            let preview = preview(&labels, pieces);
            (preview.pieces.len(), preview.details)
        };
        let (pieces, text) = details(Some(5));
        assert_eq!(pieces, 5);
        assert!(text.starts_with("7 labels, the first 5 shown · "), "{text}");
        let (pieces, text) = details(Some(7));
        assert_eq!(pieces, 7);
        assert!(text.starts_with("7 labels · "), "{text}");
    }

    fn preview(labels: &[Label], pieces: Pieces) -> TapePreview {
        let tape = Tape {
            colors: colors(8, 1),
            ..Tape::new(None, false, 4)
        };
        image(labels, 76, &tape, pieces, Resolution::square(180))
    }

    /// The end of the title and the third line.
    fn used(widths: &[u32], pieces: Pieces) -> (String, String) {
        let labels: Vec<Label> = widths
            .iter()
            .map(|&width| label(width, Contents::default()))
            .collect();
        let preview = preview(&labels, pieces);
        let used = preview.title.rsplit(" · ").next().unwrap().to_owned();
        (used, preview.contents)
    }

    #[test]
    fn fr_prv_01_tape_used() {
        let is = |used: (String, String), total: &str, sum: &str| {
            assert_eq!(used, (format!("tape used {total} mm"), sum.to_owned()));
        };
        let blank = "22 mm blank tape at the start";
        is(
            used(&[416], job(1, 1)),
            "84.7",
            &format!("62.7 mm + {blank}"),
        );
        let three = format!("3 copies: 3 × 62.7 mm + {blank}");
        is(used(&[416], job(3, 1)), "210", &three);
        // short labels: blank tape up to the minimum length
        let short = format!("2 copies: 2 × 24.6 mm + {blank}");
        is(used(&[81], job(2, 1)), "71.1", &short);
        // several labels count together, each with its minimum
        is(
            used(&[226, 81], job(1, 1)),
            "82.4",
            &format!("60.4 mm + {blank}"),
        );
        // strips and a shorter one at the end
        let strips = format!("5 copies: 2 × 125.3 mm + 1 × 62.7 mm + {blank}");
        is(used(&[416], job(5, 2)), "335.3", &strips);
        let many = format!("1000001 copies: 500000 × 125.3 mm + 1 × 62.7 mm + {blank}");
        assert_eq!(used(&[416], job(1_000_001, 2)).1, many);
        // without auto cut the blank tape belongs to the piece and counts for the minimum
        let attached = Pieces {
            blank_start: 156,
            auto_cut: Some(false),
            ..job(1, 1)
        };
        is(used(&[81], attached), "37.4", &format!("15.4 mm + {blank}"));
        // --chain: no cut, so no blank tape at the end
        let chain = Pieces {
            open_end: true,
            ..job(2, 1)
        };
        let sum = format!("2 copies: 1 × 24.6 mm + 1 × 15.4 mm + {blank}");
        is(used(&[81], chain), "61.9", &sum);
        // blank tape of another model is not known
        let mut other = job(1, 1);
        other.usage = other.usage.map(|usage| Usage { blank: 0, ..usage });
        is(used(&[416], other), "62.7", "");
        // nothing is printed
        let none = Pieces::default();
        assert_eq!(used(&[416], none), ("180 dpi".to_owned(), String::new()));
    }

    #[test]
    fn fr_prv_01_lower_labels_on_the_whole_tape() {
        // centered as they are printed (FR-PRN-01), whichever label comes first
        let low = |rows| Label {
            image: Bitmap::new(60, rows).inverted(rows),
            ..label(60, Contents::default())
        };
        let labels = [low(20), label(100, Contents::default()), low(21)];
        let pieces = preview(&labels, Pieces::default()).pieces;
        let rows = |piece: usize| {
            let image = &pieces[piece].label;
            assert_eq!(image.height(), 76);
            let black: Vec<u32> = (0..76).filter(|&y| image.get(0, y)).collect();
            (black.first().copied(), black.last().copied())
        };
        assert_eq!(rows(0), (Some(28), Some(47)));
        assert_eq!(rows(1), (None, None));
        assert_eq!(rows(2), (Some(27), Some(47)));
    }

    #[test]
    fn fr_prv_01_colors() {
        assert_eq!(colors(8, 1).as_deref(), Some("black on white"));
        assert_eq!(colors(0x01, 0x30).as_deref(), Some("white on blue"));
        assert_eq!(colors(0x62, 0x90).as_deref(), Some("blue on white"));
        assert_eq!(colors(8, 0x71).as_deref(), Some("black on white"));
        assert_eq!(colors(8, 0x21).as_deref(), Some("black on matte clear"));
        for (text, tape) in [(0, 1), (8, 0), (8, 0x70), (0xff, 0xff), (2, 1)] {
            assert_eq!(colors(text, tape), None, "{text} {tape}");
        }
        let title = preview(&[label(10, Contents::default())], Pieces::default()).title;
        assert_eq!(title, "unknown tape, black on white · 180 dpi");
    }

    #[test]
    fn fr_prv_01_notes_above_the_elements() {
        let font = |from, to, points| ((from, to), Size::Font(vec![FontSize::points(points)]));
        let notes = |sizes: Vec<((u32, u32), Size)>| -> Vec<((u32, u32), String)> {
            let contents = Contents {
                sizes,
                ..Contents::default()
            };
            let mut preview = preview(&[label(300, contents)], Pieces::default());
            let notes = preview.pieces.remove(0).notes.into_iter();
            notes.map(|note| (note.columns, note.text)).collect()
        };
        let is = |columns, text: &str| (columns, text.to_owned());
        // one for each element, also with the same size
        let three = vec![
            ((0, 75), Size::QrModule(3)),
            font(75, 150, 9),
            font(150, 200, 9),
        ];
        assert_eq!(
            notes(three),
            [
                is((0, 75), "module 0.42 mm (3 px)"),
                is((75, 150), "9 pt"),
                is((150, 200), "9 pt")
            ]
        );
        // --overlay, --below: one for all, as long as the longest, in the order of the print
        // commands (Q-262)
        let joined = vec![font(40, 60, 29), font(0, 100, 12), font(100, 120, 9)];
        let texts = [is((0, 100), "29 pt, 12 pt"), is((100, 120), "9 pt")];
        assert_eq!(notes(joined), texts);
        // the same after --mirror: the notes follow the tape, their sizes the print commands
        let mirrored = vec![font(60, 80, 29), font(20, 120, 12), font(0, 20, 9)];
        let texts = [is((0, 20), "9 pt"), is((20, 120), "29 pt, 12 pt")];
        assert_eq!(notes(mirrored), texts);
        // lines in different sizes (Q-214)
        let lines = vec![14, 8].into_iter().map(FontSize::points).collect();
        assert_eq!(
            notes(vec![((0, 80), Size::Font(lines))]),
            [is((0, 80), "14/8 pt")]
        );
    }

    #[test]
    fn fr_prv_01_clipped_sides() {
        let cut = |side| Cut {
            side,
            columns: (0, 1),
            rows: (0, 1),
        };
        let warning = |clipped, sides: &[Side]| {
            let contents = Contents {
                clipped,
                cuts: sides.iter().copied().map(cut).collect(),
                ..Contents::default()
            };
            preview(&[label(10, contents)], Pieces::default()).warning
        };
        let is = |sides: &[Side], text: &str| {
            assert_eq!(warning(true, sides).as_deref(), Some(text));
        };
        assert_eq!(warning(false, &[]), None);
        is(&[], "clipped");
        is(&[Side::End, Side::End], "clipped at the end");
        is(&[Side::Bottom, Side::Top], "clipped at the top and bottom");
        let all = [Side::Top, Side::Bottom, Side::Start, Side::End];
        is(&all, "clipped at the top, bottom, start and end");
    }

    #[test]
    fn fr_prv_01_lost_line_compensated() {
        let details = |width: u32, compensated: bool| {
            let pieces = Pieces {
                lost: Some(LostLine { at: 161, count: 1 }),
                compensated,
                ..job(1, 1)
            };
            let preview = preview(&[label(width, Contents::default())], pieces);
            (preview.details, preview.pieces[0].lost.is_some())
        };
        let (text, shown) = details(300, true);
        assert!(text.contains("auto cut, lost line compensated"), "{text}");
        assert!(!shown);
        // a label that ends before the place loses nothing
        for (width, compensated, lost) in [(300, false, true), (100, true, false)] {
            let (text, shown) = details(width, compensated);
            assert!(!text.contains("compensated"), "{text}");
            assert_eq!(shown, lost);
        }
    }
}
