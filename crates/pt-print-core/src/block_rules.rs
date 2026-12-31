// SPDX-License-Identifier: GPL-3.0-only
//! Rules on the order-dependent options that apply for a text block (FR-CLI-03, FR-CLI-06).

use pt_print_render::{Angle, FontSize, Job, JobSettings, Setting, joint};

use crate::global::Switch;
use crate::joints::joint_option;
use crate::options::OptionId;
use crate::request::Settings;
use crate::settings::setting_option;
use crate::validate::ValidationError;

/// V15–V20, V30–V34, V36–V39, V48, V62, V63: the settings of every text block, after the configuration keys
/// and the options before it (FR-CLI-03, Q-143, Q-144 (3), Q-147).
pub(crate) fn check_blocks(jobs: &[Job], settings: &Settings) -> Result<(), ValidationError> {
    let mut current = settings.job.clone();
    let mut angle_given = false;
    let mut used = Used::default();
    for (index, job) in jobs.iter().enumerate() {
        // V48 (Q-197 (3)), V62 (Q-257 (5)): flag labels can't be joined, marks and padding have the
        // width of the tape, so they are no row
        let alone = match job {
            Job::Text(_) if current.flag => Some(OptionId::Flag),
            Job::Cutmark => Some(OptionId::Cutmark),
            Job::Pad(_) => Some(OptionId::Pad),
            _ => None,
        };
        let joint = joint(jobs, index).and_then(joint_option);
        if let (Some(option), Some(joint)) = (alone, joint)
            && (option == OptionId::Flag || joint == OptionId::Below)
        {
            return Err(ValidationError::JoinedWith(joint, option));
        }
        match job {
            Job::Setting(setting) => {
                angle_given |= matches!(setting, Setting::Angle(_));
                current.apply(setting.clone());
            }
            Job::Text(_) => {
                let block = Block {
                    settings: &current,
                    markdown: settings.switches.is_on(Switch::Markdown),
                    latex: settings.switches.is_on(Switch::Latex),
                    angle_given,
                };
                if let Some(violated) = block.violation() {
                    return Err(violated);
                }
                used.add(&current);
            }
            _ => {}
        }
    }
    used.check(jobs)
}

/// A text block and what applies for it.
struct Block<'a> {
    settings: &'a JobSettings,
    markdown: bool,
    latex: bool,
    /// `--angle` of the command line applies, not only the configuration key.
    angle_given: bool,
}

impl Block<'_> {
    /// The first rule the block violates, in the order of the list.
    fn violation(&self) -> Option<ValidationError> {
        use ValidationError as Error;
        let block = self.settings;
        let without_length = block.max_len.is_none() && block.fixed_len.is_none();
        let spacing = block.line_spacing.is_some() || block.line_gap.is_some();
        [
            // V36, V38 (Q-155)
            self.upright_conflict().map(Error::VerticalWith),
            (block.upright && block.angle == Angle::Half).then_some(Error::VerticalUpsideDown),
            // V17, V34, V16 (Q-148 (1))
            (block.flag && block.rotate_repeat).then_some(Error::FlagWithRepeat),
            (block.flag && self.angle_given).then_some(Error::AngleWithFlag),
            (block.flag && without_length).then_some(Error::FlagWithoutLength),
            // V30 (Q-143)
            (block.tight_lines && spacing).then_some(Error::TightLinesWithSpacing),
            // V15, V18, V16 (Q-147)
            (block.rotate && block.rotate_repeat).then_some(Error::RotateAndRepeat),
            (block.wrap && block.rotated()).then_some(Error::WrapRotated),
            (block.rotate_repeat && without_length).then_some(Error::RepeatWithoutLength),
            // V20, V39, V16 (Q-146 (1))
            (block.wrap && self.markdown).then_some(Error::MarkdownWithWrap),
            (block.wrap && self.latex).then_some(Error::LatexWithWrap),
            (block.wrap && without_length).then_some(Error::WrapWithoutLength),
            // V31, also with the default minimum (Q-144 (3))
            self.size_conflict()
                .map(|(min, max)| Error::MinAboveMax(min, max)),
            // V32 (Q-145 (3))
            (block.fixed_len.is_some() && block.max_len.is_some())
                .then_some(Error::FixedLenWithMaxLen),
        ]
        .into_iter()
        .flatten()
        .next()
    }

    /// The first option that `--vertical` can't be combined with (V36).
    fn upright_conflict(&self) -> Option<OptionId> {
        let block = self.settings;
        [
            (block.rotate, OptionId::Rotate),
            (block.rotate_repeat, OptionId::RotateRepeat),
            (block.wrap, OptionId::Wrap),
            (block.flag, OptionId::Flag),
            (self.markdown, OptionId::Markdown),
            (self.latex, OptionId::Latex),
        ]
        .into_iter()
        .find_map(|(applies, option)| (block.upright && applies).then_some(option))
    }

    /// `--min-font-size` and `--max-font-size` if the minimum is the larger one (V31).
    fn size_conflict(&self) -> Option<(FontSize, FontSize)> {
        let min = self.settings.min_size();
        let max = self.settings.max_font_size.filter(|max| min > *max)?;
        Some((min, max))
    }
}

/// The kinds of layout that apply for at least one text block.
#[derive(Default)]
struct Used {
    rotated: bool,
    upright: bool,
    flag: bool,
}

impl Used {
    fn add(&mut self, block: &JobSettings) {
        self.rotated |= block.rotated() || block.upright;
        self.upright |= block.upright;
        self.flag |= block.flag;
    }

    /// V33, V37, V63, V19: options without effect; the configuration keys alone are no error.
    fn check(&self, jobs: &[Job]) -> Result<(), ValidationError> {
        let first = |wanted: &[OptionId]| {
            jobs.iter()
                .filter_map(Job::setting)
                .map(setting_option)
                .find(|option| wanted.contains(option))
        };
        if !self.rotated && first(&[OptionId::Angle]).is_some() {
            return Err(ValidationError::AngleWithoutRotation);
        }
        if !self.upright && first(&[OptionId::ColumnGap]).is_some() {
            return Err(ValidationError::ColumnGapWithoutVertical);
        }
        let stacked = jobs.iter().any(|job| matches!(job, Job::Below(_)));
        if !stacked && first(&[OptionId::RowGap]).is_some() {
            return Err(ValidationError::RowGapWithoutBelow);
        }
        let of_flag = [
            OptionId::FoldMarks,
            OptionId::NoFoldMarks,
            OptionId::CableDiameter,
        ];
        match first(&of_flag) {
            Some(option) if !self.flag => Err(ValidationError::RequiresFlag(option)),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pt_print_render::{Length, LineDistribution};

    /// The violated rule of a text block with `settings`.
    fn violation(settings: &JobSettings) -> Option<ValidationError> {
        Block {
            settings,
            markdown: false,
            latex: false,
            angle_given: false,
        }
        .violation()
    }

    #[test]
    fn fr_lay_03_limits() {
        let mut block = JobSettings::default();
        assert_eq!(violation(&block), None);
        block.apply(Setting::MaxFontSize(Some(FontSize::points(3))));
        // V31 also with the default minimum
        assert_eq!(
            violation(&block),
            Some(ValidationError::MinAboveMax(
                FontSize::points(4),
                FontSize::points(3)
            ))
        );
        block.apply(Setting::MinFontSize(FontSize::points(3)));
        assert_eq!(violation(&block), None);
        block.apply(Setting::MaxFontSize(None));
        // V16
        block.apply(Setting::Wrap(true));
        assert_eq!(violation(&block), Some(ValidationError::WrapWithoutLength));
        block.apply(Setting::MaxLen(Some(Length::mm(30))));
        assert_eq!(violation(&block), None);
        block.apply(Setting::MaxLen(None));
        // V32
        block.apply(Setting::FixedLen(Some(Length::mm(20))));
        assert_eq!(violation(&block), None);
        block.apply(Setting::MaxLen(Some(Length::mm(30))));
        assert_eq!(violation(&block), Some(ValidationError::FixedLenWithMaxLen));
        block.apply(Setting::FixedLen(None));
        assert_eq!(violation(&block), None);
    }

    #[test]
    fn v30_only_with_a_distance() {
        let mut block = JobSettings::default();
        block.apply(Setting::TightLines(true));
        block.apply(Setting::Distribution(LineDistribution::Stack));
        assert_eq!(violation(&block), None);
        block.apply(Setting::Gap(Some(Length::Px(4))));
        assert_eq!(
            violation(&block),
            Some(ValidationError::TightLinesWithSpacing)
        );
    }
}
