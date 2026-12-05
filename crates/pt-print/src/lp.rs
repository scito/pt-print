// SPDX-License-Identifier: GPL-3.0-only
//! The `lp` adapter (FR-LP-01): temporary PNG, `lp <args…> <file>`, cleanup.

use std::ffi::OsString;
use std::process::{Command, Stdio};

use pt_print_core::{SpoolError, Spooler};

/// Runs the CUPS command `lp`.
#[derive(Debug, Clone)]
pub struct LpCommand {
    program: OsString,
}

impl Default for LpCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl LpCommand {
    /// `lp` from `PATH`.
    pub fn new() -> Self {
        Self::with_program("lp")
    }

    /// Another program in place of `lp` (tests).
    pub fn with_program(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
        }
    }
}

impl Spooler for LpCommand {
    fn print(&mut self, png: &[u8], args: &[String]) -> Result<Vec<u8>, SpoolError> {
        let failed = |error: std::io::Error| SpoolError::Failed(error.to_string());
        // Deleted when dropped, also on errors (FR-LP-01).
        let dir = tempfile::Builder::new()
            .prefix("pt-print-")
            .tempdir()
            .map_err(failed)?;
        let file = dir.path().join("label.png");
        std::fs::write(&file, png).map_err(failed)?;
        let output = Command::new(&self.program)
            .args(args)
            .arg(&file)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => SpoolError::NotFound,
                _ => failed(error),
            })?;
        if output.status.success() {
            return Ok(output.stdout);
        }
        let Some(code) = output.status.code() else {
            return Err(SpoolError::Failed(output.status.to_string()));
        };
        let text = if output.stderr.trim_ascii().is_empty() {
            &output.stdout
        } else {
            &output.stderr
        };
        Err(SpoolError::Exited {
            code,
            output: String::from_utf8_lossy(text.trim_ascii()).into_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // echo, cat, sh and false: not on Windows (CI, FR-PLT-04)
    #[cfg(unix)]
    #[test]
    fn fr_lp_01_passes_arguments_then_file_and_returns_stdout() {
        let output = LpCommand::with_program("echo")
            .print(b"png", &["-d".into(), "Label Printer".into()])
            .unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text.starts_with("-d Label Printer /"), "{text}");
        assert!(text.trim_end().ends_with("/label.png"), "{text}");
    }

    // echo, cat, sh and false: not on Windows (CI, FR-PLT-04)
    #[cfg(unix)]
    #[test]
    fn fr_lp_01_file_holds_the_png_and_is_deleted() {
        let output = LpCommand::with_program("cat")
            .print(b"PNG bytes", &[])
            .unwrap();
        assert_eq!(output, b"PNG bytes");
        let path =
            String::from_utf8(LpCommand::with_program("echo").print(b"x", &[]).unwrap()).unwrap();
        assert!(!std::path::Path::new(path.trim_end()).exists());
    }

    #[test]
    fn fr_lp_01_not_found() {
        let error = LpCommand::with_program("pt-print-no-such-lp")
            .print(b"x", &[])
            .unwrap_err();
        assert_eq!(error.to_string(), "lp command not found");
    }

    // echo, cat, sh and false: not on Windows (CI, FR-PLT-04)
    #[cfg(unix)]
    #[test]
    fn fr_lp_01_exit_code_and_output() {
        let error = LpCommand::with_program("sh")
            .print(
                b"x",
                &[
                    "-c".into(),
                    "echo 'lp: The printer does not exist.' >&2; exit 2".into(),
                ],
            )
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "lp command exited 2: lp: The printer does not exist."
        );
        let error = LpCommand::with_program("false")
            .print(b"x", &[])
            .unwrap_err();
        assert_eq!(error.to_string(), "lp command exited 1: ");
    }
}
