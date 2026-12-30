// SPDX-License-Identifier: GPL-3.0-only
//! Builds the job list from the print commands in command-line order (FR-CLI-03, FR-TXT-01/02).

use pt_print_render::{
    Align, FontSetting, Job, Length, Overlay, TextBlock, VerticalSetting, math, plain,
    unescape_unicode,
};

use crate::options::OptionId;
use crate::records::Filler;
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
/// builder.newline("baz");
/// assert_eq!(
///     builder.build(),
///     vec![
///         Job::Text(vec!["foo".into(), "bar".into()].into()),
///         Job::Cutmark,
///         Job::Text(vec!["baz".into()].into()),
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
        self.jobs.push(Job::Text(lines(text).collect()));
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

    /// `-n`: appends to the last print command if it is a text block, else starts one
    /// (FR-TXT-02). The options of the font between them apply from this line on (Q-214); another
    /// setting is an error only with `--multi-label` (V26), so [`crate::resolve`] reports it.
    pub fn newline(&mut self, text: &str) {
        let Some(index) = self.open_block() else {
            return self.text(text);
        };
        let (before, settings) = self.jobs.split_at_mut(index + 1);
        let other = settings
            .iter()
            .find(|job| !matches!(job, Job::Font(_)))
            .and_then(setting_option);
        self.setting_inside_block = self.setting_inside_block.or(other);
        if let Some(Job::Text(block)) = before.last_mut() {
            let fonts = settings.iter().filter_map(|job| match job {
                Job::Font(setting) => Some(setting.clone()),
                _ => None,
            });
            // an earlier `-n` has taken over the first ones
            let new: Vec<_> = fonts.skip(block.fonts.len()).collect();
            let line = block.lines.len();
            block
                .fonts
                .extend(new.into_iter().map(|setting| (line, setting)));
            block.lines.extend(lines(text));
        }
    }

    /// The first setting between a text block and an `-n` that continues it, other
    /// than the options of the font.
    pub fn setting_inside_block(&self) -> Option<OptionId> {
        self.setting_inside_block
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

    /// `--font`, `--code-font`, `--font-size`: for the following text blocks until the next one of
    /// the same option (FR-CLI-03, Q-212).
    pub fn font(&mut self, setting: FontSetting) {
        self.jobs.push(Job::Font(setting));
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

    /// `--overlay` (FR-OUT-10): the next print command is drawn on top of the previous one; a
    /// following `-n` starts a new block. Its place is checked later (V46, V47).
    pub fn overlay(&mut self, overlay: Overlay) {
        self.jobs.push(Job::Overlay(overlay));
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
}

/// `text` split at real line breaks.
fn lines(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split('\n').map(str::to_owned)
}

/// The option of a job that is a setting for the following text blocks (`-a` and the options of
/// FR-TXT-07) and renders nothing; `None` for print commands (V26, V44).
pub(crate) fn setting_option(job: &Job) -> Option<OptionId> {
    use OptionId as Id;
    use VerticalSetting as Setting;
    let switch = |on: bool, yes, no| if on { yes } else { no };
    Some(match job {
        Job::Align(_) => Id::Align,
        Job::Font(FontSetting::Font(_)) => Id::Font,
        Job::Font(FontSetting::CodeFont(_)) => Id::CodeFont,
        Job::Font(FontSetting::SymbolFonts(_)) => Id::SymbolFonts,
        Job::Font(FontSetting::Size(_)) => Id::FontSize,
        Job::Vertical(setting) => match *setting {
            Setting::VAlign(_) => Id::VAlign,
            Setting::Distribution(_) => Id::LineDistribution,
            Setting::Spacing(_) => Id::LineSpacing,
            Setting::Gap(_) => Id::LineGap,
            Setting::VBox(_) => Id::VBox,
            Setting::VMargin(_) => Id::VMargin,
            Setting::TightLines(on) => switch(on, Id::TightLines, Id::NoTightLines),
            Setting::MaxLen(_) => Id::MaxLen,
            Setting::MaxFontSize(_) => Id::MaxFontSize,
            Setting::MinFontSize(_) => Id::MinFontSize,
            Setting::FixedLen(_) => Id::FixedLen,
            Setting::Wrap(on) => switch(on, Id::Wrap, Id::NoWrap),
            Setting::Rotate(on) => switch(on, Id::Rotate, Id::NoRotate),
            Setting::RotateRepeat(on) => switch(on, Id::RotateRepeat, Id::NoRotateRepeat),
            Setting::Angle(_) => Id::Angle,
            Setting::Flag(on) => switch(on, Id::Flag, Id::NoFlag),
            Setting::FoldMarks(on) => switch(on, Id::FoldMarks, Id::NoFoldMarks),
            Setting::CableDiameter(_) => Id::CableDiameter,
            Setting::Invert(on) => switch(on, Id::Invert, Id::NoInvert),
            Setting::Upright(on) => switch(on, Id::Vertical, Id::NoVertical),
            Setting::ColumnGap(_) => Id::ColumnGap,
            Setting::DrawViewBox(_) => Id::DrawViewBox,
            Setting::DrawStroke(_) => Id::DrawStroke,
            Setting::DrawFill(on) => switch(on, Id::DrawFill, Id::NoDrawFill),
            Setting::ImageThreshold(_) => Id::ImageThreshold,
            Setting::Dither(dither) => switch(
                dither != pt_print_render::Dither::Off,
                Id::Dither,
                Id::NoDither,
            ),
            Setting::Frame(frame) => switch(frame.is_some(), Id::Frame, Id::NoFrame),
            Setting::FrameStroke(_) => Id::FrameStroke,
            Setting::Ligatures(_) => Id::Ligatures,
            Setting::Direction(_) => Id::Direction,
        },
        _ => return None,
    })
}

/// The settings of the only label without `--multi-label` (FR-CLI-03, Q-194): each once, before
/// all print commands, as they apply to the whole label.
///
/// # Errors
/// The first option that is given with different values; the positive form of a switch.
pub(crate) fn label_settings(jobs: &[Job]) -> Result<Vec<Job>, OptionId> {
    let option = |job: &Job| setting_option(job).map(OptionId::switched_on);
    let mut settings: Vec<Job> = Vec::new();
    for job in jobs {
        let Some(setting) = option(job) else {
            continue;
        };
        match settings
            .iter()
            .find(|earlier| option(earlier) == Some(setting))
        {
            None => settings.push(job.clone()),
            Some(earlier) if earlier == job => {}
            Some(_) => return Err(setting),
        }
    }
    Ok(settings)
}

/// Splits the lines of the text blocks at `\n` (backslash + n, FR-TXT-01); with `latex` not
/// inside a formula, whose escapes depend on `markdown` (FR-TEX-01). Lines from `files` are not split
/// (FR-TXT-08). Then replaces the placeholders of `record` in all lines, QR codes and image paths
/// (FR-EXT-08), and `\uHHHH` and `\u{H…}` in the lines that were split (Q-211). The number of jobs
/// stays.
///
/// # Errors
/// [`ValidationError::InvalidCharacter`] for a `\u` that is no character for a label,
/// [`ValidationError::UnknownPlaceholder`].
pub(crate) fn split_escaped(
    jobs: &[Job],
    files: &[TextFile],
    latex: bool,
    markdown: bool,
    record: Option<&Filler>,
) -> Result<Vec<Job>, ValidationError> {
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
    jobs.iter()
        .enumerate()
        .map(|(index, job)| match job {
            Job::Text(block) => {
                let from_file = files
                    .iter()
                    .find(|file| file.job == index)
                    .map_or(0, |file| file.lines);
                let mut lines = Vec::with_capacity(block.lines.len());
                // where each line starts after the split
                let mut starts = Vec::with_capacity(block.lines.len());
                for (index, line) in block.lines.iter().enumerate() {
                    starts.push(lines.len());
                    if index < from_file {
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
                Ok(Job::Text(TextBlock { lines, fonts }))
            }
            job => Ok(match record {
                Some(record) => record.fill_job(job)?,
                None => job.clone(),
            }),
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
        match split_escaped(&builder.build(), &[], latex, false, None)
            .unwrap()
            .swap_remove(0)
        {
            Job::Text(block) => block.lines,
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
        builder.newline("a");
        builder.newline("b\nc");
        builder.pad(Length::Px(5));
        builder.newline("d");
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
        builder.newline("8");
        builder.text("1\n2\n3\n4\n5\n6\n7\n8\n9");
        let lines: Vec<usize> = builder
            .build()
            .iter()
            .map(|job| match job {
                Job::Text(block) => block.lines.len(),
                _ => 0,
            })
            .collect();
        assert_eq!(lines, [8, 9]);
    }
    #[test]
    fn q_194_newline_after_a_setting_continues_the_block() {
        let mut builder = JobListBuilder::new();
        builder.text("a");
        builder.align(Align::Right);
        builder.newline("b");
        assert_eq!(builder.setting_inside_block(), Some(OptionId::Align));
        assert_eq!(
            builder.build(),
            vec![text(&["a", "b"]), Job::Align(Align::Right)]
        );
    }

    #[test]
    fn q_214_fonts_from_a_line_on() {
        let font = |name: &str| FontSetting::Font(name.into());
        let size = FontSetting::Size(pt_print_render::FontSize::points(8));
        let mut builder = JobListBuilder::new();
        builder.text(r"a\nb");
        builder.font(font("X"));
        builder.newline(r"c\nd");
        builder.font(size.clone());
        builder.newline("e");
        builder.newline("f");
        builder.font(font("Y"));
        assert_eq!(builder.setting_inside_block(), None);
        let jobs = builder.build();
        // they stay in the list for the following text blocks
        assert_eq!(
            jobs[1..],
            [
                Job::Font(font("X")),
                Job::Font(size.clone()),
                Job::Font(font("Y"))
            ]
        );
        let block = |job: &Job| match job {
            Job::Text(block) => block.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(block(&jobs[0]).fonts, [(1, font("X")), (2, size.clone())]);
        // `\n` lines inherit the font of their text
        let split = block(&split_escaped(&jobs, &[], false, false, None).unwrap()[0]);
        assert_eq!(split.lines, ["a", "b", "c", "d", "e", "f"]);
        assert_eq!(split.fonts, [(2, font("X")), (4, size)]);
    }

    #[test]
    fn q_214_other_setting_among_fonts() {
        let mut builder = JobListBuilder::new();
        builder.text("a");
        builder.font(FontSetting::Font("X".into()));
        builder.align(Align::Right);
        builder.newline("b");
        assert_eq!(builder.setting_inside_block(), Some(OptionId::Align));
    }

    #[test]
    fn q_194_settings_of_the_only_label() {
        let invert = |on| Job::Vertical(VerticalSetting::Invert(on));
        let jobs = [
            text(&["a"]),
            Job::Align(Align::Right),
            Job::Cutmark,
            invert(false),
            Job::Align(Align::Right),
        ];
        assert_eq!(
            label_settings(&jobs),
            Ok(vec![Job::Align(Align::Right), invert(false)])
        );
        let twice = |a, b| label_settings(&[a, text(&["a"]), b]);
        assert_eq!(
            twice(Job::Align(Align::Left), Job::Align(Align::Right)),
            Err(OptionId::Align)
        );
        assert_eq!(twice(invert(true), invert(false)), Err(OptionId::Invert));
    }
}
