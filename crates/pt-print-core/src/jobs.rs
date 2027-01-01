// SPDX-License-Identifier: GPL-3.0-only
//! Builds the job list from the print commands in command-line order (FR-CLI-03, FR-TXT-01/02).

use pt_print_render::{
    FontSetting, Job, Length, Overlay, RowHeight, Setting, TextBlock, math, plain, unescape_unicode,
};

use crate::entry::Entry;
use crate::options::OptionId;
use crate::records::Filler;
use crate::settings::setting_option;
use crate::{TextFile, TextFileKind, ValidationError};

/// Collects the entries of the command line in order; text is split at real line breaks while
/// adding. The `\n` of the command line is split by [`crate::resolve`], because with `--latex` it
/// may belong to a formula (FR-TEX-01) and the configuration file can switch that on.
///
/// ```
/// use pt_print_core::{Entry, Job, JobListBuilder};
///
/// let mut builder = JobListBuilder::new();
/// builder.text("foo\nbar");
/// builder.cutmark();
/// builder.newline("baz");
/// assert_eq!(
///     builder.build(),
///     [
///         Job::Text(vec!["foo".into(), "bar".into()].into()),
///         Job::Cutmark,
///         Job::Text(vec!["baz".into()].into()),
///     ]
///     .map(Entry::from)
/// );
/// ```
#[derive(Debug, Clone, Default)]
pub struct JobListBuilder {
    entries: Vec<Entry>,
    /// The first setting between a text block and its `-n` (V26).
    setting_inside_block: Option<OptionId>,
}

impl JobListBuilder {
    /// An empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// `-t` or a positional argument: always starts a new text block with any number of lines
    /// (FR-TXT-01, FR-CLI-01, M11.1).
    pub fn text(&mut self, text: &str) {
        self.job(Job::Text(lines(text).collect()));
    }

    /// `--text-file` or a positional argument: a new text block with the content of a file, which
    /// [`crate::prepare`] reads (FR-TXT-08, FR-CLI-01).
    pub fn text_file(&mut self, path: impl Into<std::path::PathBuf>, kind: TextFileKind) {
        self.entries.push(Entry::File(TextFile {
            path: path.into(),
            kind,
            lines: None,
            rest: TextBlock::default(),
        }));
    }

    /// `-n`: appends to the last print command if it is a text block, else starts one
    /// (FR-TXT-02). The options of the font between them apply from this line on (Q-214); another
    /// setting is an error only with `--multi-label` (V26), so [`crate::resolve`] reports it.
    pub fn newline(&mut self, text: &str) {
        // the last print command, unless a `-C` follows it
        let last = self
            .entries
            .iter()
            .rposition(|entry| entry.setting().is_none());
        let (before, after) = self.entries.split_at_mut(last.map_or(0, |index| index + 1));
        let block = match before.last_mut() {
            Some(Entry::Job(Job::Text(block))) => block,
            Some(Entry::File(file)) => &mut file.rest,
            _ => return self.text(text),
        };
        let settings = || after.iter().filter_map(Entry::setting);
        let other = settings().find(|setting| !matches!(setting, Setting::Font(_)));
        let other = other.map(setting_option);
        self.setting_inside_block = self.setting_inside_block.or(other);
        let fonts = settings().filter_map(|setting| match setting {
            Setting::Font(setting) => Some(setting.clone()),
            _ => None,
        });
        // an earlier `-n` has taken over the first ones
        let new = fonts.skip(block.fonts.len());
        let line = block.lines.len();
        block.fonts.extend(new.map(|setting| (line, setting)));
        block.lines.extend(lines(text));
    }

    /// The first setting between a text block and an `-n` that continues it, other
    /// than the options of the font.
    pub fn setting_inside_block(&self) -> Option<OptionId> {
        self.setting_inside_block
    }

    /// `-C`: cut here (FR-CUT, Q-92); a following `-n` starts a new block.
    pub fn cut(&mut self) {
        self.entries.push(Entry::Cut);
    }

    /// A setting for the following print commands until the next one of the same option
    /// (FR-CLI-03).
    pub fn setting(&mut self, setting: Setting) {
        self.job(Job::Setting(setting));
    }

    /// `-i` / `-I`.
    pub fn image(&mut self, path: impl Into<std::path::PathBuf>, scaled: bool) {
        self.job(Job::Image {
            path: path.into(),
            scaled,
        });
    }

    /// `-c`.
    pub fn cutmark(&mut self) {
        self.job(Job::Cutmark);
    }

    /// `-p` (FR-MRK-02); the range is checked later (V27).
    pub fn pad(&mut self, length: Length) {
        self.job(Job::Pad(length));
    }

    /// `--vline` (FR-MRK-04); the range is checked later (V35).
    pub fn vline(&mut self, length: Length) {
        self.job(Job::VLine(length));
    }

    /// `-Q` (FR-QR-01); the content is checked when rendering.
    pub fn qrcode(&mut self, content: &str) {
        self.job(Job::QrCode(content.to_owned()));
    }

    /// `--draw-svg-path` (FR-EXT-06); the path data is checked when rendering.
    pub fn svg_path(&mut self, data: &str) {
        self.job(Job::SvgPath(data.to_owned()));
    }

    /// `--overlay` (FR-OUT-10): the next print command is drawn on top of the previous one; a
    /// following `-n` starts a new block. Its place is checked later (V46, V47).
    pub fn overlay(&mut self, overlay: Overlay) {
        self.job(Job::Overlay(overlay));
    }

    /// `--below` (FR-OUT-11): the next print command is a row below the previous one, with an equal
    /// share of the rest without a height; a following `-n` starts a new block. Its place is checked
    /// later (V59–V61).
    pub fn below(&mut self, height: Option<RowHeight>) {
        self.job(Job::Below(height));
    }

    fn job(&mut self, job: Job) {
        self.entries.push(Entry::Job(job));
    }

    /// The finished list.
    pub fn build(self) -> Vec<Entry> {
        self.entries
    }
}

/// `text` split at real line breaks, LF or CRLF (FR-TXT-01).
fn lines(text: &str) -> impl Iterator<Item = String> {
    let text = text.replace("\r\n", "\n");
    text.split('\n')
        .map(str::to_owned)
        .collect::<Vec<_>>()
        .into_iter()
}

/// The settings of the only label without `--multi-label` (FR-CLI-03, Q-194): each once, before
/// all print commands, as they apply to the whole label.
///
/// # Errors
/// The first option that is given with different values; the positive form of a switch.
pub(crate) fn label_settings(entries: &[Entry]) -> Result<Vec<Setting>, OptionId> {
    let option = |setting: &Setting| setting_option(setting).switched_on();
    let mut settings: Vec<Setting> = Vec::new();
    for setting in entries.iter().filter_map(Entry::setting) {
        let mut earlier = settings.iter();
        match earlier.find(|earlier| option(earlier) == option(setting)) {
            None => settings.push(setting.clone()),
            Some(earlier) if earlier == setting => {}
            Some(_) => return Err(option(setting)),
        }
    }
    Ok(settings)
}

/// Splits the lines of the text blocks at `\n` (backslash + n, FR-TXT-01); with `latex` not
/// inside a formula, whose escapes depend on `markdown` (FR-TEX-01). Lines from files are not split
/// (FR-TXT-08). Then replaces the placeholders of `record` in all lines, QR codes and image paths
/// (FR-EXT-08), and `\uHHHH` and `\u{H…}` in the lines that were split (Q-211). The
/// cuts stay.
///
/// # Errors
/// [`ValidationError::InvalidCharacter`] for a `\u` that is no character for a label,
/// [`ValidationError::UnknownPlaceholder`].
pub(crate) fn split_escaped(
    entries: &[Entry],
    latex: bool,
    markdown: bool,
    record: Option<&Filler>,
) -> Result<Vec<Entry>, ValidationError> {
    let fill = |line: String| match record {
        Some(record) => record.fill(&line, markdown, latex),
        None => Ok(line),
    };
    // only the parsers of Markdown and formulas could change the values
    let finish = |line: String| {
        if record.is_some() && !markdown && !latex {
            plain(&line)
        } else {
            line
        }
    };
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
    // the first lines of a block are `from_file`
    let split_block = |block: &TextBlock, from_file: usize| {
        let mut lines = Vec::with_capacity(block.lines.len());
        // where each line starts after the split
        let mut starts = Vec::with_capacity(block.lines.len());
        for (at, line) in block.lines.iter().enumerate() {
            starts.push(lines.len());
            if at < from_file {
                lines.push(finish(fill(line.clone())?));
            } else {
                for line in split(line) {
                    lines.push(finish(unescape_unicode(&fill(line)?, markdown, latex)?));
                }
            }
        }
        let moved = |(line, setting): &(usize, FontSetting)| {
            let start = starts.get(*line).copied().unwrap_or(lines.len());
            (start, setting.clone())
        };
        let fonts = block.fonts.iter().map(moved).collect();
        Ok::<_, ValidationError>(Job::Text(TextBlock { lines, fonts }))
    };
    entries
        .iter()
        .map(|entry| {
            Ok(Entry::Job(match entry {
                Entry::Cut => return Ok(Entry::Cut),
                Entry::File(text_file) => {
                    let read = text_file.lines.as_ref().map_or(0, Vec::len);
                    split_block(&text_file.block(), read)?
                }
                Entry::Job(Job::Text(block)) => split_block(block, 0)?,
                Entry::Job(job) => match record {
                    Some(record) => record.fill_job(job)?,
                    None => job.clone(),
                },
            }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pt_print_render::Align;

    fn text(lines: &[&str]) -> Job {
        Job::Text(lines.iter().map(|&line| line.to_owned()).collect())
    }

    fn entries<const N: usize>(jobs: [Job; N]) -> Vec<Entry> {
        jobs.map(Entry::from).to_vec()
    }

    /// The lines of the first block after both splits.
    fn lines(input: &str, latex: bool) -> Vec<String> {
        let mut builder = JobListBuilder::new();
        builder.text(input);
        match split_escaped(&builder.build(), latex, false, None)
            .unwrap()
            .swap_remove(0)
        {
            Entry::Job(Job::Text(block)) => block.lines,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn fr_txt_01_split_at_escaped_and_real_newline() {
        for latex in [false, true] {
            assert_eq!(lines(r"a\nb", latex), ["a", "b"]);
            assert_eq!(lines("a\nb", latex), ["a", "b"]);
            assert_eq!(lines("a\nb\\nc", latex), ["a", "b", "c"]);
            assert_eq!(lines("a\r\nb\r\n\r\nc", latex), ["a", "b", "", "c"]);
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
        assert_eq!(builder.build(), entries([text(&["a"]), text(&["b"])]));
    }

    #[test]
    fn fr_txt_02_newline_appends_or_starts_block() {
        let mut builder = JobListBuilder::new();
        builder.newline("a");
        builder.newline("b\nc");
        builder.pad(Length::Px(5));
        builder.newline("d");
        builder.image("x.png", true);
        assert_eq!(
            builder.build(),
            entries([
                text(&["a", "b", "c"]),
                Job::Pad(Length::Px(5)),
                text(&["d"]),
                Job::Image {
                    path: "x.png".into(),
                    scaled: true
                },
            ])
        );
    }

    #[test]
    fn v6_dropped_any_number_of_entries() {
        // M11.1, Q-135: no limit of 7 entries any more
        let mut builder = JobListBuilder::new();
        builder.text("1\n2\n3\n4\n5\n6\n7");
        builder.newline("8");
        builder.text("1\n2\n3\n4\n5\n6\n7\n8\n9");
        let lines: Vec<usize> = builder
            .build()
            .iter()
            .map(|job| match job {
                Entry::Job(Job::Text(block)) => block.lines.len(),
                _ => 0,
            })
            .collect();
        assert_eq!(lines, [8, 9]);
    }
    #[test]
    fn q_194_newline_after_a_setting_continues_the_block() {
        let mut builder = JobListBuilder::new();
        builder.text("a");
        builder.setting(Setting::Align(Align::Right));
        builder.newline("b");
        assert_eq!(builder.setting_inside_block(), Some(OptionId::Align));
        assert_eq!(
            builder.build(),
            entries([
                text(&["a", "b"]),
                Job::Setting(Setting::Align(Align::Right))
            ])
        );
    }

    #[test]
    fn q_214_fonts_from_a_line_on() {
        let font = |name: &str| FontSetting::Font(name.into());
        let size = FontSetting::Size(pt_print_render::FontSize::points(8));
        let mut builder = JobListBuilder::new();
        builder.text(r"a\nb");
        builder.setting(Setting::Font(font("X")));
        builder.newline(r"c\nd");
        builder.setting(Setting::Font(size.clone()));
        builder.newline("e");
        builder.newline("f");
        builder.setting(Setting::Font(font("Y")));
        assert_eq!(builder.setting_inside_block(), None);
        let jobs = builder.build();
        // they stay in the list for the following text blocks
        assert_eq!(
            jobs[1..],
            entries([
                Job::Setting(Setting::Font(font("X"))),
                Job::Setting(Setting::Font(size.clone())),
                Job::Setting(Setting::Font(font("Y")))
            ])
        );
        let block = |entry: &Entry| match entry {
            Entry::Job(Job::Text(block)) => block.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(block(&jobs[0]).fonts, [(1, font("X")), (2, size.clone())]);
        // `\n` lines inherit the font of their text
        let split = block(&split_escaped(&jobs, false, false, None).unwrap()[0]);
        assert_eq!(split.lines, ["a", "b", "c", "d", "e", "f"]);
        assert_eq!(split.fonts, [(2, font("X")), (4, size)]);
    }

    #[test]
    fn q_214_other_setting_among_fonts() {
        let mut builder = JobListBuilder::new();
        builder.text("a");
        builder.setting(Setting::Font(FontSetting::Font("X".into())));
        builder.setting(Setting::Align(Align::Right));
        builder.newline("b");
        assert_eq!(builder.setting_inside_block(), Some(OptionId::Align));
    }

    #[test]
    fn q_194_settings_of_the_only_label() {
        let invert = |on| Job::Setting(Setting::Invert(on));
        let jobs = entries([
            text(&["a"]),
            Job::Setting(Setting::Align(Align::Right)),
            Job::Cutmark,
            invert(false),
            Job::Setting(Setting::Align(Align::Right)),
        ]);
        assert_eq!(
            label_settings(&jobs),
            Ok(vec![Setting::Align(Align::Right), Setting::Invert(false)])
        );
        let twice = |a, b| label_settings(&entries([a, text(&["a"]), b]));
        assert_eq!(
            twice(
                Job::Setting(Setting::Align(Align::Left)),
                Job::Setting(Setting::Align(Align::Right))
            ),
            Err(OptionId::Align)
        );
        assert_eq!(twice(invert(true), invert(false)), Err(OptionId::Invert));
    }
}
