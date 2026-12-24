// SPDX-License-Identifier: GPL-3.0-only
//! `--text-file`: text blocks from a file or stdin (FR-TXT-08, Q-177).

use std::path::{Path, PathBuf};

use pt_print_render::{ImageSource, Job};

use crate::arguments::Arguments;
use crate::config::ConfigValues;
use crate::request::{Action, LabelRequest};
use crate::validate::{ValidationError, resolve};

/// The file name that stands for stdin (FR-IMG-03, FR-TXT-08).
pub(crate) const STDIN: &str = "-";

/// A text block that starts with the content of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFile {
    /// Index of the text block in [`Arguments::jobs`].
    pub job: usize,
    /// The file, `-` for stdin.
    pub path: PathBuf,
    /// Number of lines read, the first ones of the block; `\n` is not split in them. 0: not read
    /// yet, the block starts with an empty line in place of the file.
    pub lines: usize,
}

/// A text file that cannot be used (FR-TXT-08).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TextFileError {
    /// Missing or unreadable.
    #[error("could not read text file '{}'", .0.display())]
    Read(PathBuf),
    /// Not UTF-8.
    #[error("text file '{}' is not valid UTF-8", .0.display())]
    NotUtf8(PathBuf),
    /// No text besides a line break.
    #[error("text file '{}' is empty", .0.display())]
    Empty(PathBuf),
}

/// Why there is no request.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PrepareError {
    /// A violated rule.
    #[error(transparent)]
    Validation(#[from] ValidationError),
    /// A text file that cannot be used.
    #[error(transparent)]
    TextFile(#[from] TextFileError),
}

/// [`resolve`] including the text files: they are read from `source` only if all rules are met and
/// a label is rendered.
///
/// # Errors
/// [`PrepareError`] for a violated rule or a text file that cannot be used.
pub fn prepare(
    arguments: &Arguments,
    config: &ConfigValues,
    source: &mut dyn ImageSource,
) -> Result<LabelRequest, PrepareError> {
    let request = resolve(arguments, config)?;
    let renders = matches!(request.action, Action::WritePng { .. } | Action::Print(_));
    if arguments.text_files.is_empty() || !renders {
        return Ok(request);
    }
    let mut arguments = arguments.clone();
    for file in &mut arguments.text_files {
        let lines = read(&file.path, source)?;
        file.lines = lines.len();
        if let Some(Job::Text(block)) = arguments.jobs.get_mut(file.job) {
            // the empty first line holds the place of the file
            block.splice(..1, lines);
        }
    }
    Ok(resolve(&arguments, config)?)
}

/// The lines of a text file: split at LF and CRLF, without a line break at the end and without a
/// byte order mark.
fn read(path: &Path, source: &mut dyn ImageSource) -> Result<Vec<String>, TextFileError> {
    let bytes = source
        .read(path)
        .map_err(|_| TextFileError::Read(path.to_owned()))?;
    let text = String::from_utf8(bytes).map_err(|_| TextFileError::NotUtf8(path.to_owned()))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if lines.iter().all(String::is_empty) {
        return Err(TextFileError::Empty(path.to_owned()));
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Memory(&'static [u8]);

    impl ImageSource for Memory {
        fn read(&mut self, _path: &Path) -> std::io::Result<Vec<u8>> {
            Ok(self.0.to_vec())
        }
    }

    fn lines(bytes: &'static [u8]) -> Result<Vec<String>, TextFileError> {
        read(Path::new("a.txt"), &mut Memory(bytes))
    }

    #[test]
    fn fr_txt_08_lines() {
        assert_eq!(lines(b"a").unwrap(), ["a"]);
        assert_eq!(lines(b"a\nb\n").unwrap(), ["a", "b"]);
        assert_eq!(lines(b"a\r\nb\r\n").unwrap(), ["a", "b"]);
        // only one line break at the end is removed
        assert_eq!(lines(b"a\n\n").unwrap(), ["a", ""]);
        assert_eq!(lines(b"\na").unwrap(), ["", "a"]);
        assert_eq!(lines(b"\xef\xbb\xbfa").unwrap(), ["a"]);
        assert_eq!(lines(br"C:\new").unwrap(), [r"C:\new"]);
    }

    #[test]
    fn fr_txt_08_errors() {
        let path = PathBuf::from("a.txt");
        for empty in [&b""[..], b"\n", b"\r\n\n", b"\xef\xbb\xbf"] {
            assert_eq!(lines(empty), Err(TextFileError::Empty(path.clone())));
        }
        assert_eq!(lines(b"\xff"), Err(TextFileError::NotUtf8(path)));
    }
}
