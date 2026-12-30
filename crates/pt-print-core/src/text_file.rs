// SPDX-License-Identifier: GPL-3.0-only
//! Text blocks from a file or stdin: `--text-file` and positional arguments (FR-TXT-08, FR-CLI-01,
//! Q-177, Q-178).

use std::path::PathBuf;

use pt_print_render::image::is_png;
use pt_print_render::{ImageSource, Job, TextBlock};

use crate::arguments::Arguments;
use crate::config::ConfigValues;
use crate::entry::Entry;
use crate::request::LabelRequest;
use crate::table::{DataError, Table};
use crate::validate::{ValidationError, resolve};

/// The file name that stands for stdin (FR-IMG-03, FR-TXT-08).
pub(crate) const STDIN: &str = "-";

/// What a file contains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFileKind {
    /// Text (`--text-file`, a positional `.txt`).
    Text,
    /// Text that switches on Markdown (a positional `.md`, Q-178).
    Markdown,
    /// Text or a PNG image, found out while reading (the positional `-`, Q-178).
    Detect,
}

/// A text block that starts with the content of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFile {
    /// The file, `-` for stdin.
    pub path: PathBuf,
    /// What it contains.
    pub kind: TextFileKind,
    /// Its lines, in which `\n` is not split; `None`: not read yet.
    pub lines: Option<Vec<String>>,
    /// The lines of the following `-n` (FR-TXT-02).
    pub rest: TextBlock,
}

impl TextFile {
    /// The text block; before the file is read, an empty line stands for it.
    pub(crate) fn block(&self) -> TextBlock {
        let mut lines = self.lines.clone().unwrap_or_else(|| vec![String::new()]);
        let shift = lines.len();
        lines.extend(self.rest.lines.iter().cloned());
        let fonts = self.rest.fonts.iter();
        TextBlock {
            lines,
            fonts: fonts
                .map(|(line, setting)| (line + shift, setting.clone()))
                .collect(),
        }
    }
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
    /// The positional `-` with something else (FR-CLI-01).
    #[error("standard input is neither UTF-8 text nor a PNG image")]
    UnknownStdin,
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
    /// A table that cannot be used.
    #[error(transparent)]
    Data(#[from] DataError),
}

/// The result of [`prepare`].
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    /// The request with the text of all files.
    pub request: LabelRequest,
    /// The PNG image that the positional `-` read from stdin (FR-CLI-01). The request has an image
    /// with the path `-` for it, so [`crate::execute`] must get these bytes as stdin.
    pub stdin_image: Option<Vec<u8>>,
}

/// [`resolve`] including the text files and the table of `--data`: they are read from `source`
/// only if all rules are met and a label is rendered.
///
/// # Errors
/// [`PrepareError`] for a violated rule or a file that cannot be used.
pub fn prepare(
    arguments: &Arguments,
    config: &ConfigValues,
    source: &mut dyn ImageSource,
) -> Result<Prepared, PrepareError> {
    let request = resolve(arguments, config)?;
    let files = arguments.entries.iter().any(|entry| entry.file().is_some());
    if (!files && arguments.data.is_none()) || !request.action.renders() {
        return Ok(Prepared {
            request,
            stdin_image: None,
        });
    }
    let mut arguments = arguments.clone();
    let stdin_image = read_files(&mut arguments.entries, source)?;
    if let Some(data) = &mut arguments.data {
        let bytes = source.read(&data.path);
        let bytes = bytes.map_err(|_| DataError::Read(data.path.clone()))?;
        data.table = Some(Table::parse(&data.path, bytes)?);
    }
    Ok(Prepared {
        request: resolve(&arguments, config)?,
        stdin_image,
    })
}

/// Reads the files of `entries`. If the positional `-` is a PNG image, an image like `-I -` takes
/// its place, the lines of a following `-n` become a text block of their own (FR-TXT-02), and the
/// bytes are returned.
fn read_files(
    entries: &mut Vec<Entry>,
    source: &mut dyn ImageSource,
) -> Result<Option<Vec<u8>>, TextFileError> {
    let mut image = None;
    for entry in std::mem::take(entries) {
        let Entry::File(mut file) = entry else {
            entries.push(entry);
            continue;
        };
        let bytes = source
            .read(&file.path)
            .map_err(|_| TextFileError::Read(file.path.clone()))?;
        if file.kind == TextFileKind::Detect && is_png(&bytes) {
            image = Some(bytes);
            entries.push(Entry::Job(Job::Image {
                path: STDIN.into(),
                scaled: true,
            }));
            if !file.rest.lines.is_empty() {
                entries.push(Entry::Job(Job::Text(file.rest)));
            }
            continue;
        }
        file.lines = Some(lines(bytes, &file)?);
        entries.push(Entry::File(file));
    }
    Ok(image)
}

/// The lines of a text file: split at LF and CRLF, without a line break at the end and without a
/// byte order mark.
fn lines(bytes: Vec<u8>, file: &TextFile) -> Result<Vec<String>, TextFileError> {
    let text = String::from_utf8(bytes).map_err(|_| match file.kind {
        TextFileKind::Detect => TextFileError::UnknownStdin,
        TextFileKind::Text | TextFileKind::Markdown => TextFileError::NotUtf8(file.path.clone()),
    })?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    if lines.iter().all(String::is_empty) {
        return Err(TextFileError::Empty(file.path.clone()));
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GlobalOptions;

    fn lines(bytes: &[u8]) -> Result<Vec<String>, TextFileError> {
        let file = TextFile {
            path: "a.txt".into(),
            kind: TextFileKind::Text,
            lines: None,
            rest: TextBlock::default(),
        };
        super::lines(bytes.to_vec(), &file)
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
    fn q_214_fonts_after_a_file() {
        use crate::{FontSetting, JobListBuilder};

        let resolved = |stdin: &[u8]| {
            let mut builder = JobListBuilder::new();
            builder.text_file("-", TextFileKind::Detect);
            builder.setting(crate::Setting::Font(FontSetting::Font("X".into())));
            builder.newline("c");
            let arguments = Arguments {
                global: GlobalOptions {
                    switches: crate::Switches::from_iter([(crate::Switch::MultiLabel, true)]),
                    ..GlobalOptions::default()
                },
                entries: builder.build(),
                force_tape_width: Some(76),
                write_png: Some("a.png".into()),
                ..Arguments::default()
            };
            let mut source = pt_print_render::FileImageSource::new(std::io::Cursor::new(stdin));
            let prepared = prepare(&arguments, &ConfigValues::default(), &mut source).unwrap();
            let blocks =
                prepared
                    .request
                    .sections
                    .concat()
                    .into_iter()
                    .filter_map(|job| match job {
                        Job::Text(block) => Some((block.lines, block.fonts)),
                        _ => None,
                    });
            blocks.collect::<Vec<_>>()
        };
        let font = |line| vec![(line, FontSetting::Font("X".into()))];
        let lines = |lines: &[&str]| lines.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(resolved(b"a\nb\n"), [(lines(&["a", "b", "c"]), font(2))]);
        assert_eq!(resolved(b"\x89PNG\r\n\x1a\n"), [(lines(&["c"]), font(0))]);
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
