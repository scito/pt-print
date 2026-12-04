//! The `pt-print` command line (NFA-12, layer "CLI").
//!
//! A thin adapter: parse the command line ([`args`]), map it to the core's `Arguments`, call
//! the core and turn results and errors into the specified messages and exit codes (chapter 10).
//! All effects go through [`Env`], so tests run [`run`] in-process (NFA-14, `CliRunner`).

pub mod args;
mod messages;

use std::ffi::OsString;
use std::io::Write;

use pt_print_core::{Action, ConfigValues, resolve};

pub use messages::exit;

use crate::args::{ArgsError, ParseNotes, Parsed};

/// Everything the CLI touches outside the process (NFA-14).
///
/// M1 needs only the output streams; stdin, environment variables, transport factories, clock,
/// `lp` and the image viewer are added with the milestones that use them.
pub struct Env<'a> {
    /// Standard output.
    pub stdout: &'a mut dyn Write,
    /// Standard error.
    pub stderr: &'a mut dyn Write,
}

/// Runs `pt-print` with `args` (including the program name) and returns the exit code.
pub fn run<I, T>(args: I, env: &mut Env<'_>) -> u8
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    match try_run(args, env) {
        Ok(code) => code,
        // Output streams that cannot be written: nothing left to report.
        Err(_) => exit::FAILURE,
    }
}

fn try_run<I, T>(args: I, env: &mut Env<'_>) -> std::io::Result<u8>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let mut notes = ParseNotes::default();
    let parsed = args::parse(args, &mut notes);
    if notes.unknown_alignment {
        writeln!(env.stdout, "unknown alignment, defaulting to left")?;
    }
    let arguments = match parsed {
        Ok(Parsed::Text(text)) => {
            write!(env.stdout, "{text}")?;
            return Ok(exit::SUCCESS);
        }
        Ok(Parsed::Usage) => {
            write!(env.stdout, "{}", args::usage())?;
            return Ok(exit::SUCCESS);
        }
        Ok(Parsed::ListSupported) => {
            write!(
                env.stdout,
                "{}",
                messages::list_supported(pt_print_core::supported_printers())
            )?;
            return Ok(exit::SUCCESS);
        }
        Ok(Parsed::Run(arguments)) => arguments,
        Err(ArgsError::Syntax(error)) => {
            write!(env.stderr, "{}", messages::syntax_error(&error))?;
            return Ok(exit::USAGE);
        }
        Err(ArgsError::InvalidValue { option, value }) => {
            writeln!(
                env.stderr,
                "{}: invalid value for --{option}: '{value}'",
                args::PROGRAM
            )?;
            return Ok(exit::FAILURE);
        }
        Err(ArgsError::Validation(error)) => {
            writeln!(env.stderr, "{}", messages::validation_error(&error))?;
            return Ok(exit::FAILURE);
        }
    };
    // Reading the configuration file follows in M6 (FA-CFG); until then the defaults apply.
    let request = match resolve(&arguments, &ConfigValues::default()) {
        Ok(request) => request,
        Err(error) => {
            writeln!(env.stderr, "{}", messages::validation_error(&error))?;
            return Ok(exit::FAILURE);
        }
    };
    let what = match request.action {
        Action::Cut(_) => "--cut",
        Action::Info(_) => "--info",
        Action::WritePng { .. } => "--write-png",
        Action::Print(_) => "printing",
    };
    writeln!(
        env.stderr,
        "{}: {what} is not implemented yet",
        args::PROGRAM
    )?;
    Ok(exit::FAILURE)
}
