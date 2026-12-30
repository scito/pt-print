// SPDX-License-Identifier: GPL-3.0-only
//! What the command line puts in order: print commands, settings, files and cuts (FR-CLI-03).

use pt_print_render::{Job, Setting};

use crate::text_file::TextFile;

/// One entry of the command line at its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A print command or a setting.
    Job(Job),
    /// A text block that starts with the content of a file or stdin (FR-TXT-08, FR-CLI-01).
    File(TextFile),
    /// `-C`: cut here (FR-CUT, Q-92).
    Cut,
}

impl From<Job> for Entry {
    fn from(job: Job) -> Self {
        Self::Job(job)
    }
}

impl From<Setting> for Entry {
    fn from(setting: Setting) -> Self {
        Self::Job(Job::Setting(setting))
    }
}

impl Entry {
    /// Whether it has a place among the print commands (no setting and no cut).
    pub fn is_print_command(&self) -> bool {
        match self {
            Self::Job(job) => job.is_visible(),
            Self::File(_) => true,
            Self::Cut => false,
        }
    }

    /// The setting, if it is one.
    pub fn setting(&self) -> Option<&Setting> {
        match self {
            Self::Job(job) => job.setting(),
            Self::File(_) | Self::Cut => None,
        }
    }

    /// The file, if it is one.
    pub fn file(&self) -> Option<&TextFile> {
        match self {
            Self::File(file) => Some(file),
            Self::Job(_) | Self::Cut => None,
        }
    }

    /// The job for the renderer: a file is a text block; a cut is none.
    pub fn job(&self) -> Option<Job> {
        match self {
            Self::Job(job) => Some(job.clone()),
            Self::File(file) => Some(Job::Text(file.block())),
            Self::Cut => None,
        }
    }
}
