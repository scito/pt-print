//! Use case "render and write PNG" (FA-OUT-02).

use std::path::{Path, PathBuf};

use pt_print_render::{
    Bitmap, FontProvider, ImageSource, LabelStyle, RenderError, RenderEvent, render_label,
};

use crate::lp::{SpoolError, Spooler};
use crate::preview::{self, Preview, PreviewError};
use crate::printer::{Reporter, forward};
use crate::request::{Action, LabelRequest, Settings, WidthSource};

/// Render dpi with `--force-tape-width` (E2: 180 dpi, as the C version renders text).
pub const FORCED_TAPE_DPI: u32 = 180;

/// Millimetres per inch.
const MM_PER_INCH: f64 = 25.4;

/// What the use cases need from the environment (NFA-14).
pub struct Ports<'a> {
    /// Font lookup.
    pub fonts: &'a mut dyn FontProvider,
    /// Image files and stdin.
    pub images: &'a mut dyn ImageSource,
    /// Image viewer and question for `--preview` (FA-PRV-01).
    pub preview: &'a mut dyn Preview,
    /// `lp` (FA-LP-01).
    pub spooler: &'a mut dyn Spooler,
}

impl std::fmt::Debug for Ports<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ports").finish_non_exhaustive()
    }
}

/// Errors of the use cases.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UseCaseError {
    /// Rendering failed (fonts, text, images).
    #[error(transparent)]
    Render(#[from] RenderError),
    /// FA-OUT-02; exit 1 unlike the C version (Q-52).
    #[error("writing image '{}' failed", .0.display())]
    WritePng(PathBuf),
    /// `--force-tape-width` not a usable width (Q-53).
    #[error("invalid value for --force-tape-width: '{0}'")]
    InvalidTapeWidth(i64),
    /// Finding, opening or using the printer failed.
    #[error(transparent)]
    Printer(#[from] crate::printer::PrinterError),
    /// `--preview` not possible or not confirmed (FA-PRV-01).
    #[error(transparent)]
    Preview(#[from] PreviewError),
    /// `lp` failed (FA-LP-01).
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

/// Renders the label of a [`Action::WritePng`] request and writes it (FA-OUT-02).
///
/// Returns `None` if there is nothing to render; then no file is written. Render events are
/// reported before the preview (FA-PRV-01).
///
/// # Errors
/// [`UseCaseError`] for render, preview or write errors.
pub fn write_png(
    request: &LabelRequest,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<Option<PngWritten>, UseCaseError> {
    let Action::WritePng { path, width } = &request.action else {
        return Err(UseCaseError::NotImplemented("this output"));
    };
    let (print_width, dpi) = match width {
        WidthSource::Forced(px) => (
            u32::try_from(*px)
                .ok()
                .filter(|px| *px > 0)
                .ok_or(UseCaseError::InvalidTapeWidth(*px))?,
            FORCED_TAPE_DPI,
        ),
        WidthSource::Lp(lp) => (lp.width_px, lp.dpi),
        WidthSource::Printer(_) => {
            // Needs the printer: handled by `crate::execute`.
            return Err(UseCaseError::NotImplemented(
                "the tape width without a printer",
            ));
        }
    };
    let mut events = Vec::new();
    let label = render(request, print_width, dpi, ports, &mut events);
    forward(reporter, events);
    let Some(label) = label? else {
        return Ok(None);
    };
    preview::confirm(&request.settings, &label, dpi, ports)?;
    save_png(&label, path, dpi)?;
    Ok(Some(PngWritten {
        path: path.clone(),
        length_mm: length_mm(&label, dpi),
    }))
}

/// Renders all jobs of `request` (FA-OUT-01).
///
/// # Errors
/// [`UseCaseError::Render`].
pub fn render(
    request: &LabelRequest,
    print_width: u32,
    dpi: u32,
    ports: &mut Ports<'_>,
    events: &mut Vec<RenderEvent>,
) -> Result<Option<Bitmap>, UseCaseError> {
    let style = label_style(&request.settings, print_width, dpi);
    Ok(render_label(
        &request.jobs,
        &style,
        ports.fonts,
        ports.images,
        events,
    )?)
}

fn label_style(settings: &Settings, print_width: u32, dpi: u32) -> LabelStyle {
    LabelStyle {
        print_width,
        dpi,
        font: settings.font.clone(),
        code_font: settings.code_font.clone(),
        markdown: settings.markdown,
        font_size: settings.font_size,
        font_margin: settings.font_margin,
        align: settings.align,
        middlemark: settings.middlemark,
        qr_ecc: settings.qr_ecc,
    }
}

pub(crate) fn save_png(label: &Bitmap, path: &Path, dpi: u32) -> Result<(), UseCaseError> {
    let png = label
        .encode_png(Some(dpi))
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
                "force" => arguments.force_tape_width = value.unwrap().parse().unwrap(),
                "lp" => arguments.transports.push(TransportKind::Lp),
                _ => unreachable!(),
            }
        }
        arguments.given.insert(OptionId::WritePng);
        let mut jobs = JobListBuilder::new();
        if !text.is_empty() {
            jobs.text(text).unwrap();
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
        write_png(request, &mut ports, &mut Vec::new())
    }

    fn temp_png(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pt-print-core-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn fa_out_02_forced_width_at_180_dpi() {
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
    fn fa_lp_01_png_with_lp_width() {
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
    fn fa_out_02_nothing_written_without_jobs() {
        let path = temp_png("empty.png");
        let result = run(&request(
            &[("w", Some(path.to_str().unwrap())), ("force", Some("76"))],
            "",
        ));
        assert_eq!(result, Ok(None));
        assert!(!path.exists());
    }

    #[test]
    fn fa_out_02_write_error() {
        let result = run(&request(
            &[("w", Some("/no/such/dir/x.png")), ("force", Some("76"))],
            "x",
        ));
        assert_eq!(
            result.unwrap_err().to_string(),
            "writing image '/no/such/dir/x.png' failed"
        );
    }

    #[test]
    fn q_53_negative_forced_width() {
        let result = run(&request(
            &[("w", Some("x.png")), ("force", Some("-5"))],
            "x",
        ));
        assert_eq!(result, Err(UseCaseError::InvalidTapeWidth(-5)));
    }
}
