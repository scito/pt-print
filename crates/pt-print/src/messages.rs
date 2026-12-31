// SPDX-License-Identifier: GPL-3.0-only
//! Message texts and exit codes (FR-CLI-06, FR-INF-02, chapter 10).

use std::fmt::Write as _;

use pt_print_core::{
    ConnectedPrinter, DoneLabel, EmbeddedFont, Event, FontFamily, InfoReport, LabelLengths,
    LongLabel, OptionId, PairedDevice, PairedState, Platform, PngWritten, PrepareError,
    PrinterError, PrinterModel, RenderError, RenderEvent, SerialPortInfo, SerialPortKind,
    StopReason, Strips, Symbol, SymbolGroup, TextEvent, UseCaseError, ValidationError, error_names,
    escape_unicode, media_type_name, mm_and_px, px_to_mm, raw_dump, tape_color, tape_widths_text,
    text_color, widths_name,
};

use crate::args::{ArgsError, PROGRAM};

/// Exit codes (chapter 10).
pub mod exit {
    /// Success, also: nothing to do, help, info.
    pub const SUCCESS: u8 = 0;
    /// Validation error, configuration, status, rendering, preview declined, `lp`.
    pub const FAILURE: u8 = 1;
    /// Finalizing, cutting or printing failed.
    pub const PRINT_FAILED: u8 = 2;
    /// Printer not found or not openable, Bluetooth connection failed.
    pub const NO_PRINTER: u8 = 5;
    /// Unknown option or syntax error (`EX_USAGE`).
    pub const USAGE: u8 = 64;
}

/// `strerror` text appended to validation messages like `argp_failure` does (FR-CLI-06).
fn strerror(error: &ValidationError) -> &'static str {
    match error {
        // ENOTSUP in the C version
        ValidationError::WritePngMissing | ValidationError::TapeWidthWithInfo(_) => {
            "Operation not supported"
        }
        // EINVAL
        _ => "Invalid argument",
    }
}

/// `pt-print: <text>: <strerror>` (FR-CLI-06); invalid values as in FR-CLI-10 (Q-66).
pub fn validation_error(error: &ValidationError) -> String {
    match error {
        ValidationError::InvalidLpOptions(_) | ValidationError::InvalidCharacter(_) => {
            format!("{PROGRAM}: {error}")
        }
        _ => format!("{PROGRAM}: {error}: {}", strerror(error)),
    }
}

/// The message of an error on the command line, ending with a newline, and the exit code
/// (FR-CLI-01, FR-CLI-10).
pub fn args_error(error: &ArgsError) -> (String, u8) {
    let text = match error {
        ArgsError::Syntax(error) => return (syntax_error(error), exit::USAGE),
        ArgsError::InvalidValue { option, value } => {
            format!("{PROGRAM}: invalid value for {option}: '{value}'")
        }
        ArgsError::InvalidTapeWidth { option, value } => invalid_tape_width(*option, value),
        ArgsError::Validation(error) => validation_error(error),
    };
    (format!("{text}\n"), exit::FAILURE)
}

/// The message of an error before the request is complete.
pub fn prepare_error(error: &PrepareError) -> String {
    match error {
        PrepareError::Validation(error) => validation_error(error),
        PrepareError::TextFile(error) => error.to_string(),
        PrepareError::Data(error) => error.to_string(),
    }
}

/// Not a width of `--tape-width` or `--require-tape` (FR-OUT-02, Q-191 (7)).
fn invalid_tape_width(option: OptionId, value: &str) -> String {
    let widths = tape_widths_text();
    format!("{PROGRAM}: invalid value for {option}: '{value}' ({widths})")
}

/// Syntax error with the hint to `--help`/`--usage` (FR-CLI-01).
fn syntax_error(error: &clap::Error) -> String {
    let rendered = error.render().to_string();
    let first = rendered.lines().next().unwrap_or_default();
    let text = first.strip_prefix("error: ").unwrap_or(first);
    format!(
        "{PROGRAM}: {text}\nTry '{PROGRAM} --help' or '{PROGRAM} --usage' for more information.\n"
    )
}

/// Output stream of a message (Q-54: notes on stdout, errors on stderr).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    /// Standard output.
    Out,
    /// Standard error.
    Err,
}

/// The warning about a font that stands in for one of its family (FR-TXT-03, Q-232).
fn closest_font(font: &str, family: &str) -> String {
    format!(
        "warning: no font of the family '{family}' has the name '{font}', using the closest one"
    )
}

/// The warning about Hebrew vowel points (FR-EXT-18).
fn vowel_points(line: &str) -> String {
    format!("warning: vowel points in '{line}' may be misplaced")
}

/// Text of an event while rendering, or `None` if it is not shown.
fn render_event(event: &RenderEvent, debug: bool) -> Option<String> {
    Some(match event {
        RenderEvent::FontLookupUnavailable => "warning: font config not available".to_owned(),
        RenderEvent::ClosestFont { font, family } => closest_font(font, family),
        RenderEvent::UsingFontFile(path) if debug => {
            format!("using font file '{}'", path.display())
        }
        RenderEvent::UsingFontFile(_) => return None,
        RenderEvent::Text(TextEvent::SettingFontSize(size)) => format!("setting font size={size}"),
        RenderEvent::Text(TextEvent::ChoosingFontSize(size)) => {
            format!("choosing font size={size}")
        }
        RenderEvent::Text(TextEvent::DistributionIgnored {
            distribution,
            valign,
        }) => format!(
            "warning: --line-distribution {} ignored, --valign {} applies",
            distribution.name(),
            valign.name()
        ),
        RenderEvent::Text(TextEvent::VowelPoints(line)) => vowel_points(line),
        // FR-CLI-14: `-f` turned an error into a warning
        RenderEvent::Forced(error) => {
            let clipped = if error.is_clipped() { ", clipped" } else { "" };
            format!("warning: {error}{clipped}")
        }
    })
}

/// Text of an event, or `None` if it is not shown (debug-only events without `--debug`).
pub fn event(event: &Event, debug: bool) -> Option<(Stream, String)> {
    let out = |text: String| Some((Stream::Out, text));
    match event {
        Event::Render(event) => out(render_event(event, debug)?),
        Event::Written(written) => out(png_written(written)),
        Event::Found(printer) => Some((
            Stream::Err,
            format!(
                "{} found on {}, serial {}",
                printer.name,
                usb_location(printer),
                serial(printer)
            ),
        )),
        Event::Connecting { address, channel } => Some((
            Stream::Err,
            format!("connecting to {address} on channel {channel}"),
        )),
        Event::ConnectingPort(port) => Some((Stream::Err, format!("connecting to {port}"))),
        Event::FoundChannel(channel) => {
            Some((Stream::Err, format!("found printer on channel {channel}")))
        }
        Event::UntestedBluetoothModel(name) => {
            out(format!("bluetooth support for {name} is untested"))
        }
        Event::InitFailed(_) => Some((Stream::Err, "ptouch_init() failed".to_owned())),
        Event::UnknownTapeWidth(mm) => Some((
            Stream::Err,
            format!("unknown tape width of {mm}mm, please report this."),
        )),
        Event::UnsupportedDpi(dpi) => {
            Some((Stream::Err, format!("printer with {dpi} dpi not supported")))
        }
        Event::OptionIgnored { option, model } => out(format!(
            "--{} is not supported for {model}, ignored",
            option.long()
        )),
        Event::FullWidthUnknownTape => {
            out("--full-width is not supported for this tape, ignored".to_owned())
        }
        Event::HighResolutionNeedsLaminated(name) => out(format!(
            "--high-resolution needs laminated tape on {name}, ignored"
        )),
        Event::LabelLengths(lengths) => out(label_lengths(lengths).trim_end().to_owned()),
        Event::LongerThanMaximum(label) => out(longer_than_maximum(label)),
        Event::ImageSize { length, height } => out(format!("image size ({length}px x {height}px)")),
        Event::Offset { max_px, offset } if debug => {
            out(format!("max_pixels={max_px}, offset={offset}"))
        }
        Event::Wire(line) if debug => out(format!("debug: {line}")),
        Event::LabelDone { label, printed } => out(label_done(label, *printed)),
        // the output of `lp` is no text: passed through as bytes
        Event::Spooled(_) | Event::Offset { .. } | Event::Wire(_) => None,
    }
}

/// `printed {n} = 07 (7 of 24)`, `sent line 5 (4 of 10, copy 2 of 3)`, `printed copy 2 of 3`
/// (FR-EXT-19).
fn label_done(label: &DoneLabel, printed: bool) -> String {
    let verb = if printed { "printed" } else { "sent" };
    match label {
        DoneLabel::Record(place) => format!("{verb} {}", place.label()),
        DoneLabel::Copies { first, last, of } if first == last => {
            format!("{verb} copy {first} of {of}")
        }
        DoneLabel::Copies { first, last, of } => format!("{verb} copies {first}-{last} of {of}"),
    }
}

/// `printing '<file>' requires X.X mm of tape` (FR-OUT-02).
fn png_written(written: &PngWritten) -> String {
    format!(
        "printing '{}' requires {:.1} mm of tape",
        written.path.display(),
        written.length_mm
    )
}

/// Output of `--info` (FR-INF-01); with `--debug` the 32 raw bytes follow.
pub fn info(report: &InfoReport, debug: bool) -> String {
    let status = &report.status;
    let mut text = format!(
        "printer has {} dpi, maximum printing width is {} px\n\
         maximum printing width for this tape is {}px\n\
         {}media type = 0x{:02x} ({})\n\
         media width = {} mm\n\
         tape color = 0x{:02x} ({})\n\
         text color = 0x{:02x} ({})\n\
         error = 0x{:04x}{}\n",
        report.dpi,
        report.max_px,
        report.tape_px,
        report.minimum.map_or_else(String::new, |minimum| format!(
            "minimum label length = {} (the printer feeds at least {} of tape, margins \
             included)\n",
            mm_and_px(minimum.px, u32::from(report.dpi)),
            tape_mm(minimum.tape_cmm)
        )),
        status.media_type(),
        media_type_name(status.media_type()),
        status.media_width_mm(),
        status.tape_color(),
        tape_color(status.tape_color()).name,
        status.text_color(),
        text_color(status.text_color()).name,
        status.errors(),
        named_errors(status.errors()),
    );
    if debug {
        text.push_str(&raw_dump(status.raw()));
    }
    text
}

/// `24.5 mm`, `27 mm`: the minimum tape length of a device (Q-103), without trailing zeros.
fn tape_mm(cmm: u32) -> String {
    let text = format!("{}.{:02}", cmm / 100, cmm % 100);
    format!("{} mm", text.trim_end_matches('0').trim_end_matches('.'))
}

/// `note: 3 strips of 2 labels`, `note: 2 strips of 3 labels and 1 strip of 1 label`
/// (FR-OUT-05).
fn strips_note(strips: Strips) -> String {
    let count = |n: u32, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    let strip = |strips: u32, labels: u32| {
        format!("{} of {}", count(strips, "strip"), count(labels, "label"))
    };
    let (full, rest) = strips.counts();
    let mut text = format!("note: {}", strip(full, strips.size));
    if rest > 0 {
        let _ = write!(text, " and {}", strip(1, rest));
    }
    text
}

/// The lines shown with the preview before the question (FR-PRV-01, Q-97): the length of each
/// label and a note for labels shorter than the minimum.
pub fn label_lengths(lengths: &LabelLengths) -> String {
    let mut text = if lengths.series && lengths.sections.len() > 1 {
        series_lengths(lengths)
    } else {
        single_lengths(lengths)
    };
    for label in lengths.too_long() {
        let _ = writeln!(text, "{}", longer_than_maximum(&label));
    }
    if let Some(strips) = lengths.strips {
        let _ = writeln!(text, "{}", strips_note(strips));
    }
    text
}

/// One line per label, with a note for one shorter than the minimum.
fn single_lengths(lengths: &LabelLengths) -> String {
    let mut text = String::new();
    let several = lengths.sections.len() > 1;
    for (index, &px) in lengths.sections.iter().enumerate() {
        let label = if several {
            format!("label {}", index + 1)
        } else {
            "label".to_owned()
        };
        let _ = writeln!(text, "{label} length: {}", mm_and_px(px, lengths.dpi));
        if let Some(minimum) = lengths.minimum.filter(|minimum| px < minimum.px) {
            let _ = writeln!(
                text,
                "note: {label} is shorter than the minimum of {}; the printer feeds at least \
                 {} of tape, margins included",
                mm_and_px(minimum.px, lengths.dpi),
                tape_mm(minimum.tape_cmm)
            );
        }
    }
    text
}

/// The labels of a series in one line, and a note if some are shorter than the minimum
/// (FR-EXT-08).
fn series_lengths(lengths: &LabelLengths) -> String {
    let sections = &lengths.sections;
    let count = sections.len();
    let shortest = sections.iter().copied().min().unwrap_or_default();
    let longest = sections.iter().copied().max().unwrap_or_default();
    let mut text = format!(
        "{count} labels, length: {}",
        mm_and_px(shortest, lengths.dpi)
    );
    if shortest < longest {
        let _ = write!(text, " to {}", mm_and_px(longest, lengths.dpi));
    }
    text.push('\n');
    if let Some(minimum) = lengths.minimum {
        let short = sections.iter().filter(|px| **px < minimum.px).count();
        if short > 0 {
            let _ = writeln!(
                text,
                "note: {short} of {count} labels are shorter than the minimum of {}; the printer \
                 feeds at least {} of tape for each, margins included",
                mm_and_px(minimum.px, lengths.dpi),
                tape_mm(minimum.tape_cmm)
            );
        }
    }
    text
}

/// `note: label 2 is longer than the maximum of 1000 mm (7086 px)` (FR-PRN-06).
fn longer_than_maximum(label: &LongLabel) -> String {
    format!(
        "note: {} is longer than the maximum of {} mm ({} px)",
        label.name(),
        label.maximum.mm(),
        label.maximum.dots
    )
}

/// ` (weak batteries, cover open)` after the error number of `--info`; empty without errors
/// (Q-95).
fn named_errors(errors: u16) -> String {
    let names = error_names(errors);
    if names.is_empty() {
        String::new()
    } else {
        format!(" ({})", names.join(", "))
    }
}

/// Error lines of a use case (each ending with a newline) and the exit code (chapter 10).
pub fn use_case_error(error: &UseCaseError, platform: Platform) -> (String, u8) {
    match error {
        UseCaseError::Render(RenderError::Text(text)) => {
            (format!("{text}\ncould not render text\n"), exit::FAILURE)
        }
        // FR-EXT-08: where to go on
        UseCaseError::AtRecord { error, place } => {
            let (text, code) = use_case_error(error, platform);
            (format!("{text}{place}\n"), code)
        }
        UseCaseError::Printer(printer) => printer_error(printer, platform),
        _ => (format!("{error}\n"), exit::FAILURE),
    }
}

/// FR-PLT-01: a USB printer that cannot be opened on Windows or macOS gets a hint to the README.
fn open_hint(platform: Platform) -> &'static str {
    match platform {
        Platform::Linux => "",
        Platform::Windows => {
            "the printer may be in use by another program; see section \"Windows\" in the README\n"
        }
        Platform::MacOs => {
            "the printer may be in use by another program or driver; see section \"macOS\" in the \
             README\n"
        }
    }
}

fn printer_error(error: &PrinterError, platform: Platform) -> (String, u8) {
    let code = match error {
        PrinterError::NotFound
        | PrinterError::SerialNotFound(_)
        | PrinterError::PLite
        | PrinterError::UnsupportedRaster
        | PrinterError::Enumerate(_)
        | PrinterError::NoPairedPrinter
        | PrinterError::SeveralPairedPrinters(_)
        | PrinterError::ListPaired(_)
        | PrinterError::Open { .. }
        | PrinterError::Connect { .. }
        | PrinterError::OpenPort { .. } => exit::NO_PRINTER,
        PrinterError::Status(_)
        | PrinterError::BluetoothNoStatus { .. }
        | PrinterError::BluetoothPortNoStatus { .. }
        | PrinterError::NoChannel
        | PrinterError::NotReady(StopReason::Reported(_))
        | PrinterError::WrongTape { .. }
        | PrinterError::TooLarge(_)
        | PrinterError::TooLong(_) => exit::FAILURE,
        PrinterError::NotReady(StopReason::TurnedOff | StopReason::InvalidType(_))
        | PrinterError::Print(_)
        | PrinterError::Cut(_) => exit::PRINT_FAILED,
    };
    let text = match error {
        PrinterError::Status(_) => format!("{error}\nptouch_getstatus() failed\n"),
        PrinterError::SeveralPairedPrinters(printers) => {
            format!("{error}:\n{}", paired_list(printers, None))
        }
        PrinterError::BluetoothPortNoStatus { port, .. } => format!(
            "{error}\nptouch_getstatus() failed\n\
             no status reply on bluetooth port {port}: the port may belong to another device or \
             another program is connected to the printer\n"
        ),
        PrinterError::BluetoothNoStatus { channel, .. } => format!(
            "{error}\nptouch_getstatus() failed\n\
             no status reply on bluetooth channel {channel}: the printer may use another \
             channel (option -N/--bt-channel) or another program is connected to it\n"
        ),
        PrinterError::Cut(_) => format!("{error}\ncut failed\n"),
        PrinterError::Open { .. } => format!("{error}\n{}", open_hint(platform)),
        _ => format!("{error}\n"),
    };
    (text, code)
}

/// Errors after which the serial ports are listed (FR-PLT-02, Q-90).
pub fn wants_port_hint(error: &UseCaseError) -> bool {
    matches!(
        error,
        UseCaseError::Printer(
            PrinterError::OpenPort { .. } | PrinterError::BluetoothPortNoStatus { .. }
        )
    )
}

fn port_name(port: &SerialPortInfo) -> String {
    let mark = match port.kind {
        SerialPortKind::Other => "",
        SerialPortKind::Bluetooth => " (bluetooth)",
        SerialPortKind::BluetoothOutgoing => " (bluetooth, outgoing)",
        SerialPortKind::BluetoothIncoming => " (bluetooth, incoming)",
    };
    format!("{}{mark}", port.name)
}

/// The hint line after a serial port error (FR-PLT-02, Q-90).
pub fn port_hint(ports: &[SerialPortInfo]) -> String {
    if ports.is_empty() {
        return "no serial ports found\n".to_owned();
    }
    let names: Vec<String> = ports.iter().map(port_name).collect();
    format!("available serial ports: {}\n", names.join(", "))
}

/// Output of `--list-bluetooth`: `<MAC>\t<name>` per printer (FR-EXT-14).
/// With `states` (`-v`, FR-EXT-19) also whether each printer is connected, trusted and offers the
/// Serial Port Profile; nothing more for one whose state is not known.
pub fn paired_list(printers: &[PairedDevice], states: Option<&[Option<PairedState>]>) -> String {
    printers
        .iter()
        .enumerate()
        .fold(String::new(), |mut text, (index, printer)| {
            let _ = write!(text, "{}\t{}", printer.address, printer.name);
            if let Some(state) = states.and_then(|states| states.get(index).copied().flatten()) {
                let word =
                    |yes: bool, on: &'static str, off: &'static str| if yes { on } else { off };
                let _ = write!(
                    text,
                    "\t{}\t{}\t{}",
                    word(state.connected, "connected", "not connected"),
                    word(state.trusted, "trusted", "not trusted"),
                    word(state.serial_port, "serial port", "no serial port")
                );
            }
            text.push('\n');
            text
        })
}

/// Output of `--list-ports`: one port per line (FR-PLT-02, Q-90). With `verbose` (`-v`,
/// FR-EXT-19) a USB port also gets `usb <vid>:<pid>`, manufacturer and product (`-` if unknown),
/// an outgoing Bluetooth port on Windows the address of the paired device.
pub fn port_list(ports: &[SerialPortInfo], verbose: bool) -> String {
    if ports.is_empty() {
        return "no serial ports found\n".to_owned();
    }
    ports.iter().fold(String::new(), |mut text, port| {
        text.push_str(&port_name(port));
        if verbose {
            if let Some(usb) = &port.usb {
                let _ = write!(
                    text,
                    "\tusb {:04x}:{:04x}\t{}\t{}",
                    usb.vendor_id,
                    usb.product_id,
                    usb.manufacturer.as_deref().unwrap_or("-"),
                    usb.product.as_deref().unwrap_or("-")
                );
            }
            if let Some(address) = &port.address {
                let _ = write!(text, "\t{address}");
            }
        }
        text.push('\n');
        text
    })
}

/// `USB bus <b>, device <d>`; on Windows (bus 0) only `USB` (FR-PLT-01).
fn usb_location(printer: &ConnectedPrinter) -> String {
    if printer.bus == 0 {
        "USB".to_owned()
    } else {
        format!("USB bus {}, device {}", printer.bus, printer.address)
    }
}

/// The serial number, `-` without one (FR-EXT-02, as C).
fn serial(printer: &ConnectedPrinter) -> &str {
    printer.serial.as_deref().unwrap_or("-")
}

/// Output of `--list-connected-usb` (FR-EXT-02): one tab-separated line per printer, as C; with
/// `verbose` (FR-EXT-19) also the USB ID and, where it was checked, the access.
pub fn connected_list(printers: &[ConnectedPrinter], verbose: bool) -> String {
    printers.iter().fold(String::new(), |mut text, printer| {
        let state = if printer.plite {
            " - in P-Lite mode, unsupported"
        } else if printer.unsupported {
            " - unsupported"
        } else {
            ""
        };
        let _ = write!(
            text,
            "{}\tserial {}\t({}){state}",
            printer.name,
            serial(printer),
            usb_location(printer)
        );
        if verbose {
            let (vendor, product) = printer.usb_id;
            let _ = write!(text, "\t{vendor:04x}:{product:04x}");
            match printer.access {
                Some(true) => text.push_str("\taccess ok"),
                Some(false) => text.push_str("\tno access, see the udev rule in the README"),
                None => {}
            }
        }
        text.push('\n');
        text
    })
}

/// What `--version -v` shows besides the version (FR-EXT-19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    /// The commit, `<hash> (<commit date>)` or `unknown`.
    pub commit: &'static str,
    /// The target triple, e.g. `x86_64-unknown-linux-gnu`.
    pub target: &'static str,
    /// `rustc --version` without `rustc `.
    pub rustc: &'static str,
    /// The embedded fonts.
    pub fonts: Vec<EmbeddedFont>,
    /// The Unicode version of the symbols.
    pub unicode: &'static str,
    /// The default configuration file; `None` if the home directory is unknown.
    pub config_path: Option<std::path::PathBuf>,
}

/// Output of `--version` (FR-CLI-05), with `build` (`-v`, FR-EXT-19) one line `<what>: <value>`
/// for each of its parts.
pub fn version(version: &str, build: Option<&Build>) -> String {
    let mut text = format!("{PROGRAM} {version}\n");
    if let Some(build) = build {
        let fonts: Vec<String> = build
            .fonts
            .iter()
            .map(|font| format!("{} {}", font.family, font.version))
            .collect();
        let config = build.config_path.as_ref().map_or_else(
            || "unknown, no home directory".to_owned(),
            |path| path.display().to_string(),
        );
        let _ = write!(
            text,
            "commit: {}\ntarget: {}\nrustc: {}\nfonts: {}\nunicode: {}\nconfig file: {config}\n",
            build.commit,
            build.target,
            build.rustc,
            fonts.join(", "),
            build.unicode
        );
    }
    text
}

/// Output of `--list-supported -v` (FR-INF-02, FR-EXT-19): the header, then one line per model,
/// separated by tabs: name, USB ID, dpi, print head, minimum label length and the options that
/// only some models support; `-` for none, `unsupported` for a model that cannot print.
pub fn list_supported_models(models: &[PrinterModel]) -> String {
    let mut text = String::from("Supported printers (some might have quirks)\n");
    for model in models {
        let minimum = model.minimum.map_or_else(
            || "-".to_owned(),
            |minimum| {
                let mm = px_to_mm(minimum.px, u32::from(model.dpi));
                format!("minimum {mm:.1} mm")
            },
        );
        let options = if !model.supported {
            "unsupported".to_owned()
        } else if model.options.is_empty() {
            "-".to_owned()
        } else {
            let names = model.options.iter().map(|option| {
                let laminated =
                    *option == OptionId::HighResolution && model.high_resolution_laminated;
                format!(
                    "--{}{}",
                    option.long(),
                    if laminated { " (laminated)" } else { "" }
                )
            });
            names.collect::<Vec<_>>().join(", ")
        };
        let _ = writeln!(
            text,
            "{}\t{:04x}:{:04x}\t{} dpi\t{} px\t{minimum}\t{options}",
            model.name, model.vendor_id, model.product_id, model.dpi, model.print_head_px
        );
    }
    text
}

/// Output of `--list-supported` (FR-INF-02): 5 tab-separated columns; names shorter than 8
/// characters get an extra tab; a final empty line.
pub fn list_supported<'a>(names: impl Iterator<Item = &'a str>) -> String {
    const COLUMNS: usize = 5;
    let mut text = String::from("Supported printers (some might have quirks)\n");
    for (index, name) in names.enumerate() {
        text.push_str(name);
        if name.len() < 8 {
            text.push('\t');
        }
        let _ = write!(
            text,
            "{}",
            if index % COLUMNS < COLUMNS - 1 {
                '\t'
            } else {
                '\n'
            }
        );
    }
    text.push('\n');
    text
}

/// The page with pictures of the symbols (NFR-07).
const SYMBOLS_PAGE: &str = "https://github.com/scito/pt-print/blob/master/docs/symbols.md";

/// Output of `--list-symbols` without a word (FR-INF-03): the groups with their number of symbols.
pub fn symbol_groups(groups: &[SymbolGroup]) -> String {
    let mut text = String::from("Groups of built-in symbols\n");
    for group in groups {
        let _ = writeln!(text, "{:>5}  {}", group.symbols.len(), group.name);
    }
    let _ = write!(
        text,
        "\nSearch: --list-symbols <word>, list a group: --list-symbols Arrows, all: --list-symbols -f\n\
         As they print: {SYMBOLS_PAGE}\n"
    );
    text
}

/// Output of `--list-symbols` with symbols (FR-INF-03): symbol, code, name and group per line,
/// separated by tabs, with `verbose` also the search words.
pub fn symbol_list(symbols: &[Symbol], verbose: bool) -> String {
    symbols.iter().fold(String::new(), |mut text, symbol| {
        let code = escape_unicode(symbol.character);
        let _ = write!(
            text,
            "{}\t{code}\t{}\t{}",
            symbol.character, symbol.name, symbol.group
        );
        if verbose {
            let words = if symbol.words.is_empty() {
                "-"
            } else {
                symbol.words
            };
            let _ = write!(text, "\t{words}");
        }
        text.push('\n');
        text
    })
}

/// The default filter of `--list-fonts` left out `hidden` fonts (FR-EXT-13).
pub fn hidden_fonts(hidden: usize) -> String {
    match hidden {
        1 => "1 font for other scripts is hidden, show it with :all".to_owned(),
        _ => format!("{hidden} fonts for other scripts are hidden, show them with :all"),
    }
}

/// Output of `--list-fonts` (FR-EXT-13): name, characters, group, widths, weights and source per
/// line, separated by tabs, with `verbose` also the font file; `-` for what is not known.
pub fn font_list(families: &[FontFamily], verbose: bool) -> String {
    let joined = |mut names: Vec<&str>, last: Option<&'static str>| {
        names.extend(last);
        if names.is_empty() {
            "-".to_owned()
        } else {
            names.join(",")
        }
    };
    families.iter().fold(String::new(), |mut text, family| {
        let details = &family.details;
        let _ = write!(
            text,
            "{}\t{}\t{}\t{}\t{}\t{}",
            family.name,
            joined(details.characters.clone(), None),
            details.group.name(),
            details.monospaced.map_or("-", widths_name),
            joined(details.weights.clone(), details.italic.then_some("italic")),
            family.source(),
        );
        if verbose {
            let _ = match &details.path {
                Some(path) => write!(text, "\t{}", path.display()),
                None => write!(text, "\t-"),
            };
        }
        text.push('\n');
        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pt_print_core::{FontDetails, FontGroup};

    #[test]
    fn fr_ext_13_hidden_fonts() {
        assert_eq!(
            hidden_fonts(1),
            "1 font for other scripts is hidden, show it with :all"
        );
        assert_eq!(
            hidden_fonts(97),
            "97 fonts for other scripts are hidden, show them with :all"
        );
    }

    #[test]
    fn fr_ext_13_columns() {
        let symbols = FontFamily {
            name: "Icons".into(),
            built_in: false,
            details: FontDetails {
                group: FontGroup::Dingbats,
                path: Some("/fonts/icons.ttf".into()),
                ..FontDetails::default()
            },
        };
        let text = FontFamily {
            name: "Roboto Mono".into(),
            built_in: true,
            details: FontDetails {
                monospaced: Some(true),
                group: FontGroup::Sans,
                weights: vec!["regular", "bold"],
                italic: true,
                characters: vec!["latin", "greek"],
                ..FontDetails::default()
            },
        };
        let fonts = [symbols, text];
        assert_eq!(
            font_list(&fonts, false),
            "Icons\t-\tdingbats\t-\t-\tinstalled\n\
             Roboto Mono\tlatin,greek\tsans\tmono\tregular,bold,italic\tbuilt-in\n"
        );
        let verbose = font_list(&fonts, true);
        let files: Vec<_> = verbose.lines().map(|l| l.rsplit('\t').next()).collect();
        assert_eq!(files, [Some("/fonts/icons.ttf"), Some("-")]);
    }

    #[test]
    fn fr_txt_03_warning_for_the_closest_font() {
        let closest = Event::Render(RenderEvent::ClosestFont {
            font: "Linux Libertine:bold".into(),
            family: "Linux Libertine O".into(),
        });
        let (stream, text) = event(&closest, false).unwrap();
        assert!(matches!(stream, Stream::Out));
        assert_eq!(
            text,
            "warning: no font of the family 'Linux Libertine O' has the name \
             'Linux Libertine:bold', using the closest one"
        );
    }

    #[test]
    fn fr_inf_02_layout() {
        let text = list_supported(["PT-2300", "PT-P710BT", "a", "b", "c", "d"].into_iter());
        assert_eq!(
            text,
            "Supported printers (some might have quirks)\n\
             PT-2300\t\tPT-P710BT\ta\t\tb\t\tc\t\n\
             d\t\t\n"
        );
    }

    #[test]
    fn fr_plt_01_open_hint() {
        let error = UseCaseError::Printer(PrinterError::Open {
            name: "PT-P710BT",
            error: pt_print_core::TransportError::Io("Access is denied.".into()),
        });
        assert_eq!(
            use_case_error(&error, Platform::Linux),
            (
                "cannot open PT-P710BT: Access is denied.\n".to_owned(),
                exit::NO_PRINTER
            )
        );
        let (text, _) = use_case_error(&error, Platform::Windows);
        assert!(
            text.ends_with("see section \"Windows\" in the README\n"),
            "{text}"
        );
        let (text, _) = use_case_error(&error, Platform::MacOs);
        assert!(
            text.ends_with("see section \"macOS\" in the README\n"),
            "{text}"
        );
    }

    #[test]
    fn fr_cli_06_strerror() {
        assert_eq!(
            validation_error(&ValidationError::WritePngMissing),
            "pt-print: Option --write-png or --preview missing: Operation not supported"
        );
        assert_eq!(
            validation_error(&ValidationError::TransportsExclusive(
                pt_print_core::Platform::Linux
            )),
            "pt-print: Options --usb, --bt-address and --lp are mutually exclusive: \
             Invalid argument"
        );
    }
}
