// SPDX-License-Identifier: GPL-3.0-only
//! The `pt-print` command line (NFR-12, layer "CLI").
//!
//! A thin adapter: parse the command line ([`args`]), map it to the core's `Arguments`, call
//! the core and turn results and errors into the specified messages and exit codes (chapter 10).
//! All effects go through [`Env`], so tests run [`run`] in-process (NFR-14, `CliRunner`).

pub mod args;
pub mod completion;
pub mod lp;
mod messages;
pub mod preview;

use std::cell::RefCell;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use pt_print_core::{
    Bitmap, BluetoothConnector, Clock, ConfigError, ConfigValues, DeviceDiscovery, Devices, Event,
    FileImageSource, FontProvider, FontQuery, FoundFonts, Outcome, OverviewError, Platform, Ports,
    PrepareError, Prepared, Preview, Reporter, Spooler, SymbolList, debug_and_quiet, execute,
    parse_config, prepare,
};

pub use messages::exit;

use crate::args::{ArgsError, List, Parsed};
use crate::preview::{ConsolePreview, ImageViewer, is_graphical};

/// Everything the CLI touches outside the process (NFR-14).
pub struct Env<'a> {
    /// Standard output.
    pub stdout: &'a mut dyn Write,
    /// Standard error.
    pub stderr: &'a mut dyn Write,
    /// Standard input (image path `-`, FR-IMG-03).
    pub stdin: &'a mut dyn Read,
    /// Font lookup (FR-TXT-03).
    pub fonts: &'a mut dyn FontProvider,
    /// USB enumeration (FR-USB-01).
    pub discovery: &'a mut dyn DeviceDiscovery,
    /// Bluetooth RFCOMM connections (FR-BT-01).
    pub bluetooth: &'a mut dyn BluetoothConnector,
    /// Time source for status polling and timeouts (FR-USB-03, FR-STS-02).
    pub clock: &'a dyn Clock,
    /// The platform whose options, help and rules apply (chapter 18); the binary passes the
    /// platform it is built for.
    pub platform: Platform,
    /// The default configuration file (FR-CFG-01); `None` if the home directory is unknown.
    pub config_path: Option<PathBuf>,
    /// Whether stdin is a terminal (FR-PRV-01).
    pub stdin_is_terminal: bool,
    /// Environment variables (`DISPLAY`, `WAYLAND_DISPLAY`: FR-PRV-01).
    pub vars: &'a dyn Fn(&str) -> Option<OsString>,
    /// Image viewer for `--preview` (FR-PRV-01).
    pub viewer: &'a mut dyn ImageViewer,
    /// Directory for temporary files of the preview (FR-PRV-01).
    pub temp_dir: PathBuf,
    /// `lp` (FR-LP-01).
    pub spooler: &'a mut dyn Spooler,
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

/// `--list-symbols`: the symbols for the words, without words the groups or with `--force` all
/// symbols (FR-INF-03).
fn list_symbols(list: &List, env: &mut Env<'_>) -> std::io::Result<u8> {
    let words = &list.words;
    let found = match pt_print_core::list_symbols(words, list.force) {
        SymbolList::Groups(groups) => {
            write!(env.stdout, "{}", messages::symbol_groups(groups))?;
            return Ok(exit::SUCCESS);
        }
        SymbolList::Symbols(found) => found,
    };
    if found.is_empty() {
        writeln!(env.stderr, "no symbol found for '{words}'")?;
        return Ok(exit::FAILURE);
    }
    let text = messages::symbol_list(&found, list.verbose);
    match &list.picture {
        Some(picture) => show_list(&text, env, |_| {
            pt_print_core::symbol_picture(words, &found, picture.size)
        }),
        None => write!(env.stdout, "{text}").map(|()| exit::SUCCESS),
    }
}

/// `--list-fonts`: the families with all words in their name, without words all, with `--force`
/// also their members (FR-EXT-13).
fn list_fonts(list: &List, query: &FontQuery, env: &mut Env<'_>) -> std::io::Result<u8> {
    let FoundFonts {
        fonts: found,
        hidden,
    } = query.find(&mut *env.fonts, list.force);
    if found.is_empty() {
        match hidden {
            0 => writeln!(env.stderr, "no font found for '{}'", query.given())?,
            _ => writeln!(env.stderr, "{}", messages::hidden_fonts(hidden))?,
        }
        return Ok(exit::FAILURE);
    }
    let text = messages::font_list(&found, list.verbose);
    let code = match &list.picture {
        Some(picture) => show_list(&text, env, |fonts| {
            query.picture(&found, picture.sample.as_deref(), picture.size, fonts)
        })?,
        None => write!(env.stdout, "{text}").map(|()| exit::SUCCESS)?,
    };
    // after the list, which may be longer than the window
    if hidden > 0 && !list.quiet && code == exit::SUCCESS {
        env.stdout.flush()?;
        writeln!(env.stderr, "{}", messages::hidden_fonts(hidden))?;
    }
    Ok(code)
}

/// Shows a list with its picture (FR-EXT-15); errors come before the list.
fn show_list(
    text: &str,
    env: &mut Env<'_>,
    draw: impl FnOnce(&mut dyn FontProvider) -> Result<Bitmap, OverviewError>,
) -> std::io::Result<u8> {
    let graphical = is_graphical_on(env);
    let shown = {
        let mut preview = ConsolePreview {
            stdout: &RefCell::new(&mut *env.stdout),
            stdin: &RefCell::new(&mut *env.stdin),
            viewer: &mut *env.viewer,
            terminal: env.stdin_is_terminal,
            graphical,
            temp_dir: &env.temp_dir,
        };
        preview
            .check()
            .map_err(|error| error.to_string())
            .and_then(|()| {
                let picture = draw(&mut *env.fonts).map_err(|error| error.to_string())?;
                let png = picture.to_png().map_err(|error| error.to_string())?;
                preview
                    .show_with(&png, text)
                    .map_err(|error| error.to_string())
            })
    };
    match shown {
        Ok(()) => Ok(exit::SUCCESS),
        Err(error) => {
            writeln!(env.stderr, "{error}")?;
            Ok(exit::FAILURE)
        }
    }
}

/// Whether an image viewer can open a window; only Linux checks it (FR-PLT-05).
fn is_graphical_on(env: &Env<'_>) -> bool {
    !env.platform.checks_graphical_environment() || is_graphical(env.vars)
}

/// `--list-connected-usb`: the connected printers (FR-EXT-02).
fn list_connected(verbose: bool, env: &mut Env<'_>) -> std::io::Result<u8> {
    Ok(match pt_print_core::list_connected(&mut *env.discovery) {
        Ok(printers) if printers.is_empty() => {
            writeln!(env.stderr, "{}", pt_print_core::PrinterError::NotFound)?;
            exit::NO_PRINTER
        }
        Ok(printers) => {
            write!(
                env.stdout,
                "{}",
                messages::connected_list(&printers, verbose)
            )?;
            exit::SUCCESS
        }
        Err(error) => {
            writeln!(env.stderr, "{error}")?;
            exit::NO_PRINTER
        }
    })
}

/// `--list-bluetooth`: the paired printers (FR-EXT-14).
fn list_bluetooth(verbose: bool, env: &mut Env<'_>) -> std::io::Result<u8> {
    Ok(match pt_print_core::list_paired(&mut *env.bluetooth) {
        Ok(printers) => {
            let states =
                verbose.then(|| pt_print_core::paired_states(&mut *env.bluetooth, &printers));
            write!(
                env.stdout,
                "{}",
                messages::paired_list(&printers, states.as_deref())
            )?;
            exit::SUCCESS
        }
        Err(error) => {
            writeln!(env.stderr, "{error}")?;
            exit::NO_PRINTER
        }
    })
}

/// `--version`, with `-v` the build (FR-CLI-05, FR-EXT-19).
fn version(verbose: bool, env: &mut Env<'_>) -> std::io::Result<u8> {
    let build = verbose.then(|| messages::Build {
        target: env!("PT_PRINT_TARGET"),
        rustc: env!("PT_PRINT_RUSTC"),
        fonts: pt_print_core::embedded_fonts(),
        unicode: pt_print_core::UNICODE_VERSION,
        config_path: env.config_path.clone(),
    });
    write!(
        env.stdout,
        "{}",
        messages::version(env!("PT_PRINT_VERSION"), build.as_ref())
    )?;
    Ok(exit::SUCCESS)
}

fn try_run<I, T>(args: I, env: &mut Env<'_>) -> std::io::Result<u8>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let parsed = args::parse(args, env.platform);
    let mut arguments = match parsed {
        Ok(Parsed::Text(text)) => {
            write!(env.stdout, "{text}")?;
            return Ok(exit::SUCCESS);
        }
        Ok(Parsed::Version { verbose }) => return version(verbose, env),
        Ok(Parsed::Usage) => {
            write!(env.stdout, "{}", args::usage(env.platform))?;
            return Ok(exit::SUCCESS);
        }
        Ok(Parsed::ListSupported { verbose }) => {
            let text = if verbose {
                messages::list_supported_models(&pt_print_core::supported_models())
            } else {
                messages::list_supported(pt_print_core::supported_printers())
            };
            write!(env.stdout, "{text}")?;
            return Ok(exit::SUCCESS);
        }
        Ok(Parsed::ListSymbols(list)) => return list_symbols(&list, env),
        Ok(Parsed::ListFonts(list, query)) => return list_fonts(&list, &query, env),
        Ok(Parsed::ListConnected { verbose }) => return list_connected(verbose, env),
        Ok(Parsed::ListBluetooth { verbose }) => return list_bluetooth(verbose, env),
        Ok(Parsed::ListPorts { verbose }) => {
            return Ok(match env.bluetooth.ports() {
                Ok(ports) => {
                    write!(env.stdout, "{}", messages::port_list(&ports, verbose))?;
                    exit::SUCCESS
                }
                Err(error) => {
                    writeln!(env.stderr, "could not list serial ports: {error}")?;
                    exit::NO_PRINTER
                }
            });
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
        Err(ArgsError::InvalidTapeWidth { option, value }) => {
            writeln!(
                env.stderr,
                "{}",
                messages::invalid_tape_width(option, &value)
            )?;
            return Ok(exit::FAILURE);
        }
        Err(ArgsError::Validation(error)) => {
            writeln!(env.stderr, "{}", messages::validation_error(&error))?;
            return Ok(exit::FAILURE);
        }
    };
    arguments.stdin_is_terminal = env.stdin_is_terminal;
    let (config, text) = match load_config(&arguments, env.config_path.as_deref(), env.platform) {
        Ok(loaded) => loaded,
        Err(error) => {
            writeln!(env.stderr, "{error}")?;
            return Ok(exit::FAILURE);
        }
    };
    if arguments.show_config {
        return show_config(&arguments, &config, text.as_deref(), env);
    }
    let (debug, _) = debug_and_quiet(&arguments, &config);
    if debug {
        match &config.file {
            Some(file) => writeln!(env.stdout, "using config file '{}'", file.display())?,
            None if !arguments.no_config => writeln!(env.stdout, "no config file found")?,
            None => {}
        }
    }
    // FR-TXT-08: text files are read here, images while rendering.
    let mut files = FileImageSource::new(&mut *env.stdin);
    let prepared = match prepare(&arguments, &config, &mut files) {
        Ok(prepared) => prepared,
        Err(error) => {
            let text = match &error {
                PrepareError::Validation(error) => messages::validation_error(error),
                PrepareError::TextFile(error) => error.to_string(),
                PrepareError::Data(error) => error.to_string(),
            };
            writeln!(env.stderr, "{text}")?;
            return Ok(exit::FAILURE);
        }
    };
    run_request(&prepared, env)
}

/// `--show-config` (FR-CFG-05): after reading and checking the file, before the rules of
/// FR-CLI-06.
fn show_config(
    arguments: &pt_print_core::Arguments,
    config: &ConfigValues,
    text: Option<&str>,
    env: &mut Env<'_>,
) -> std::io::Result<u8> {
    let shown = pt_print_core::show_config(
        config.file.as_deref().zip(text),
        &arguments.config_given,
        env.platform,
        arguments.verbose,
    );
    write!(env.stdout, "{shown}")?;
    Ok(exit::SUCCESS)
}

/// Reads the configuration file (FR-CFG-01): `--config <file>`, else the default file if it
/// exists; nothing with `--no-config`. Also its text, for `--show-config` (FR-EXT-19).
fn load_config(
    arguments: &pt_print_core::Arguments,
    default: Option<&Path>,
    platform: Platform,
) -> Result<(ConfigValues, Option<String>), ConfigError> {
    let none = (ConfigValues::default(), None);
    if arguments.no_config {
        // with --config too: resolve reports the conflict (FR-CLI-11)
        return Ok(none);
    }
    let (file, must_exist) = match (&arguments.config_file, default) {
        (Some(file), _) => (file.as_path(), true),
        (None, Some(file)) => (file, false),
        (None, None) => return Ok(none),
    };
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if !must_exist && error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(none);
        }
        Err(error) => {
            return Err(ConfigError::Read {
                file: file.to_owned(),
                reason: error.to_string(),
            });
        }
    };
    let values = parse_config(file, &text, platform)?;
    Ok((values, Some(text)))
}

/// Prints events as they happen; remembers the first write error. Shares stdout with the
/// preview question.
struct StreamReporter<'a, 'w> {
    stdout: &'a RefCell<&'w mut dyn Write>,
    stderr: &'a mut dyn Write,
    debug: bool,
    /// FR-CLI-12: no event is shown.
    quiet: bool,
    error: Option<std::io::Error>,
}

impl Reporter for StreamReporter<'_, '_> {
    fn report(&mut self, event: Event) {
        if self.quiet {
            return;
        }
        let Some((stream, text)) = messages::event(&event, self.debug) else {
            return;
        };
        let result = match stream {
            messages::Stream::Out => writeln!(self.stdout.borrow_mut(), "{text}"),
            messages::Stream::Err => writeln!(self.stderr, "{text}"),
        };
        if let Err(error) = result {
            self.error.get_or_insert(error);
        }
    }
}

/// stdin shared between image path `-` and the preview answer.
struct SharedStdin<'a, 'w>(&'a RefCell<&'w mut dyn Read>);

impl Read for SharedStdin<'_, '_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().read(buf)
    }
}

/// Runs the request and maps the outcome to output and exit code.
fn run_request(prepared: &Prepared, env: &mut Env<'_>) -> std::io::Result<u8> {
    let request = &prepared.request;
    let debug = request.settings.debug;
    let quiet = request.settings.quiet;
    let graphical = is_graphical_on(env);
    let stdout: RefCell<&mut dyn Write> = RefCell::new(&mut *env.stdout);
    // FR-CLI-01: an image that the positional `-` already read comes again from stdin.
    let mut replayed = prepared
        .stdin_image
        .as_deref()
        .unwrap_or_default()
        .chain(&mut *env.stdin);
    let stdin: RefCell<&mut dyn Read> = RefCell::new(&mut replayed);
    let mut reporter = StreamReporter {
        stdout: &stdout,
        stderr: &mut *env.stderr,
        debug,
        quiet,
        error: None,
    };
    let result = {
        let mut images = FileImageSource::new(SharedStdin(&stdin));
        let mut preview = ConsolePreview {
            stdout: &stdout,
            stdin: &stdin,
            viewer: &mut *env.viewer,
            terminal: env.stdin_is_terminal,
            graphical,
            temp_dir: &env.temp_dir,
        };
        let mut ports = Ports {
            fonts: &mut *env.fonts,
            images: &mut images,
            preview: &mut preview,
            spooler: &mut *env.spooler,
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
        Ok(Outcome::Png(written)) => {
            if !quiet {
                for written in &written {
                    writeln!(env.stdout, "{}", messages::png_written(written))?;
                }
            }
        }
        Ok(Outcome::Info(report)) => write!(env.stdout, "{}", messages::info(&report, debug))?,
        // Q-65: unchanged, e.g. `request id is PT-12 (1 file(s))`.
        Ok(Outcome::Spooled(Some(spooled))) => {
            if !quiet {
                env.stdout.write_all(&spooled.output)?;
            }
        }
        Ok(Outcome::Cut | Outcome::Shown | Outcome::Printed { .. } | Outcome::Spooled(None)) => {}
        Err(error) => {
            let (text, code) = messages::use_case_error(&error, env.platform);
            write!(env.stderr, "{text}")?;
            if messages::wants_port_hint(&error)
                && let Ok(ports) = env.bluetooth.ports()
            {
                write!(env.stderr, "{}", messages::port_hint(&ports))?;
            }
            return Ok(code);
        }
    }
    Ok(exit::SUCCESS)
}
