// SPDX-License-Identifier: GPL-3.0-only
//! Builds the job list from the print commands in command-line order (FR-CLI-03, FR-TXT-01/02).

use pt_print_render::{Align, Job, Length, VerticalSetting};

use crate::ValidationError;

/// Collects jobs in order; text is split into lines while adding.
///
/// ```
/// use pt_print_core::{Job, JobListBuilder};
///
/// let mut builder = JobListBuilder::new();
/// builder.text(r"foo\nbar");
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
        for (index, line) in split_lines(text).into_iter().enumerate() {
            let starts_block = new_block && index == 0;
            let open = self.open_block() == Some(self.jobs.len().wrapping_sub(1));
            match self.jobs.last_mut() {
                Some(Job::Text(lines)) if !starts_block && open => lines.push(line.to_owned()),
                _ => self.jobs.push(Job::Text(vec![line.to_owned()])),
            }
        }
    }
}

/// Splits at `\n` (backslash + n) and at real line breaks, whichever comes first (FR-TXT-01).
fn split_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut rest = text;
    loop {
        let escaped = rest.find("\\n").map(|at| (at, 2));
        let real = rest.find('\n').map(|at| (at, 1));
        let next = match (escaped, real) {
            (Some(a), Some(b)) => Some(if a.0 < b.0 { a } else { b }),
            (a, b) => a.or(b),
        };
        let Some((at, skip)) = next else {
            lines.push(rest);
            return lines;
        };
        lines.push(&rest[..at]);
        rest = &rest[at + skip..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(lines: &[&str]) -> Job {
        Job::Text(lines.iter().map(|&line| line.to_owned()).collect())
    }

    #[test]
    fn fr_txt_01_split_at_escaped_and_real_newline() {
        assert_eq!(split_lines(r"a\nb"), vec!["a", "b"]);
        assert_eq!(split_lines("a\nb"), vec!["a", "b"]);
        assert_eq!(split_lines("a\nb\\nc"), vec!["a", "b", "c"]);
        assert_eq!(split_lines(r"a\n"), vec!["a", ""]);
        assert_eq!(split_lines(""), vec![""]);
        assert_eq!(split_lines(r"a\\nb"), vec![r"a\", "b"]);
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
        builder.newline(r"b\nc").unwrap();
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
        builder.text(r"1\n2\n3\n4\n5\n6\n7");
        builder.newline("8").unwrap();
        builder.text(r"1\n2\n3\n4\n5\n6\n7\n8\n9");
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
