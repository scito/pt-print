// SPDX-License-Identifier: GPL-3.0-only
//! `--overlay` and `--below`, which join two print commands to one element (FR-OUT-10, FR-OUT-11).

use pt_print_render::Job;

use crate::entry::Entry;
use crate::options::OptionId;
use crate::validate::ValidationError;

/// The option of a job that joins two print commands.
fn joint_option(job: &Job) -> Option<OptionId> {
    match job {
        Job::Overlay(_) => Some(OptionId::Overlay),
        Job::Below(_) => Some(OptionId::Below),
        Job::Text(_)
        | Job::Image { .. }
        | Job::Cutmark
        | Job::Pad(_)
        | Job::VLine(_)
        | Job::QrCode(_)
        | Job::SvgPath(_)
        | Job::Setting(_) => None,
    }
}

/// The option, `--overlay` or `--below`, that joins the print command at `index` with the one before
/// or after it (FR-OUT-10, FR-OUT-11). Settings between them do not matter.
pub(crate) fn joint_of(jobs: &[Job], index: usize) -> Option<OptionId> {
    fn next<'a>(others: impl Iterator<Item = &'a Job>) -> Option<OptionId> {
        let mut others = others.filter(|job| job.is_visible()).map(joint_option);
        let joint = others.next().flatten()?;
        // a print command on the other side of it
        others.next().filter(Option::is_none).map(|_| joint)
    }
    next(jobs.iter().take(index).rev()).or_else(|| next(jobs.iter().skip(index + 1)))
}

/// V46, V47, V59–V61: `--overlay` and `--below` stand between two print commands of the same label
/// (FR-OUT-10, FR-OUT-11), only one of the two in an element.
pub(crate) fn check_joints(entries: &[Entry]) -> Result<(), ValidationError> {
    // whether there is a print command before, the option that joined it, and the one after it
    let mut before = false;
    let mut joined = None;
    let mut joint = None;
    for entry in entries {
        let option = match entry {
            Entry::Job(job) => joint_option(job),
            Entry::File(_) | Entry::Cut => None,
        };
        if let (Some(waiting), true) = (joint, option.is_some() || *entry == Entry::Cut) {
            return Err(ValidationError::NothingAfter(waiting));
        }
        if let Some(option) = option {
            if !before {
                return Err(ValidationError::NothingBefore(option));
            }
            if joined.is_some_and(|joined| joined != option) {
                return Err(ValidationError::BelowWithOverlay);
            }
            joint = Some(option);
        } else if *entry == Entry::Cut {
            (before, joined) = (false, None);
        } else if entry.is_print_command() {
            (before, joined, joint) = (true, joint, None);
        }
    }
    joint.map_or(Ok(()), |waiting| {
        Err(ValidationError::NothingAfter(waiting))
    })
}

#[cfg(test)]
mod tests {
    use pt_print_render::{Align, Length, Overlay, Setting};

    use super::*;

    #[test]
    fn fr_out_10_overlaid_print_commands() {
        let line = || Job::VLine(Length::Px(1));
        let over = || Job::Overlay(Overlay::Black);
        let jobs = [
            line(),
            line(),
            over(),
            Job::Setting(Setting::Align(Align::Right)),
            line(),
            Job::Setting(Setting::Align(Align::Left)),
            over(),
            line(),
            line(),
        ];
        let overlaid = [0, 1, 4, 7, 8].map(|index| joint_of(&jobs, index).is_some());
        assert_eq!(overlaid, [false, true, true, true, false]);
        // --overlay without an element before or after it
        assert_eq!(joint_of(&[over(), line(), over()], 1), None);
        // the option that joins them
        let rows = [line(), Job::Below(None), line()];
        assert_eq!(joint_of(&rows, 2), Some(OptionId::Below));
        assert_eq!(joint_of(&jobs, 1), Some(OptionId::Overlay));
    }
}
