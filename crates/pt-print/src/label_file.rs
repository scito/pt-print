// SPDX-License-Identifier: GPL-3.0-only
//! The image of a label as a file for another program: `lp` (FR-LP-01) and the image viewer
//! (FR-PRV-01).

use std::path::{Path, PathBuf};

use tempfile::TempDir;

/// Start of the names of the temporary directories for `lp`; previews have their own.
pub(crate) const DIR_PREFIX: &str = "pt-print-";

/// The image in such a directory.
pub(crate) const FILE_NAME: &str = "label.png";

/// Writes `png` to a file in a directory of its own in `parent`, whose name starts with `prefix`;
/// both are deleted with the returned directory.
///
/// # Errors
/// If the directory or the file cannot be written.
pub(crate) fn write(
    parent: &Path,
    prefix: &str,
    png: &[u8],
) -> std::io::Result<(TempDir, PathBuf)> {
    let dir = tempfile::Builder::new().prefix(prefix).tempdir_in(parent)?;
    let file = dir.path().join(FILE_NAME);
    std::fs::write(&file, png)?;
    Ok((dir, file))
}
