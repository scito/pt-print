// SPDX-License-Identifier: GPL-3.0-only
//! The options that the errors of this crate name.

use std::fmt;

/// An option that an error of the rendering names; `Display` is its long name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutOption {
    /// `--markdown` (FR-MD).
    Markdown,
    /// `--latex` (FR-TEX).
    Latex,
}

impl fmt::Display for LayoutOption {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Markdown => "markdown",
            Self::Latex => "latex",
        })
    }
}
