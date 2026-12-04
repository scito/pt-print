//! `CliRunner`: runs the CLI in-process and captures exit code and output (NFA-14).
//!
//! Grows with the milestones: transport mocks, `lp`, preview input, config directory.

// Test code: helpers outside #[test] functions may panic too.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::ffi::OsString;

/// Result of one run.
#[derive(Debug)]
pub struct Outcome {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

/// Runs `pt_print::run` like the binary, without starting a process.
#[derive(Debug, Default)]
pub struct CliRunner;

impl CliRunner {
    pub fn new() -> Self {
        Self
    }

    /// Runs with `args` (without the program name).
    #[allow(clippy::unused_self)] // the runner gets mocks and settings in later milestones
    pub fn invoke<I, S>(&self, args: I) -> Outcome
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let command_line: Vec<OsString> = std::iter::once("pt-print".into())
            .chain(args.into_iter().map(Into::into))
            .collect();
        let code = {
            let mut env = pt_print::Env {
                stdout: &mut stdout,
                stderr: &mut stderr,
            };
            pt_print::run(command_line, &mut env)
        };
        Outcome {
            code,
            stdout: String::from_utf8(stdout).expect("stdout is UTF-8"),
            stderr: String::from_utf8(stderr).expect("stderr is UTF-8"),
        }
    }
}

impl Outcome {
    /// Asserts exit code 1 and exactly `pt-print: <message>: <strerror>` on stderr.
    #[track_caller]
    pub fn assert_validation(&self, message: &str, strerror: &str) {
        assert_eq!(
            self.stderr,
            format!("pt-print: {message}: {strerror}\n"),
            "{self:?}"
        );
        assert_eq!(self.code, 1, "{self:?}");
    }

    #[track_caller]
    pub fn assert_einval(&self, message: &str) {
        self.assert_validation(message, "Invalid argument");
    }
}
