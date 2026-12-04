//! The `pt-print` command line (NFA-12, layer "CLI").
//!
//! A thin adapter: parse the command line ([`args`]), map it to the core's `Arguments`, call
//! the core and turn results and errors into the specified messages and exit codes (chapter 10).
//! All effects go through [`Env`], so tests run [`run`] in-process (NFA-14, `CliRunner`).

pub mod args;
mod messages;

use std::ffi::OsString;
use std::io::{Read, Write};

use pt_print_core::{
    BluetoothConnector, Clock, ConfigValues, DeviceDiscovery, Devices, Event, FileImageSource,
    FontProvider, LabelRequest, Outcome, Ports, Reporter, execute, resolve,
};

pub use messages::exit;

use crate::args::{ArgsError, ParseNotes, Parsed};

/// Everything the CLI touches outside the process (NFA-14).
///
/// Environment variables, `lp` and the image viewer are added with the milestones that use them.
pub struct Env<'a> {
    /// Standard output.
    pub stdout: &'a mut dyn Write,
    /// Standard error.
    pub stderr: &'a mut dyn Write,
    /// Standard input (image path `-`, FA-IMG-03).
    pub stdin: &'a mut dyn Read,
    /// Font lookup (FA-TXT-03).
    pub fonts: &'a mut dyn FontProvider,
    /// USB enumeration (FA-USB-01).
    pub discovery: &'a mut dyn DeviceDiscovery,
    /// Bluetooth RFCOMM connections (FA-BT-01).
    pub bluetooth: &'a mut dyn BluetoothConnector,
    /// Time source for status polling and timeouts (FA-USB-03, FA-STS-02).
    pub clock: &'a dyn Clock,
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
    run_request(&request, env)
}

/// Prints events as they happen; remembers the first write error.
struct StreamReporter<'w> {
    stdout: &'w mut dyn Write,
    stderr: &'w mut dyn Write,
    debug: bool,
    error: Option<std::io::Error>,
}

impl Reporter for StreamReporter<'_> {
    fn report(&mut self, event: Event) {
        let Some((stream, text)) = messages::event(&event, self.debug) else {
            return;
        };
        let target: &mut dyn Write = match stream {
            messages::Stream::Out => self.stdout,
            messages::Stream::Err => self.stderr,
        };
        if let Err(error) = writeln!(target, "{text}") {
            self.error.get_or_insert(error);
        }
    }
}

/// Runs the request and maps the outcome to output and exit code.
fn run_request(request: &LabelRequest, env: &mut Env<'_>) -> std::io::Result<u8> {
    let debug = request.settings.debug;
    let mut reporter = StreamReporter {
        stdout: &mut *env.stdout,
        stderr: &mut *env.stderr,
        debug,
        error: None,
    };
    let result = {
        let mut images = FileImageSource::new(&mut *env.stdin);
        let mut ports = Ports {
            fonts: &mut *env.fonts,
            images: &mut images,
        };
        let mut devices = Devices {
            discovery: &mut *env.discovery,
            bluetooth: &mut *env.bluetooth,
            clock: env.clock,
        };
        execute(request, &mut ports, &mut devices, &mut reporter)
    };
    if let Some(error) = reporter.error {
        return Err(error);
    }
    match result {
        Ok(Outcome::Png(Some(written))) => {
            writeln!(env.stdout, "{}", messages::png_written(&written))?;
        }
        Ok(Outcome::Info(report)) => write!(env.stdout, "{}", messages::info(&report, debug))?,
        Ok(Outcome::Png(None) | Outcome::Cut | Outcome::Printed { .. }) => {}
        Err(error) => {
            let (text, code) = messages::use_case_error(&error);
            write!(env.stderr, "{text}")?;
            return Ok(code);
        }
    }
    Ok(exit::SUCCESS)
}
