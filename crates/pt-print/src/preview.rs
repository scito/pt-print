// SPDX-License-Identifier: GPL-3.0-only
//! The preview adapter (FR-PRV-01): temporary PNG in the image viewer, question on the terminal.

use std::cell::RefCell;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;

use pt_print_core::{LabelLengths, Preview, PreviewError};

use crate::messages;

/// Question on stdout; Enter, `y` and `Y` confirm (default yes).
pub const QUESTION: &str = "Print this image? [Y|n] ";

/// Shown instead of the question if there is no output (Q-191 (1)).
pub const CLOSE: &str = "Press Enter to close the preview ";

/// Opens an image file in a viewer (port, NFR-14).
pub trait ImageViewer {
    /// Starts the viewer for `path` without waiting for it to close.
    ///
    /// # Errors
    /// The reason if the viewer cannot be started.
    fn open(&mut self, path: &Path) -> Result<(), String>;
}

/// The desktop's default viewer (`xdg-open` on Linux).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemViewer;

impl ImageViewer for SystemViewer {
    fn open(&mut self, path: &Path) -> Result<(), String> {
        opener::open(path).map_err(|error| error.to_string())
    }
}

/// Whether a graphical environment is available: `DISPLAY` or `WAYLAND_DISPLAY` set (Q-06).
pub fn is_graphical(vars: &dyn Fn(&str) -> Option<OsString>) -> bool {
    ["DISPLAY", "WAYLAND_DISPLAY"]
        .iter()
        .any(|name| vars(name).is_some_and(|value| !value.is_empty()))
}

/// [`Preview`] on the CLI's stdout and stdin, which it shares with the other output.
pub(crate) struct ConsolePreview<'a, 'w> {
    pub stdout: &'a RefCell<&'w mut dyn Write>,
    pub stdin: &'a RefCell<&'w mut dyn Read>,
    pub viewer: &'a mut dyn ImageViewer,
    pub terminal: bool,
    pub graphical: bool,
}

impl Preview for ConsolePreview<'_, '_> {
    fn check(&mut self) -> Result<(), PreviewError> {
        if !self.terminal {
            return Err(PreviewError::NotInteractive);
        }
        if !self.graphical {
            return Err(PreviewError::NoGraphicalEnvironment);
        }
        Ok(())
    }

    fn confirm(&mut self, png: &[u8], lengths: &LabelLengths) -> Result<bool, PreviewError> {
        // EOF without any input is no answer, not the default.
        Ok(self
            .ask(png, &messages::label_lengths(lengths), QUESTION)?
            .is_some_and(|answer| matches!(answer.trim(), "" | "y" | "Y")))
    }

    fn show(&mut self, png: &[u8], lengths: &LabelLengths) -> Result<(), PreviewError> {
        self.ask(png, &messages::label_lengths(lengths), CLOSE)
            .map(|_| ())
    }
}

impl ConsolePreview<'_, '_> {
    /// Shows the picture of a list, then `list` itself, until the user closes it (FR-EXT-15).
    pub fn show_list(&mut self, png: &[u8], list: &str) -> Result<(), PreviewError> {
        self.ask(png, list, CLOSE).map(|_| ())
    }

    /// Shows the image, `text` and `prompt` and reads one line; `None` without an answer.
    fn ask(
        &mut self,
        png: &[u8],
        text: &str,
        prompt: &str,
    ) -> Result<Option<String>, PreviewError> {
        let viewer = |error: std::io::Error| PreviewError::Viewer(error.to_string());
        // The viewer reads the file after `open` returns: keep it until the answer.
        let dir = tempfile::Builder::new()
            .prefix("pt-print-preview-")
            .tempdir()
            .map_err(viewer)?;
        let file = dir.path().join("label.png");
        std::fs::write(&file, png).map_err(viewer)?;
        self.viewer.open(&file).map_err(PreviewError::Viewer)?;
        {
            let mut stdout = self.stdout.borrow_mut();
            // An unwritable stdout or stdin is no answer.
            if write!(stdout, "{text}{prompt}")
                .and_then(|()| stdout.flush())
                .is_err()
            {
                return Ok(None);
            }
        }
        let answer = read_line(&mut **self.stdin.borrow_mut());
        Ok(answer)
    }
}

/// One line, read byte by byte so nothing after it is consumed; `None` on EOF (or error)
/// before any byte.
fn read_line(stdin: &mut dyn Read) -> Option<String> {
    let mut line = Vec::new();
    let mut byte = [0_u8];
    loop {
        match stdin.read(&mut byte) {
            Ok(1) if byte[0] == b'\n' => break,
            Ok(1) => line.push(byte[0]),
            _ if line.is_empty() => return None,
            _ => break,
        }
    }
    Some(String::from_utf8_lossy(&line).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_prv_01_graphical_environment() {
        let none = |_: &str| None;
        assert!(!is_graphical(&none));
        let empty = |_: &str| Some(OsString::new());
        assert!(!is_graphical(&empty));
        let x11 = |name: &str| (name == "DISPLAY").then(|| OsString::from(":0"));
        assert!(is_graphical(&x11));
        let wayland = |name: &str| (name == "WAYLAND_DISPLAY").then(|| OsString::from("wayland-0"));
        assert!(is_graphical(&wayland));
    }

    #[test]
    fn fr_prv_01_read_line_stops_at_newline() {
        let mut input: &[u8] = b"y\n\nrest";
        assert_eq!(read_line(&mut input).as_deref(), Some("y"));
        assert_eq!(input, b"\nrest");
        assert_eq!(read_line(&mut input).as_deref(), Some(""));
        assert_eq!(read_line(&mut input).as_deref(), Some("rest"));
        assert_eq!(read_line(&mut input), None);
    }
}
