// SPDX-License-Identifier: GPL-3.0-only
//! `--overlay` and `--below`, which join two print commands to one element (FR-OUT-10, FR-OUT-11).

use pt_print_render::Job;

use crate::entry::Entry;
use crate::options::OptionId;
use crate::validate::ValidationError;

/// The option of a job that joins two print commands.
pub(crate) fn joint_option(job: &Job) -> Option<OptionId> {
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
