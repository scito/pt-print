// SPDX-License-Identifier: GPL-3.0-only
//! Builds the job list from the print commands in command-line order (FR-CLI-03, FR-TXT-01/02).

use pt_print_render::{Align, Job, Length, VerticalSetting, math};

use crate::{TextFile, TextFileKind, ValidationError};

/// Collects jobs in order; text is split at real line breaks while adding. The `\n` of the
/// command line is split by [`crate::resolve`], because with `--latex` it may belong to a formula
/// (FR-TEX-01) and the configuration file can switch that on.
///
/// ```
/// use pt_print_core::{Job, JobListBuilder};
///
/// let mut builder = JobListBuilder::new();
/// builder.text("foo\nbar");
/// builder.cutmark();
/// builder.newline("baz").unwrap();
/// assert_eq!(
///     builder.build(),
///     vec![
///         Job::Text(vec!["foo".into(), "bar".into()]),
///         Job::Cutmark,
///         Job::Text(vec!["baz".into()]),
///     ]
/// );
/// ```
#[derive(Debug, Clone, Default)]
pub struct JobListBuilder {
    jobs: Vec<Job>,
    /// `-C` between print commands: number of jobs before each cut (Q-92).
    cuts: Vec<usize>,
    /// The blocks from files and stdin (FR-TXT-08, FR-CLI-01).
    text_files: Vec<TextFile>,
}

impl JobListBuilder {
    /// An empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// `-t` or a positional argument: always starts a new text block with any number of lines
    /// (FR-TXT-01, FR-CLI-01, M11.1).
    pub fn text(&mut self, text: &str) {
        self.add_text(text, true);
    }

    /// `--text-file` or a positional argument: a new text block with the content of a file, which
    /// [`crate::prepare`] reads (FR-TXT-08, FR-CLI-01); an empty line holds its place.
    pub fn text_file(&mut self, path: impl Into<std::path::PathBuf>, kind: TextFileKind) {
        self.text("");
        self.text_files.push(TextFile {
            job: self.jobs.len().saturating_sub(1),
            path: path.into(),
            kind,
            lines: 0,
        });
    }

    /// The blocks from files and stdin in order.
    pub fn text_files(&self) -> &[TextFile] {
        &self.text_files
    }

    /// `-n`: appends to the last job if it is a text block, else starts one (FR-TXT-02).
    ///
    /// # Errors
    /// [`ValidationError::SettingInsideBlock`] (V26) if an `-a` or an option of FR-TXT-07 stands
    /// between the block and this `-n`; it names the first one.
    pub fn newline(&mut self, text: &str) -> Result<(), ValidationError> {
        if let Some(option) = self
            .open_block()
            .and_then(|index| self.jobs.get(index + 1))
            .and_then(Job::setting_option)
        {
            return Err(ValidationError::SettingInsideBlock(option));
        }
        self.add_text(text, false);
        Ok(())
    }

    /// `-C` between print commands: cut here (FR-CUT, Q-92); a following `-n` starts a new block.
    pub fn cut(&mut self) {
        self.cuts.push(self.jobs.len());
    }

    /// Positions of the cuts: the number of jobs before each `-C`, in order (Q-92).
    pub fn cuts(&self) -> &[usize] {
        &self.cuts
    }

    /// `-a`: alignment of the following text blocks until the next `-a` (FR-TXT-05, Q-91).
    pub fn align(&mut self, align: Align) {
        self.jobs.push(Job::Align(align));
    }

    /// `--valign`, `--line-distribution`, `--line-spacing`, `--line-gap`: for the following text
    /// blocks until the next one of the same option (FR-TXT-07, M11.2).
    pub fn vertical(&mut self, setting: VerticalSetting) {
        self.jobs.push(Job::Vertical(setting));
    }

    /// `-i` / `-I`.
    pub fn image(&mut self, path: impl Into<std::path::PathBuf>, scaled: bool) {
        self.jobs.push(Job::Image {
            path: path.into(),
            scaled,
        });
    }

    /// `-c`.
    pub fn cutmark(&mut self) {
        self.jobs.push(Job::Cutmark);
    }

    /// `-p` (FR-MRK-02); the range is checked later (V27).
    pub fn pad(&mut self, length: Length) {
        self.jobs.push(Job::Pad(length));
    }

    /// `--vline` (FR-MRK-04); the range is checked later (V35).
    pub fn vline(&mut self, length: Length) {
        self.jobs.push(Job::VLine(length));
    }

    /// `-Q` (FR-QR-01); the content is checked when rendering.
    pub fn qrcode(&mut self, content: &str) {
        self.jobs.push(Job::QrCode(content.to_owned()));
    }

    /// `--draw-svg-path` (FR-EXT-06); the path data is checked when rendering.
    pub fn svg_path(&mut self, data: &str) {
        self.jobs.push(Job::SvgPath(data.to_owned()));
    }

    /// The finished list.
    pub fn build(self) -> Vec<Job> {
        self.jobs
    }

    /// The text block an `-n` would continue: the last job that is not `-a`, if it is a text
    /// block and no `-C` follows it.
    fn open_block(&self) -> Option<usize> {
        let index = self.jobs.iter().rposition(Job::is_visible)?;
        let cut_after = self.cuts.last().is_some_and(|&cut| cut > index);
        (matches!(self.jobs.get(index), Some(Job::Text(_))) && !cut_after).then_some(index)
    }

    fn add_text(&mut self, text: &str, new_block: bool) {
        for (index, line) in text.split('\n').enumerate() {
            let starts_block = new_block && index == 0;
            let open = self.open_block() == Some(self.jobs.len().wrapping_sub(1));
            match self.jobs.last_mut() {
                Some(Job::Text(lines)) if !starts_block && open => lines.push(line.to_owned()),
                _ => self.jobs.push(Job::Text(vec![line.to_owned()])),
            }
        }
    }
}

/// Splits the lines of the text blocks at `\n` (backslash + n, FR-TXT-01); with `latex` not
/// inside a formula, whose escapes depend on `markdown` (FR-TEX-01). Lines from `files` are not split
/// (FR-TXT-08). The number of jobs stays.
pub(crate) fn split_escaped(
    jobs: &[Job],
    files: &[TextFile],
    latex: bool,
    markdown: bool,
) -> Vec<Job> {
    let split = |line: &String| -> Vec<String> {
        if latex {
            math::split_lines(line, markdown)
                .into_iter()
                .map(str::to_owned)
                .collect()
        } else {
            line.split("\\n").map(str::to_owned).collect()
        }
    };
    jobs.iter()
        .enumerate()
        .map(|(index, job)| match job {
            Job::Text(lines) => {
                let from_file = files
                    .iter()
                    .find(|file| file.job == index)
                    .map_or(0, |file| file.lines.min(lines.len()));
                let (verbatim, rest) = lines.split_at(from_file);
                let rest = rest.iter().flat_map(split);
                Job::Text(verbatim.iter().cloned().chain(rest).collect())
            }
            job => job.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(lines: &[&str]) -> Job {
        Job::Text(lines.iter().map(|&line| line.to_owned()).collect())
    }

    /// The lines of the first block after both splits.
    fn lines(input: &str, latex: bool) -> Vec<String> {
        let mut builder = JobListBuilder::new();
        builder.text(input);
        match split_escaped(&builder.build(), &[], latex, false).swap_remove(0) {
            Job::Text(lines) => lines,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn fr_txt_01_split_at_escaped_and_real_newline() {
        for latex in [false, true] {
            assert_eq!(lines(r"a\nb", latex), ["a", "b"]);
            assert_eq!(lines("a\nb", latex), ["a", "b"]);
            assert_eq!(lines("a\nb\\nc", latex), ["a", "b", "c"]);
            assert_eq!(lines(r"a\n", latex), ["a", ""]);
            assert_eq!(lines("", latex), [""]);
            assert_eq!(lines(r"a\\nb", latex), [r"a\", "b"]);
        }
    }

    #[test]
    fn fr_tex_01_no_split_inside_a_formula() {
        let text = r"a\n$\nu \neq 1$";
        assert_eq!(lines(text, true), ["a", r"$\nu \neq 1$"]);
        assert_eq!(lines(text, false), ["a", "$", "u ", "eq 1$"]);
        // a real line break always splits
        assert_eq!(lines("$a\nb$", true), ["$a", "b$"]);
    }

    #[test]
    fn fr_txt_01_text_starts_new_block() {
        let mut builder = JobListBuilder::new();
        builder.text("a");
        builder.text("b");
        assert_eq!(builder.build(), vec![text(&["a"]), text(&["b"])]);
    }

    #[test]
    fn fr_txt_02_newline_appends_or_starts_block() {
        let mut builder = JobListBuilder::new();
        builder.newline("a").unwrap();
        builder.newline("b\nc").unwrap();
        builder.pad(Length::Px(5));
        builder.newline("d").unwrap();
        builder.image("x.png", true);
        assert_eq!(
            builder.build(),
            vec![
                text(&["a", "b", "c"]),
                Job::Pad(Length::Px(5)),
                text(&["d"]),
                Job::Image {
                    path: "x.png".into(),
                    scaled: true
                },
            ]
        );
    }

    #[test]
    fn v6_dropped_any_number_of_entries() {
        // M11.1, Q-135: no limit of 7 entries any more
        let mut builder = JobListBuilder::new();
        builder.text("1\n2\n3\n4\n5\n6\n7");
        builder.newline("8").unwrap();
        builder.text("1\n2\n3\n4\n5\n6\n7\n8\n9");
        let lines: Vec<usize> = builder
            .build()
            .iter()
            .map(|job| match job {
                Job::Text(lines) => lines.len(),
                _ => 0,
            })
            .collect();
        assert_eq!(lines, [8, 9]);
    }
}
