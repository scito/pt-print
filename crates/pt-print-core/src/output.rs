// SPDX-License-Identifier: GPL-3.0-only
//! Use case "render and write PNG" (FR-OUT-02).

use std::path::{Path, PathBuf};

use pt_print_protocol::session::Profile;
use pt_print_protocol::{MaximumLength, tape};
use pt_print_render::{
    Bitmap, Ends, FontProvider, ImageSource, LabelStyle, Length, RenderError, RenderEvent,
    Resolution, join, marks, render_label,
};

use crate::lp::{SpoolError, Spooler};
use crate::preview::{self, LabelLengths, MinimumLength, Preview, PreviewError, Strips};
use crate::printer::{Event, Reporter, forward, inserted_tape};
use crate::request::{Action, LabelRequest, Settings, WidthSource};

/// Render dpi with `--force-tape-width` (E2: 180 dpi, as the C version renders text).
pub const FORCED_TAPE_DPI: u32 = 180;

/// Millimetres per inch.
const MM_PER_INCH: f64 = 25.4;

/// What the use cases need from the environment (NFR-14).
pub struct Ports<'a> {
    /// Font lookup.
    pub fonts: &'a mut dyn FontProvider,
    /// Image files and stdin.
    pub images: &'a mut dyn ImageSource,
    /// Image viewer and question for `--preview` (FR-PRV-01).
    pub preview: &'a mut dyn Preview,
    /// `lp` (FR-LP-01).
    pub spooler: &'a mut dyn Spooler,
}

impl std::fmt::Debug for Ports<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ports").finish_non_exhaustive()
    }
}

/// The label across the tape in dots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Across {
    /// Width of the label; with `--full-width` the whole tape, at most the print head (FR-OUT-08).
    pub print_width: u32,
    /// Rows printed beyond each edge of the tape (FR-OUT-08).
    pub overlap: u32,
    /// The strip at each edge of the tape outside `print_width` (FR-OUT-06, Q-167); 0 if the
    /// width of the tape is not known.
    pub edge: u32,
    /// Whether `--full-width` would make this strip smaller (Q-168).
    pub full_width_helps: bool,
}

impl Across {
    /// A label of `print_width` dots on a tape whose width is not known.
    #[must_use]
    pub const fn new(print_width: u32) -> Self {
        Self {
            print_width,
            overlap: 0,
            edge: 0,
            full_width_helps: false,
        }
    }
}

/// Errors of the use cases.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UseCaseError {
    /// Rendering failed (fonts, text, images).
    #[error(transparent)]
    Render(#[from] RenderError),
    /// FR-OUT-02; exit 1 unlike the C version (Q-52).
    #[error("writing image '{}' failed", .0.display())]
    WritePng(PathBuf),
    /// Finding, opening or using the printer failed.
    #[error(transparent)]
    Printer(#[from] crate::printer::PrinterError),
    /// `--preview` not possible or not confirmed (FR-PRV-01).
    #[error(transparent)]
    Preview(#[from] PreviewError),
    /// `lp` failed (FR-LP-01).
    #[error(transparent)]
    Spool(#[from] SpoolError),
    /// A part that follows in a later milestone.
    #[error("{0} is not implemented yet")]
    NotImplemented(&'static str),
}

/// Result of writing a PNG.
#[derive(Debug, Clone, PartialEq)]
pub struct PngWritten {
    /// The file.
    pub path: PathBuf,
    /// Label length in mm (`printing '<file>' requires X.X mm of tape`).
    pub length_mm: f64,
}

/// Renders the label of a [`Action::WritePng`] request and writes it (FR-OUT-02); one file per
/// section (FR-CUT, Q-92).
///
/// Returns no file if there is nothing to render. Render events are reported before the preview
/// (FR-PRV-01).
///
/// # Errors
/// [`UseCaseError`] for render, preview or write errors.
pub fn write_png(
    request: &LabelRequest,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<Vec<PngWritten>, UseCaseError> {
    let Action::WritePng { path, width } = &request.action else {
        return Err(UseCaseError::NotImplemented("this output"));
    };
    let (across, lengths) = without_printer(width, &request.settings, reporter)?;
    write_labels(request, path, across, lengths, ports, reporter)
}

/// Shows the label of a [`Action::Preview`] request: the one [`write_png`] would write, with the
/// margins the printer of `--tape-width` takes (FR-PRV-01, Q-190).
pub(crate) fn show(
    request: &LabelRequest,
    width: &WidthSource,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<(), UseCaseError> {
    let settings = &request.settings;
    let (across, mut lengths) = without_printer(width, settings, reporter)?;
    let mut margin = settings.margin;
    if let WidthSource::Tape { model, .. } = width
        && margin.is_some()
    {
        if Profile::of(model).is_reference() {
            // The columns of `--margin` are the margins of the printer, not a part of the label.
            lengths.minimum = lengths.minimum.map(|minimum| MinimumLength {
                px: Length::CentiMm(minimum.tape_cmm).to_px(lengths.resolution.along),
                ..minimum
            });
        } else {
            reporter.report(Event::MarginIgnored(model.name));
            margin = None;
        }
    }
    let labels = render_with_margin(request, margin, across, lengths, ports, reporter)?;
    if let Some(image) = in_one_image(&labels, across.print_width, lengths.resolution) {
        preview::show(&image, &lengths.of(&labels), lengths.resolution, ports)?;
    }
    Ok(())
}

/// The label across the tape and its limits for a width that needs no printer.
fn without_printer(
    width: &WidthSource,
    settings: &Settings,
    reporter: &mut dyn Reporter,
) -> Result<(Across, Lengths), UseCaseError> {
    // Without a printer status: tape (FR-PRN-06).
    let limits = |resolution| Lengths::new(resolution, None, None);
    match width {
        WidthSource::Forced(px) => {
            // FR-OUT-08: the width of a tape stands for the whole tape, any other is taken as it
            // is.
            let full = tape::full_width_of_180(*px);
            // Without a printer high resolution needs no model check (FR-PRN-07).
            let resolution = if settings.high_resolution {
                Resolution::high(FORCED_TAPE_DPI)
            } else {
                Resolution::square(FORCED_TAPE_DPI)
            };
            let print_width = full.filter(|_| settings.full_width).unwrap_or(*px);
            // FR-OUT-06: `--vmargin` counts from the edge of this tape.
            let edge =
                tape::find_by_px_180(*px).map_or(0, |tape| tape.edge(FORCED_TAPE_DPI, print_width));
            let across = Across {
                edge,
                full_width_helps: full.is_some_and(|full| full > print_width),
                ..Across::new(print_width)
            };
            Ok((across, limits(resolution)))
        }
        WidthSource::Tape { tape, model } => Ok(inserted_tape(settings, model, tape, reporter)),
        WidthSource::Lp(lp) => Ok((Across::new(lp.width_px), limits(Resolution::square(lp.dpi)))),
        // Needs the printer: handled by `crate::execute`.
        WidthSource::Printer(_) => Err(UseCaseError::NotImplemented(
            "the tape width without a printer",
        )),
    }
}

/// Renders the labels and writes them as PNG (FR-OUT-02).
pub(crate) fn write_labels(
    request: &LabelRequest,
    path: &Path,
    across: Across,
    lengths: Lengths,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<Vec<PngWritten>, UseCaseError> {
    let settings = &request.settings;
    let labels = render_with_margin(request, settings.margin, across, lengths, ports, reporter)?;
    write_sections(
        &labels,
        path,
        settings,
        across.print_width,
        lengths,
        ports,
        reporter,
    )
}

/// The labels with `margin` as white columns before and after each (Q-191 (4)). They show the
/// tape, without the overlap (FR-OUT-08).
fn render_with_margin(
    request: &LabelRequest,
    margin: Option<Ends>,
    across: Across,
    lengths: Lengths,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<Vec<Bitmap>, UseCaseError> {
    let across = Across {
        overlap: 0,
        ..across
    };
    let mut events = Vec::new();
    let labels = render(request, across, lengths.resolution, ports, &mut events);
    forward(reporter, events);
    let (before, after) = margin.map_or((0, 0), |margin| margin.to_px(lengths.resolution.along));
    Ok(labels?
        .iter()
        .map(|label| with_columns(label, before, after))
        .collect())
}

/// `label` with white columns (raster lines) at its start and end.
pub(crate) fn with_columns(label: &Bitmap, start: u32, end: u32) -> Bitmap {
    if start == 0 && end == 0 {
        return label.clone();
    }
    let mut padded = Bitmap::new(label.width() + start + end, label.height());
    for y in 0..label.height() {
        for x in 0..label.width() {
            if label.get(x, y) {
                padded.set(x + start, y, true);
            }
        }
    }
    padded
}

/// Resolution and length limits of the labels (FR-PRV-01, FR-PRN-06).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Lengths {
    /// Resolution of the labels (FR-PRN-07).
    pub resolution: Resolution,
    /// Shortest label without blank tape after it (Q-97).
    pub minimum: Option<MinimumLength>,
    /// Longest label the printer prints (FR-PRN-06).
    pub maximum: MaximumLength,
    /// Strips of several copies (FR-OUT-05).
    pub strips: Option<Strips>,
}

impl Lengths {
    /// The limits at `resolution`; `media_type` from the status, `None` without a printer.
    pub fn new(
        resolution: Resolution,
        minimum: Option<MinimumLength>,
        media_type: Option<u8>,
    ) -> Self {
        Self {
            resolution,
            minimum,
            maximum: MaximumLength::new(resolution.along, media_type),
            strips: None,
        }
    }

    /// The lengths of `labels` with these limits.
    pub fn of(self, labels: &[Bitmap]) -> LabelLengths {
        LabelLengths {
            dpi: self.resolution.along,
            sections: labels.iter().map(Bitmap::width).collect(),
            minimum: self.minimum,
            maximum: self.maximum,
            strips: self.strips,
        }
    }
}

/// `-w`, `-L` without `--preview`: a note for every label longer than a printer prints
/// (FR-PRN-06); the preview shows it with the lengths.
pub(crate) fn note_too_long(
    settings: &Settings,
    labels: &[Bitmap],
    lengths: Lengths,
    reporter: &mut dyn Reporter,
) {
    if settings.preview {
        return;
    }
    for label in lengths.of(labels).too_long() {
        reporter.report(Event::LongerThanMaximum(label));
    }
}

/// Shows the preview and writes one PNG per label (FR-OUT-02, FR-CUT).
pub(crate) fn write_sections(
    labels: &[Bitmap],
    path: &Path,
    settings: &Settings,
    print_width: u32,
    lengths: Lengths,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<Vec<PngWritten>, UseCaseError> {
    if labels.is_empty() {
        return Ok(Vec::new());
    }
    note_too_long(settings, labels, lengths, reporter);
    confirm(settings, labels, print_width, lengths, ports)?;
    let resolution = lengths.resolution;
    let mut written = Vec::with_capacity(labels.len());
    for (index, label) in labels.iter().enumerate() {
        let path = if labels.len() == 1 {
            path.to_owned()
        } else {
            section_path(path, index + 1)
        };
        save_png(label, &path, resolution)?;
        written.push(PngWritten {
            length_mm: length_mm(label, resolution.along),
            path,
        });
    }
    Ok(written)
}

/// All labels in one image, with a cut mark between two sections (FR-PRV-01, FR-CUT); `None`
/// without labels.
fn in_one_image(labels: &[Bitmap], print_width: u32, resolution: Resolution) -> Option<Bitmap> {
    let images: Vec<Bitmap> = labels
        .iter()
        .enumerate()
        .flat_map(|(index, label)| {
            let mark = (index > 0)
                .then(|| marks::cutmark(print_width).stretch_along(resolution.stretch()));
            mark.into_iter().chain([label.clone()])
        })
        .collect();
    join(&images)
}

/// The preview of all labels with a question before the output, and their lengths with the notes on the minimum (Q-97) and maximum (FR-PRN-06).
pub(crate) fn confirm(
    settings: &Settings,
    labels: &[Bitmap],
    print_width: u32,
    lengths: Lengths,
    ports: &mut Ports<'_>,
) -> Result<(), UseCaseError> {
    if let Some(image) = in_one_image(labels, print_width, lengths.resolution) {
        preview::confirm(
            settings,
            &image,
            &lengths.of(labels),
            lengths.resolution,
            ports,
        )?;
    }
    Ok(())
}

/// `label.png` → `label-2.png`; without an extension `label` → `label-2` (FR-CUT).
pub(crate) fn section_path(path: &Path, number: usize) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let name = match path.extension() {
        Some(extension) => format!("{stem}-{number}.{}", extension.to_string_lossy()),
        None => format!("{stem}-{number}"),
    };
    path.with_file_name(name)
}

/// Renders every section of `request` into one label each (FR-OUT-01, FR-CUT); sections that
/// render nothing are left out. With `--full-width` every label has `across.overlap` rows more
/// beyond each edge of the tape (FR-OUT-08).
///
/// # Errors
/// [`UseCaseError::Render`].
pub fn render(
    request: &LabelRequest,
    across: Across,
    resolution: Resolution,
    ports: &mut Ports<'_>,
    events: &mut Vec<RenderEvent>,
) -> Result<Vec<Bitmap>, UseCaseError> {
    let style = label_style(&request.settings, across, resolution);
    let mut labels = Vec::new();
    for section in &request.sections {
        if let Some(label) = render_label(section, &style, ports.fonts, ports.images, events)? {
            labels.push(label);
        }
    }
    Ok(labels)
}

fn label_style(settings: &Settings, across: Across, resolution: Resolution) -> LabelStyle {
    LabelStyle {
        print_width: across.print_width,
        overlap: across.overlap,
        edge: across.edge,
        full_width_helps: across.full_width_helps,
        resolution,
        font: settings.font.clone(),
        code_font: settings.code_font.clone(),
        markdown: settings.markdown,
        latex: settings.latex,
        font_size: settings.font_size,
        text_threshold: settings.text_threshold,
        align: settings.align,
        vertical: settings.vertical,
        measure_extra: settings.measure_extra.clone(),
        middlemark: settings.middlemark,
        mirror: settings.mirror,
        qr_ecc: settings.qr_ecc,
        force: settings.force,
    }
}

pub(crate) fn save_png(
    label: &Bitmap,
    path: &Path,
    resolution: Resolution,
) -> Result<(), UseCaseError> {
    let png = label
        .encode_png(Some(resolution))
        .map_err(|_| UseCaseError::WritePng(path.to_owned()))?;
    std::fs::write(path, png).map_err(|_| UseCaseError::WritePng(path.to_owned()))
}

fn length_mm(label: &Bitmap, dpi: u32) -> f64 {
    f64::from(label.width()) / f64::from(dpi) * MM_PER_INCH
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arguments, ConfigValues, JobListBuilder, OptionId, TransportKind, resolve};
    use crate::{NoPreview, NoSpooler};
    use pt_print_render::{FileImageSource, SystemFonts};

    fn request(args: &[(&str, Option<&str>)], text: &str) -> LabelRequest {
        let mut arguments = Arguments {
            platform: crate::Platform::Linux,
            ..Arguments::default()
        };
        for (option, value) in args {
            match *option {
                "w" => arguments.write_png = value.map(Into::into),
                "force" => arguments.force_tape_width = value.map(|v| v.parse().unwrap()),
                "lp" => arguments.transports.push(TransportKind::Lp),
                _ => unreachable!(),
            }
        }
        arguments.given.insert(OptionId::WritePng);
        let mut jobs = JobListBuilder::new();
        if !text.is_empty() {
            jobs.text(text);
        }
        arguments.jobs = jobs.build();
        resolve(&arguments, &ConfigValues::default()).unwrap()
    }

    fn run(request: &LabelRequest) -> Result<Option<PngWritten>, UseCaseError> {
        let mut fonts =
            SystemFonts::from_paths([concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fonts")]);
        let mut images = FileImageSource::new(std::io::empty());
        let mut ports = Ports {
            fonts: &mut fonts,
            images: &mut images,
            preview: &mut NoPreview,
            spooler: &mut NoSpooler,
        };
        write_png(request, &mut ports, &mut Vec::new()).map(|written| written.into_iter().next())
    }

    fn temp_png(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pt-print-core-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn fr_out_02_forced_width_at_180_dpi() {
        let path = temp_png("forced.png");
        let path_str = path.to_str().unwrap();
        let written = run(&request(
            &[("w", Some(path_str)), ("force", Some("76"))],
            "Hallo",
        ))
        .unwrap()
        .unwrap();
        let label = Bitmap::from_png(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(label.height(), 76);
        let expected = f64::from(label.width()) / 180.0 * 25.4;
        assert!((written.length_mm - expected).abs() < 1e-9);
    }

    #[test]
    fn fr_lp_01_png_with_lp_width() {
        let path = temp_png("lp.png");
        run(&request(
            &[("w", Some(path.to_str().unwrap())), ("lp", None)],
            "x",
        ))
        .unwrap();
        assert_eq!(
            Bitmap::from_png(&std::fs::read(&path).unwrap())
                .unwrap()
                .height(),
            203
        );
    }

    #[test]
    fn fr_out_02_nothing_written_without_jobs() {
        let path = temp_png("empty.png");
        let result = run(&request(
            &[("w", Some(path.to_str().unwrap())), ("force", Some("76"))],
            "",
        ));
        assert_eq!(result, Ok(None));
        assert!(!path.exists());
    }

    #[test]
    fn fr_out_02_write_error() {
        let result = run(&request(
            &[("w", Some("/no/such/dir/x.png")), ("force", Some("76"))],
            "x",
        ));
        assert_eq!(
            result.unwrap_err().to_string(),
            "writing image '/no/such/dir/x.png' failed"
        );
    }
}
