// SPDX-License-Identifier: GPL-3.0-only
//! Use case "render and write PNG" (FR-OUT-02).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pt_print_protocol::{MaximumLength, TapeInfo, tape};
use pt_print_render::{
    Bitmap, FontProvider, FontSize, ImageSource, Label, LabelStyle, MM_PER_INCH, RenderError,
    RenderEvent, Resolution, TapePreview, render_with_margins,
};

use crate::global::Switch;
use crate::lp::{SpoolError, Spooler};
use crate::preview::{
    self, LabelLengths, MinimumLength, Pieces, Preview, PreviewError, Strips, Tape,
};
use crate::printer::{Event, Reporter, inserted_tape};
use crate::records::{RecordPlace, Records};
use crate::request::{KnownWidth, LabelRequest, LpTarget, Settings};
use crate::text_file::STDIN;

/// Render dpi with `--force-tape-width` (E2: 180 dpi, as the C version renders text).
pub const FORCED_TAPE_DPI: u32 = 180;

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
    /// An error at one record of a series (FR-EXT-08).
    #[error("{error}")]
    AtRecord {
        /// The error.
        error: Box<UseCaseError>,
        /// The record.
        place: RecordPlace,
    },
}

/// Result of writing a PNG.
#[derive(Debug, Clone, PartialEq)]
pub struct PngWritten {
    /// The file.
    pub path: PathBuf,
    /// Label length in mm (`printing '<file>' requires X.X mm of tape`).
    pub length_mm: f64,
}

/// Renders the label for a tape of this width and writes it to `path` (FR-OUT-02); one file per
/// section (FR-CUT, Q-92).
///
/// Returns no file if there is nothing to render. Render events are reported before the preview
/// (FR-PRV-01).
///
/// # Errors
/// [`UseCaseError`] for render, preview or write errors.
pub fn write_png(
    request: &LabelRequest,
    path: &Path,
    width: &KnownWidth,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<Vec<PngWritten>, UseCaseError> {
    let surface = without_printer(width, request, reporter);
    write_labels(request, path, surface, ports, reporter)
}

/// Shows the label for `--preview` without `-w` and with a tape width in pixels (FR-PRV-01,
/// Q-190); nothing is known about the printer, so only `--margin` gives margins (Q-193 (6)).
pub(crate) fn show(
    request: &LabelRequest,
    width: &KnownWidth,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<(), UseCaseError> {
    let surface = without_printer(width, request, reporter);
    let margins = margins(request, &surface);
    let Some(drawn) = Drawn::new(request, surface, margins, ports, reporter)? else {
        return Ok(());
    };
    preview::show(&drawn.preview(), &drawn.lengths(), ports)
}

/// `--margin` in dots along the tape, part of the image without a printer (Q-191 (4)).
fn margins(request: &LabelRequest, surface: &Surface) -> Option<(u32, u32)> {
    let along = surface.lengths.resolution.along;
    request.settings.margin.map(|margin| margin.to_px(along))
}

/// What the labels are rendered for.
#[derive(Debug, Clone)]
pub(crate) struct Surface {
    pub across: Across,
    pub lengths: Lengths,
    pub tape: Tape,
}

/// The labels of a request that no printer of ours prints: for a file, `lp` or the preview.
pub(crate) struct Drawn<'a> {
    request: &'a LabelRequest,
    surface: Surface,
    pub rendered: Rendered,
    /// Margins of the preview.
    margins: Option<(u32, u32)>,
    /// The images as they are written.
    pub images: Vec<Bitmap>,
}

impl<'a> Drawn<'a> {
    /// Renders the labels; `None` if there is nothing to render.
    pub fn new(
        request: &'a LabelRequest,
        surface: Surface,
        margins: Option<(u32, u32)>,
        ports: &mut Ports<'_>,
        reporter: &mut dyn Reporter,
    ) -> Result<Option<Self>, UseCaseError> {
        let rendered = render(request, &surface, ports, reporter)?;
        let images = images(&rendered.labels);
        Ok((!images.is_empty()).then_some(Self {
            request,
            surface,
            rendered,
            margins,
            images,
        }))
    }

    fn preview(&self) -> TapePreview {
        let pieces = Pieces {
            margins: self.margins,
            shown: self.rendered.shown(self.request),
            ..Pieces::default()
        };
        let Surface {
            across,
            lengths,
            tape,
        } = &self.surface;
        let labels = &self.rendered.labels;
        preview::image(labels, across.print_width, tape, pieces, lengths.resolution)
    }

    fn lengths(&self) -> LabelLengths {
        self.surface.lengths.of(self.request, &self.images)
    }

    /// Before the output: a note for every label longer than a printer prints (FR-PRN-06), or
    /// the question of `--preview`, which shows it with the lengths (FR-PRV-01).
    pub fn confirm(
        &self,
        ports: &mut Ports<'_>,
        reporter: &mut dyn Reporter,
    ) -> Result<(), UseCaseError> {
        let (settings, lengths) = (&self.request.settings, self.lengths());
        if !settings.switches.is_on(Switch::Preview) {
            for label in lengths.too_long() {
                reporter.report(Event::LongerThanMaximum(label));
            }
        }
        preview::confirm(settings, || self.preview(), &lengths, ports)
    }
}

/// The images of `labels`.
pub(crate) fn images(labels: &[Label]) -> Vec<Bitmap> {
    labels.iter().map(|label| label.image.clone()).collect()
}

/// The label across the tape and its limits for a width that needs no printer.
fn without_printer(
    width: &KnownWidth,
    request: &LabelRequest,
    reporter: &mut dyn Reporter,
) -> Surface {
    let settings = &request.settings;
    // Without a printer status: tape (FR-PRN-06).
    let limits = |resolution| Lengths::new(resolution, None, None);
    match width {
        KnownWidth::Forced(px) => {
            // FR-OUT-08: the width of a tape stands for the whole tape, any other is taken as it
            // is.
            let known = tape::find_by_px_180(*px);
            let full = known.and_then(TapeInfo::printable_180);
            // Without a printer high resolution needs no model check (FR-PRN-07).
            let resolution = if settings.switches.is_on(Switch::HighResolution) {
                Resolution::high(FORCED_TAPE_DPI)
            } else {
                Resolution::square(FORCED_TAPE_DPI)
            };
            let print_width = full
                .filter(|_| settings.switches.is_on(Switch::FullWidth))
                .unwrap_or(*px);
            // FR-OUT-06: `--vmargin` counts from the edge of this tape.
            let edge = known.map_or(0, |tape| tape.edge(FORCED_TAPE_DPI, print_width));
            let across = Across {
                edge,
                full_width_helps: full.is_some_and(|full| full > print_width),
                ..Across::new(print_width)
            };
            let tape = match known {
                Some(known) => Tape::new(Some(known), false, edge),
                None => Tape::of_width(*px),
            };
            Surface {
                across,
                lengths: limits(resolution),
                tape,
            }
        }
        KnownWidth::Tape { tape, model } => inserted_tape(request, model, tape, reporter).surface,
        KnownWidth::Lp(lp) => lp_surface(lp),
    }
}

/// The label for `lp`: only the width is known (FR-LP-01).
pub(crate) fn lp_surface(lp: &LpTarget) -> Surface {
    Surface {
        across: Across::new(lp.width_px),
        lengths: Lengths::new(Resolution::square(lp.dpi), None, None),
        tape: Tape::of_width(lp.width_px),
    }
}

/// Renders the labels, shows the preview and writes one PNG per label (FR-OUT-02, FR-CUT), with
/// `--margin` as white columns before and after each (Q-191 (4)).
pub(crate) fn write_labels(
    request: &LabelRequest,
    path: &Path,
    mut surface: Surface,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<Vec<PngWritten>, UseCaseError> {
    // The file shows the tape, without the overlap (FR-OUT-08).
    surface.across.overlap = 0;
    let resolution = surface.lengths.resolution;
    let margins = margins(request, &surface);
    let Some(mut drawn) = Drawn::new(request, surface, margins, ports, reporter)? else {
        return Ok(Vec::new());
    };
    let (before, after) = margins.unwrap_or_default();
    for image in &mut drawn.images {
        *image = with_columns(image, before, after);
    }
    drawn.confirm(ports, reporter)?;
    let files = drawn.images;
    let mut written = Vec::with_capacity(files.len());
    for (index, label) in files.iter().enumerate() {
        let path = if files.len() == 1 {
            path.to_owned()
        } else {
            section_path(path, index + 1)
        };
        save_png(label, &path, resolution)?;
        let file = PngWritten {
            length_mm: length_mm(label, resolution.along),
            path,
        };
        reporter.report(Event::Written(file.clone()));
        written.push(file);
    }
    Ok(written)
}

/// `label` with white columns (raster lines) at its start and end.
pub(crate) fn with_columns(label: &Bitmap, start: u32, end: u32) -> Bitmap {
    if start == 0 && end == 0 {
        return label.clone();
    }
    label.placed(label.width() + start + end, label.height(), start, 0)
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

    /// The lengths of the `labels` of `request` with these limits.
    pub fn of(self, request: &LabelRequest, labels: &[Bitmap]) -> LabelLengths {
        LabelLengths {
            series: request.records.is_some(),
            dpi: self.resolution.along,
            sections: labels.iter().map(Bitmap::width).collect(),
            minimum: self.minimum,
            maximum: self.maximum,
            strips: self.strips,
        }
    }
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
/// beyond each edge of the tape (FR-OUT-08). The records of a series get the same automatic font
/// sizes (FR-EXT-08). What happened is reported, also before an error.
///
/// # Errors
/// [`UseCaseError::Render`], in a series in [`UseCaseError::AtRecord`].
pub(crate) fn render(
    request: &LabelRequest,
    surface: &Surface,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<Rendered, UseCaseError> {
    let style = label_style(
        &request.settings,
        surface.across,
        surface.lengths.resolution,
    );
    let mut events = Vec::new();
    let rendered = render_sections(request, &style, ports, &mut events);
    for event in events {
        reporter.report(Event::Render(event));
    }
    rendered
}

fn render_sections(
    request: &LabelRequest,
    style: &LabelStyle,
    ports: &mut Ports<'_>,
    events: &mut Vec<RenderEvent>,
) -> Result<Rendered, UseCaseError> {
    let mut rendered = Rendered::default();
    if let Some(records) = &request.records {
        for (section, (label, own)) in series(request, records, style, ports)?
            .into_iter()
            .enumerate()
        {
            // the records mostly say the same
            for event in own {
                if !events.contains(&event) {
                    events.push(event);
                }
            }
            rendered.push(section, label);
        }
        return Ok(rendered);
    }
    for (section, jobs) in request.sections.iter().enumerate() {
        let label = render_with_margins(jobs, style, ports.fonts, ports.images, events)?;
        rendered.push(section, label);
    }
    Ok(rendered)
}

/// The labels of a request.
#[derive(Debug, Default)]
pub(crate) struct Rendered {
    pub labels: Vec<Label>,
    /// The section of each label; some may be left out.
    sections: Vec<usize>,
}

impl Rendered {
    fn push(&mut self, section: usize, label: Option<Label>) {
        if let Some(label) = label {
            self.labels.push(label);
            self.sections.push(section);
        }
    }

    /// How many labels the preview shows if `request` is a series (FR-EXT-08).
    pub fn shown(&self, request: &LabelRequest) -> Option<usize> {
        let records = request.records.as_ref()?;
        Some(records.labels_shown(&self.sections))
    }

    /// The record of the label at `index` if `request` is a series (FR-EXT-08, FR-EXT-19).
    pub fn place(&self, request: &LabelRequest, index: usize) -> Option<RecordPlace> {
        let section = self.sections.get(index).copied().unwrap_or_default();
        request.records.as_ref().and_then(|r| r.place(section))
    }

    /// `error` with the record of the label at `index` if `request` is a series (FR-EXT-08);
    /// `copy`: its number and how many there are.
    pub fn located(
        &self,
        request: &LabelRequest,
        index: usize,
        copy: Option<(u32, u32)>,
        error: impl Into<UseCaseError>,
    ) -> UseCaseError {
        let place = self.place(request, index);
        at_record(
            error.into(),
            place.map(|place| RecordPlace { copy, ..place }),
        )
    }
}

fn at_record(error: UseCaseError, place: Option<RecordPlace>) -> UseCaseError {
    match place {
        Some(place) => UseCaseError::AtRecord {
            error: Box::new(error),
            place,
        },
        None => error,
    }
}

/// A label, `None` if it is empty, and what happened while rendering it.
type LabelEvents = (Option<Label>, Vec<RenderEvent>);

/// The largest font size of the text blocks of a section, by the index of their job.
type SizeLimits = BTreeMap<usize, FontSize>;

/// The sections of all records. A text block with an automatic font size gets the same size in
/// every record: the smallest one that a record needs (FR-EXT-08, Q-223 (6)).
fn series(
    request: &LabelRequest,
    records: &Records,
    style: &LabelStyle,
    ports: &mut Ports<'_>,
) -> Result<Vec<LabelEvents>, UseCaseError> {
    let mut images = StdinOnce {
        source: &mut *ports.images,
        stdin: None,
    };
    let fonts = &mut *ports.fonts;
    let mut render = |section: usize, limits: &SizeLimits| {
        let jobs = request.sections.get(section).map_or(&[][..], Vec::as_slice);
        let style = LabelStyle {
            size_limits: limits.clone(),
            ..style.clone()
        };
        let mut events = Vec::new();
        render_with_margins(jobs, &style, fonts, &mut images, &mut events)
            .map(|label| (label, events))
            .map_err(|error| at_record(error.into(), records.place(section)))
    };
    let mut labels: Vec<Option<LabelEvents>> = vec![None; request.sections.len()];
    // the smallest size of each text block so far, by the section of its record; as the limit of
    // the next labels it also saves them the search
    let mut smallest = vec![SizeLimits::new(); records.sections.max(1)];
    loop {
        let mut changed = false;
        let mut section = 0;
        for record in labels.chunks_mut(smallest.len()) {
            for (rendered, limits) in record.iter_mut().zip(&mut smallest) {
                let done = rendered.as_ref();
                if done.is_none_or(|(label, _)| exceeds(label.as_ref(), limits)) {
                    let (label, events) = render(section, limits)?;
                    for (&job, &size) in label.iter().flat_map(|label| &label.font_sizes) {
                        let smallest = limits.entry(job).or_insert(size);
                        *smallest = size.min(*smallest);
                    }
                    *rendered = Some((label, events));
                    changed = true;
                }
                section += 1;
            }
        }
        if !changed {
            return Ok(labels.into_iter().flatten().collect());
        }
    }
}

/// Whether a text block of `label` is larger than its limit.
fn exceeds(label: Option<&Label>, limits: &SizeLimits) -> bool {
    let mut sizes = label.iter().flat_map(|label| &label.font_sizes);
    sizes.any(|(job, size)| limits.get(job).is_some_and(|limit| limit < size))
}

/// Reads stdin once for all records.
struct StdinOnce<'a> {
    source: &'a mut dyn ImageSource,
    stdin: Option<Vec<u8>>,
}

impl ImageSource for StdinOnce<'_> {
    fn read(&mut self, path: &Path) -> std::io::Result<Vec<u8>> {
        if path != Path::new(STDIN) {
            return self.source.read(path);
        }
        if let Some(bytes) = &self.stdin {
            return Ok(bytes.clone());
        }
        let bytes = self.source.read(path)?;
        self.stdin = Some(bytes.clone());
        Ok(bytes)
    }
}

fn label_style(settings: &Settings, across: Across, resolution: Resolution) -> LabelStyle {
    LabelStyle {
        print_width: across.print_width,
        overlap: across.overlap,
        edge: across.edge,
        full_width_helps: across.full_width_helps,
        resolution,
        markdown: settings.switches.is_on(Switch::Markdown),
        latex: settings.switches.is_on(Switch::Latex),
        text_threshold: settings.text_threshold,
        settings: settings.job.clone(),
        measure_extra: settings.measure_extra.clone(),
        middlemark: settings.switches.is_on(Switch::Middlemark),
        mirror: settings.switches.is_on(Switch::Mirror),
        qr_ecc: settings.qr_ecc,
        force: settings.force,
        size_limits: BTreeMap::new(),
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

/// Calculated in this order (FR-OUT-02), which decides how a tie is rounded: 135 px at 180 dpi are
/// `19.0`, in [`px_to_mm`](pt_print_render::px_to_mm) `19.1`.
fn length_mm(label: &Bitmap, dpi: u32) -> f64 {
    f64::from(label.width()) / f64::from(dpi) * MM_PER_INCH
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::{Action, WidthSource};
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
        arguments.entries = jobs.build();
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
        let Action::WritePng {
            path,
            width: WidthSource::Known(width),
        } = &request.action
        else {
            panic!("needs a printer: {:?}", request.action);
        };
        let written = write_png(request, path, width, &mut ports, &mut Vec::new());
        written.map(|written| written.into_iter().next())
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
