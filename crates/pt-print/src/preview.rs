// SPDX-License-Identifier: GPL-3.0-only
//! The preview adapter (FR-PRV-01): temporary PNG in the image viewer, question on the terminal.

use std::cell::RefCell;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, SystemTime};

use pt_print_core::{LabelLengths, Preview, PreviewError};
use tempfile::TempDir;

use crate::messages;

/// Question on stdout; Enter, `y` and `Y` confirm (default yes).
pub const QUESTION: &str = "Print this image? [Y|n] ";

/// Start of the names of the temporary directories, one per preview.
const DIR_PREFIX: &str = "pt-print-preview-";

/// The image in such a directory.
const FILE_NAME: &str = "label.png";

/// Age from which the next preview deletes the image of an earlier one (Q-238).
const MAX_AGE: Duration = Duration::from_hours(24);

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
    /// Directory for the temporary images.
    pub temp_dir: &'a Path,
}

impl Preview for ConsolePreview<'_, '_> {
    fn check(&mut self) -> Result<(), PreviewError> {
        if !self.graphical {
            return Err(PreviewError::NoGraphicalEnvironment);
        }
        Ok(())
    }

    fn check_question(&mut self) -> Result<(), PreviewError> {
        if !self.terminal {
            return Err(PreviewError::NotInteractive);
        }
        self.check()
    }

    fn confirm(&mut self, png: &[u8], lengths: &LabelLengths) -> Result<bool, PreviewError> {
        // The viewer reads the file after `open` returns: keep it until the answer.
        let _dir = self.open(png)?;
        // An unwritable stdout or stdin is no answer, nor is EOF without any input.
        if self
            .write(&format!("{}{QUESTION}", messages::label_lengths(lengths)))
            .is_err()
        {
            return Ok(false);
        }
        Ok(read_line(&mut **self.stdin.borrow_mut())
            .is_some_and(|answer| matches!(answer.trim(), "" | "y" | "Y")))
    }

    fn show(&mut self, png: &[u8], lengths: &LabelLengths) -> Result<(), PreviewError> {
        self.show_with(png, &messages::label_lengths(lengths))
    }
}

impl ConsolePreview<'_, '_> {
    /// Shows the image, then `text`, and returns at once. The image stays for the viewer, a
    /// later preview deletes it (Q-238); also for the pictures of the lists (FR-EXT-15).
    pub fn show_with(&mut self, png: &[u8], text: &str) -> Result<(), PreviewError> {
        let _path = self.open(png)?.keep();
        // As with the question, an unwritable stdout is no error of the preview.
        let _ = self.write(text);
        Ok(())
    }

    /// Opens the image in the viewer; it is deleted with the returned directory.
    fn open(&mut self, png: &[u8]) -> Result<TempDir, PreviewError> {
        let viewer = |error: std::io::Error| PreviewError::Viewer(error.to_string());
        remove_old(self.temp_dir, SystemTime::now());
        let dir = tempfile::Builder::new()
            .prefix(DIR_PREFIX)
            .tempdir_in(self.temp_dir)
            .map_err(viewer)?;
        let file = dir.path().join(FILE_NAME);
        std::fs::write(&file, png).map_err(viewer)?;
        self.viewer.open(&file).map_err(PreviewError::Viewer)?;
        Ok(dir)
    }

    fn write(&self, text: &str) -> std::io::Result<()> {
        let mut stdout = self.stdout.borrow_mut();
        write!(stdout, "{text}")?;
        stdout.flush()
    }
}

/// Deletes the images of previews in `temp_dir` that are older than [`MAX_AGE`] at `now`.
/// Failures are ignored, e.g. for directories of other users.
fn remove_old(temp_dir: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(temp_dir) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(DIR_PREFIX) {
            continue;
        }
        // the metadata of the entry itself, so links are not followed
        let old = entry.metadata().is_ok_and(|metadata| {
            metadata.is_dir()
                && metadata
                    .modified()
                    .is_ok_and(|time| now.duration_since(time).is_ok_and(|age| age > MAX_AGE))
        });
        if old {
            // only what a preview has written: a directory with other files stays
            let _ = std::fs::remove_file(entry.path().join(FILE_NAME));
            let _ = std::fs::remove_dir(entry.path());
        }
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

    #[test]
    fn fr_prv_01_old_images_are_deleted() {
        let temp = tempfile::tempdir().unwrap();
        let dir = |name: &str, file: &str| {
            let dir = temp.path().join(name);
            std::fs::create_dir(&dir).unwrap();
            std::fs::write(dir.join(file), "x").unwrap();
            dir
        };
        let preview = dir("pt-print-preview-abc", FILE_NAME);
        let other_name = dir("other", FILE_NAME);
        let other_file = dir("pt-print-preview-def", "notes.txt");
        let now = SystemTime::now();
        remove_old(temp.path(), now + MAX_AGE / 2);
        assert!(preview.join(FILE_NAME).exists());
        remove_old(temp.path(), now + MAX_AGE * 2);
        assert!(!preview.exists());
        assert!(other_name.join(FILE_NAME).exists());
        assert!(other_file.join("notes.txt").exists());
        // a missing directory is no error
        remove_old(&temp.path().join("missing"), now);
    }
}
