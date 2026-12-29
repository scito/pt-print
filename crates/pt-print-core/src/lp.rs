// SPDX-License-Identifier: GPL-3.0-only
//! Use case "print via `lp`" (FR-LP-01, FR-LP-02).

use pt_print_render::Resolution;

use crate::output::{Across, Lengths, Ports, UseCaseError, images, note_too_long, render};
use crate::preview::{self, Pieces, Tape};
use crate::printer::{Reporter, forward};
use crate::request::{LabelRequest, LpTarget};

/// Hands a PNG to the print spooler (port; the CLI runs `lp`, NFR-14).
pub trait Spooler {
    /// Writes `png` to a temporary file, runs `lp <args…> <file>` and deletes the file.
    /// Returns what `lp` wrote to stdout.
    ///
    /// # Errors
    /// [`SpoolError`] if `lp` is missing, fails or the file cannot be written.
    fn print(&mut self, png: &[u8], args: &[String]) -> Result<Vec<u8>, SpoolError>;
}

/// Errors of `lp`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SpoolError {
    /// `lp` is not in `PATH`.
    #[error("lp command not found")]
    NotFound,
    /// `lp` ended with an exit code other than 0.
    #[error("lp command exited {code}: {output}")]
    Exited {
        /// Exit code.
        code: i32,
        /// What `lp` wrote (stderr, or stdout if stderr is empty), trimmed.
        output: String,
    },
    /// Temporary file, start of `lp` or a signal.
    #[error("lp command failed: {0}")]
    Failed(String),
}

/// What the `lp` output produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spooled {
    /// Output of `lp` on stdout, forwarded unchanged (Q-65).
    pub output: Vec<u8>,
}

/// Renders at the `lp` width and dpi, rotates by 90° clockwise and runs `lp` (FR-LP-01); one
/// `lp` job per section and copy if `-C` splits the label (FR-CUT, Q-92).
///
/// Returns `None` if there is nothing to render.
pub(crate) fn print(
    request: &LabelRequest,
    lp: &LpTarget,
    ports: &mut Ports<'_>,
    reporter: &mut dyn Reporter,
) -> Result<Option<Spooled>, UseCaseError> {
    let mut events = Vec::new();
    // --high-resolution is V10 with -L; from the configuration it has no effect (FR-PRN-07).
    let resolution = Resolution::square(lp.dpi);
    let labels = render(
        request,
        Across::new(lp.width_px),
        resolution,
        ports,
        &mut events,
    );
    forward(reporter, events);
    let rendered = labels?;
    if rendered.labels.is_empty() {
        return Ok(None);
    }
    let labels = images(&rendered.labels);
    // Without a printer status: tape (FR-PRN-06).
    let lengths = Lengths::new(resolution, None, None);
    note_too_long(request, &labels, lengths, reporter);
    let tape = Tape::of_width(lp.width_px);
    let pieces = Pieces {
        shown: preview::labels_shown(request),
        ..Pieces::default()
    };
    preview::confirm(
        &request.settings,
        || preview::image(&rendered.labels, &tape, pieces, resolution),
        &lengths.of(request, &labels),
        ports,
    )?;
    let pngs = labels
        .iter()
        .map(|label| {
            label
                .rotate_clockwise()
                .encode_png(Some(resolution))
                .map_err(|error| SpoolError::Failed(error.to_string()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut output = Vec::new();
    if let [png] = pngs.as_slice() {
        output = ports.spooler.print(png, &arguments(request, lp))?;
    } else {
        let copies = u32::try_from(request.settings.copies).unwrap_or(1).max(1);
        for copy in 1..=copies {
            for (index, png) in pngs.iter().enumerate() {
                let result = ports.spooler.print(png, &lp.options);
                let copy = (copies > 1).then_some((copy, copies));
                output
                    .extend(result.map_err(|error| rendered.located(request, index, copy, error))?);
            }
        }
    }
    Ok(Some(Spooled { output }))
}

/// `[--lp-options…] [-n <copies>]`; `-n` only with more than one copy.
fn arguments(request: &LabelRequest, lp: &LpTarget) -> Vec<String> {
    let mut args = lp.options.clone();
    if request.settings.copies > 1 {
        args.push("-n".into());
        args.push(request.settings.copies.to_string());
    }
    args
}

/// A [`Spooler`] for requests without `--lp`: never used.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoSpooler;

impl Spooler for NoSpooler {
    fn print(&mut self, _png: &[u8], _args: &[String]) -> Result<Vec<u8>, SpoolError> {
        Err(SpoolError::NotFound)
    }
}
