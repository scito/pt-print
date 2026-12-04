//! Preview before any output (FA-PRV-01).

use pt_print_render::Bitmap;

use crate::output::{Ports, UseCaseError};
use crate::request::Settings;

/// Shows the image and asks whether to go on (port; the CLI implements it, NFA-14).
pub trait Preview {
    /// Checks that a preview is possible: interactive terminal, graphical environment.
    ///
    /// # Errors
    /// [`PreviewError::NotInteractive`] or [`PreviewError::NoGraphicalEnvironment`].
    fn check(&mut self) -> Result<(), PreviewError>;

    /// Shows the PNG and asks `Print this image? [Y|n]`; `true` if confirmed.
    ///
    /// # Errors
    /// [`PreviewError::Viewer`] if the image viewer cannot be started.
    fn confirm(&mut self, png: &[u8]) -> Result<bool, PreviewError>;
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

/// Shows the unrotated label at `dpi` if `--preview` is set; error unless confirmed.
pub(crate) fn confirm(
    settings: &Settings,
    label: &Bitmap,
    dpi: u32,
    ports: &mut Ports<'_>,
) -> Result<(), UseCaseError> {
    if !settings.preview {
        return Ok(());
    }
    let png = label
        .encode_png(Some(dpi))
        .map_err(|error| PreviewError::Viewer(error.to_string()))?;
    if ports.preview.confirm(&png)? {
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

    fn confirm(&mut self, _png: &[u8]) -> Result<bool, PreviewError> {
        Err(PreviewError::NotInteractive)
    }
}
