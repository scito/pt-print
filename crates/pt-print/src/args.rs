//! Command line syntax (FA-CLI-01…11): `clap` definition and mapping to [`Arguments`].
//!
//! Only syntax lives here (unknown options, missing values, number formats). Every rule about
//! combinations and values is in `pt-print-core` (NFA-12).

use std::ffi::OsString;

use clap::{Arg, ArgAction, ArgMatches, Command};
use pt_print_core::{
    Align, Arguments, BtChannel, JobListBuilder, OptionId, Platform, QrEcc, TransportKind,
    ValidationError,
};

/// Program name used in messages.
pub const PROGRAM: &str = "pt-print";

/// Head of the help text, the same on every platform (FA-CLI-05, Q-74).
const ABOUT: &str = "pt-print is a command line tool to print labels on Brother P-Touch printers.";

/// Line breaks with a Unix shell (FA-TXT-01a).
const LINE_BREAKS_UNIX: &str = "\
Line breaks in text (all equivalent):
  pt-print -t 'foo\\nbar\\nbaz'      the program splits at the literal \\n
  pt-print 'foo\\nbar\\nbaz'         the same as positional argument
  pt-print -t $'foo\\nbar\\nbaz'     bash/zsh ANSI-C quoting: real line breaks
  pt-print -t foo -n bar -n baz    single lines
  pt-print foo -n bar -n baz       the same with a positional argument
In $'...' the shell evaluates backslashes itself: double Markdown escapes ($'a\\\\*b' gives a\\*b).
Inside double quotes, '!' (Markdown images) is subject to bash history expansion.
Texts starting with '-' go after '--': pt-print -- -5V";

/// Line breaks with PowerShell and cmd.exe (FA-PLT-05).
const LINE_BREAKS_WINDOWS: &str = "\
Line breaks in text (all equivalent):
  pt-print -t 'foo\\nbar\\nbaz'      the program splits at the literal \\n
  pt-print 'foo\\nbar\\nbaz'         the same as positional argument
  pt-print -t \"foo`nbar`nbaz\"      PowerShell: real line breaks
  pt-print -t foo -n bar -n baz    single lines (also in cmd.exe)
Texts starting with '-' go after '--': pt-print -- -5V";

/// The help epilog: configuration file and line breaks of the platform (FA-CLI-05, FA-PLT-05).
fn epilog(platform: Platform) -> String {
    let line_breaks = match platform {
        Platform::Windows => LINE_BREAKS_WINDOWS,
        Platform::Linux | Platform::MacOs => LINE_BREAKS_UNIX,
    };
    format!(
        "Configuration file: {}.\n\n{line_breaks}",
        platform.config_file_hint()
    )
}

const OPTIONS: &str = "options";
const PRINT: &str = "print commands";
const OTHER: &str = "other commands";
const TRANSPORT: &str = "transport";
const CONFIG: &str = "configuration";

/// What the command line asks for before any rule is applied.
#[derive(Debug)]
pub enum Parsed {
    /// `--help`, `--version`: text for stdout.
    Text(String),
    /// `--usage`.
    Usage,
    /// `--list-supported`.
    ListSupported,
    /// `--list-ports` (Windows, macOS; FA-PLT-02, Q-90).
    ListPorts,
    /// Normal run.
    Run(Box<Arguments>),
}

/// Errors of the command-line layer.
#[derive(Debug)]
pub enum ArgsError {
    /// Syntax error from `clap` (exit 64).
    Syntax(clap::Error),
    /// Number of a new option not valid (FA-CLI-10, exit 1).
    InvalidValue {
        /// Long option name.
        option: &'static str,
        /// The value as given.
        value: String,
    },
    /// A rule found while building the job list (V6).
    Validation(ValidationError),
}

/// Events while parsing that produce output.
#[derive(Debug, Default)]
pub struct ParseNotes {
    /// `-a` with an unknown value (FA-CLI-04).
    pub unknown_alignment: bool,
}

fn value(id: &'static str, long: &'static str, value_name: &'static str) -> Arg {
    Arg::new(id)
        .long(long)
        .value_name(value_name)
        .num_args(1)
        .allow_hyphen_values(true)
}

fn flag(id: &'static str, long: &'static str) -> Arg {
    Arg::new(id).long(long).action(ArgAction::SetTrue)
}

fn appended(arg: Arg) -> Arg {
    arg.action(ArgAction::Append)
}

/// The `clap` command of the platform this program is built for (FA-CLI-01…11).
pub fn command() -> Command {
    command_for(Platform::current())
}

/// The `clap` command of `platform`: options the platform does not support are hidden from help
/// and usage, but still parsed, so that V25 can name them (chapter 18, Q-78).
pub fn command_for(platform: Platform) -> Command {
    OPTION_IDS
        .iter()
        .filter(|(_, option)| !platform.supports(*option))
        .fold(definition(platform), |command, (id, _)| {
            command.mut_arg(*id, |arg| arg.hide(true))
        })
}

#[allow(clippy::too_many_lines)]
fn definition(platform: Platform) -> Command {
    Command::new(PROGRAM)
        .version(env!("PT_PRINT_VERSION"))
        .about(ABOUT)
        .after_help(epilog(platform))
        .infer_long_args(true)
        .args_override_self(true)
        .disable_version_flag(true)
        .disable_help_flag(true)
        .override_usage("pt-print [OPTION...] [TEXT...]")
        .next_help_heading(OPTIONS)
        .args([
            flag("debug", "debug").help("Enable debug output"),
            flag("quiet", "quiet")
                .short('q')
                .help("Print nothing but errors and the requested output"),
            value("font", "font", "file>|<name")
                .help("Use font <file> or <name>[:<style>...] (default Roboto)"),
            value("code-font", "code-font", "name")
                .help("Font for inline code with --markdown (default Roboto Mono)"),
            value("font-size", "font-size", "size")
                .alias("fontsize")
                .help("Manually set font size, 0 = automatic"),
            value("font-margin", "font-margin", "size")
                .alias("fontmargin")
                .help("Manually set font top/bottom margin (in px)"),
            value("write-png", "write-png", "file")
                .short('w')
                .alias("writepng")
                .help("Instead of printing, write output to png <file>"),
            value("force-tape-width", "force-tape-width", "px").help(
                "Set tape width in pixels, use together with --writepng without a printer connected",
            ),
            value("copies", "copies", "number").help("Sets the number of identical prints"),
            value("timeout", "timeout", "seconds")
                .help("Timeout waiting for the printer status. Default: 1, 0 means infinity"),
        ])
        .next_help_heading(PRINT)
        .args([
            appended(value("text", "text", "text").short('t')).help(
                "Print line of <text>. If the text contains spaces, use quotation marks around \
                 it. \\n will be replaced by a newline",
            ),
            Arg::new("positional")
                .value_name("TEXT")
                .action(ArgAction::Append)
                .num_args(1..)
                .help(
                    "Text, like --text at the same position; a file ending in .png is an image, \
                     like --image-scaled",
                ),
            appended(value("newline", "newline", "text").short('n')).help(
                "Add text in a new line (up to 4 lines). \\n will be replaced by a newline",
            ),
            appended(value("image", "image", "file").short('i'))
                .help("Print the given png image (converted to black/white)"),
            appended(value("image-scaled", "image-scaled", "file").short('I')).help(
                "Print the given png image (converted to black/white), scaled down if higher \
                 than the tape width",
            ),
            // Append without value: one index per occurrence keeps the order (Count keeps only
            // the last index).
            Arg::new("cutmark")
                .short('c')
                .long("cutmark")
                .action(ArgAction::Append)
                .num_args(0)
                .default_missing_value("")
                .help("Print a mark where the tape should be cut"),
            appended(value("pad", "pad", "n").short('p'))
                .help("Add n pixels padding (blank tape)"),
            appended(value("qrcode", "qrcode", "text").short('Q'))
                .help("Print <text> as a QR code across the tape"),
            value("qr-ecc", "qr-ecc", "L|M|Q|H")
                .help("Error correction of QR codes: L, M (default), Q or H"),
            flag("markdown", "markdown").short('m').help(
                "Interpret texts as Markdown: **bold**, *italic*, ++underline++, \
                 ~~strikethrough~~, `code`, --- (rule between lines), ![alt](file.png)",
            ),
            flag("middlemark", "middlemark").short('M').help(
                "Print a 1mm mark at the top and bottom edge, in the middle of the finished label",
            ),
            // Append without value, like --cutmark: one index per occurrence (Q-92).
            Arg::new("cut")
                .short('C')
                .long("cut")
                .action(ArgAction::Append)
                .num_args(0)
                .default_missing_value("")
                .help(
                    "Cut the tape here, between print commands; alone: cut immediately (then \
                     only --timeout, --debug, --config and the --usb/--bluetooth options)",
                ),
            flag("chain", "chain").help("Skip final feed of label and any automatic cut"),
            flag("precut", "precut").help(
                "Add a cut before the label (useful in chain mode for cuts with minimal waste)",
            ),
            value("margin", "margin", "mm")
                .help("Margin before and after the label in mm (2-127); default: printer default"),
            appended(value("align", "align", "l|c|r").short('a')).help(
                "Align the lines of the following texts, until the next --align (default: left)",
            ),
        ])
        .next_help_heading(TRANSPORT)
        .args([
            flag("usb", "usb").short('U').help("Print via USB (default)"),
            appended(value("bluetooth-address", "bluetooth-address", "MAC").short('B'))
                .help("Print via Bluetooth (RFCOMM) to the paired printer <MAC>"),
            value("bt-channel", "bt-channel", "n|auto")
                .short('N')
                .help("RFCOMM channel (default 1), or auto to search channels 1-30"),
            appended(value("bt-port", "bt-port", "port")).help(match platform {
                Platform::MacOs => {
                    "Print via Bluetooth to the paired printer on serial port <port> \
                     (e.g. /dev/cu.PT-P710BT)"
                }
                _ => "Print via Bluetooth to the paired printer on serial port <port> (e.g. COM5)",
            }),
            value("model", "model", "name")
                .help("Printer model for Bluetooth (default PT-P710BT, see --list-supported)"),
            flag("lp", "lp").short('L').help("Print via lp to a CUPS printer"),
            value("lp-dpi", "lp-dpi", "dpi").help("Render resolution for --lp (default 203)"),
            value("lp-width-px", "lp-width-px", "px")
                .help("Tape width in pixels for --lp (default 203)"),
            value("lp-options", "lp-options", "options")
                .help("Additional arguments for lp (split like a shell)"),
            flag("preview", "preview")
                .short('P')
                .help("Show the image and ask before printing or writing"),
        ])
        .next_help_heading(CONFIG)
        .args([
            value("config", "config", "file").help("Read this configuration file"),
            flag("no-config", "no-config").help("Do not read a configuration file"),
            flag("no-markdown", "no-markdown").help("Switch off markdown from the configuration"),
            flag("no-middlemark", "no-middlemark")
                .help("Switch off middlemark from the configuration"),
            flag("no-chain", "no-chain").help("Switch off chain from the configuration"),
            flag("no-precut", "no-precut").help("Switch off precut from the configuration"),
            flag("no-preview", "no-preview").help("Switch off preview from the configuration"),
            flag("no-debug", "no-debug").help("Switch off debug from the configuration"),
            flag("no-quiet", "no-quiet").help("Switch off quiet from the configuration"),
        ])
        .next_help_heading(OTHER)
        .args([
            flag("info", "info").help("Show info about detected tape"),
            flag("list-supported", "list-supported").help("Show printers supported by this version"),
            flag("list-ports", "list-ports")
                .help("Show the serial ports, e.g. of paired Bluetooth printers (for --bt-port)"),
            Arg::new("help").short('h').long("help").action(ArgAction::Help).help("Give this help list"),
            flag("usage", "usage").help("Give a short usage message"),
            Arg::new("version")
                .short('V')
                .long("version")
                .action(ArgAction::Version)
                .help("Print program version"),
        ])
}

/// Mapping of `clap` IDs to [`OptionId`] for the "given" set.
const OPTION_IDS: &[(&str, OptionId)] = &[
    ("debug", OptionId::Debug),
    ("no-debug", OptionId::NoDebug),
    ("quiet", OptionId::Quiet),
    ("no-quiet", OptionId::NoQuiet),
    ("font", OptionId::Font),
    ("code-font", OptionId::CodeFont),
    ("font-size", OptionId::FontSize),
    ("font-margin", OptionId::FontMargin),
    ("write-png", OptionId::WritePng),
    ("force-tape-width", OptionId::ForceTapeWidth),
    ("copies", OptionId::Copies),
    ("timeout", OptionId::Timeout),
    ("text", OptionId::Text),
    ("positional", OptionId::Positional),
    ("newline", OptionId::Newline),
    ("image", OptionId::Image),
    ("image-scaled", OptionId::ImageScaled),
    ("cutmark", OptionId::Cutmark),
    ("pad", OptionId::Pad),
    ("qrcode", OptionId::QrCode),
    ("qr-ecc", OptionId::QrEcc),
    ("markdown", OptionId::Markdown),
    ("no-markdown", OptionId::NoMarkdown),
    ("middlemark", OptionId::Middlemark),
    ("no-middlemark", OptionId::NoMiddlemark),
    ("cut", OptionId::Cut),
    ("chain", OptionId::Chain),
    ("no-chain", OptionId::NoChain),
    ("precut", OptionId::Precut),
    ("no-precut", OptionId::NoPrecut),
    ("margin", OptionId::Margin),
    ("align", OptionId::Align),
    ("info", OptionId::Info),
    ("usb", OptionId::Usb),
    ("bluetooth-address", OptionId::BluetoothAddress),
    ("bt-channel", OptionId::BtChannel),
    ("bt-port", OptionId::BtPort),
    ("model", OptionId::Model),
    ("lp", OptionId::Lp),
    ("lp-dpi", OptionId::LpDpi),
    ("lp-width-px", OptionId::LpWidthPx),
    ("lp-options", OptionId::LpOptions),
    ("preview", OptionId::Preview),
    ("no-preview", OptionId::NoPreview),
    ("config", OptionId::Config),
    ("no-config", OptionId::NoConfig),
    ("list-ports", OptionId::ListPorts),
];

/// Parses the command line (including the program name in `args[0]`) with the option set of
/// `platform`.
///
/// # Errors
/// [`ArgsError`] for syntax errors, invalid numbers of new options and V6.
pub fn parse<I, T>(args: I, platform: Platform, notes: &mut ParseNotes) -> Result<Parsed, ArgsError>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let matches = match command_for(platform).try_get_matches_from(args) {
        Ok(matches) => matches,
        Err(error) => {
            return match error.kind() {
                clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion => {
                    Ok(Parsed::Text(error.render().to_string()))
                }
                _ => Err(ArgsError::Syntax(error)),
            };
        }
    };
    if matches.get_flag("list-supported") {
        return Ok(Parsed::ListSupported);
    }
    if matches.get_flag("list-ports") {
        // V25: hidden on Linux, but parsed to name it.
        return if platform.supports(OptionId::ListPorts) {
            Ok(Parsed::ListPorts)
        } else {
            Err(ArgsError::Validation(ValidationError::NotSupported(
                OptionId::ListPorts,
            )))
        };
    }
    if matches.get_flag("usage") {
        return Ok(Parsed::Usage);
    }
    to_arguments(&matches, platform, notes).map(|args| Parsed::Run(Box::new(args)))
}

/// The usage line for `--usage`.
pub fn usage(platform: Platform) -> String {
    format!("{}\n", command_for(platform).render_usage())
}

fn is_given(matches: &ArgMatches, id: &str) -> bool {
    matches.value_source(id) == Some(clap::parser::ValueSource::CommandLine)
}

fn string(matches: &ArgMatches, id: &str) -> Option<String> {
    matches.get_one::<String>(id).cloned()
}

/// Last command-line index of an argument (for "last one wins" between switch pairs).
fn last_index(matches: &ArgMatches, id: &str) -> Option<usize> {
    if !is_given(matches, id) {
        return None;
    }
    matches.indices_of(id).and_then(Iterator::max)
}

/// `-m` vs. `--no-markdown` and friends: the later one wins (FA-CFG-03).
fn switch(matches: &ArgMatches, on: &str, off: &str) -> Option<bool> {
    match (last_index(matches, on), last_index(matches, off)) {
        (None, None) => None,
        (on, off) => Some(on > off),
    }
}

/// Reads a number like `strtol(…, 10)`: leading whitespace, optional sign, leading digits;
/// anything else gives 0 (FA-CLI-02). Out-of-range values saturate.
pub fn strtol(text: &str) -> i64 {
    let text = text.trim_start();
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let mut value: i64 = 0;
    for digit in digits.bytes().take_while(u8::is_ascii_digit) {
        let digit = i64::from(digit - b'0');
        value = value
            .saturating_mul(10)
            .saturating_add(if negative { -digit } else { digit });
    }
    value
}

/// Strict positive integer for the new options (FA-CLI-10).
fn strict_positive(matches: &ArgMatches, id: &'static str) -> Result<Option<u32>, ArgsError> {
    let Some(text) = string(matches, id) else {
        return Ok(None);
    };
    match text.parse::<u32>() {
        Ok(value) if value > 0 && !text.starts_with('+') => Ok(Some(value)),
        _ => Err(ArgsError::InvalidValue {
            option: id,
            value: text,
        }),
    }
}

/// `--qr-ecc`: `L`, `M`, `Q` or `H` (FA-QR-01).
fn qr_ecc(matches: &ArgMatches) -> Result<Option<QrEcc>, ArgsError> {
    string(matches, "qr-ecc")
        .map(|text| {
            QrEcc::parse(&text).ok_or(ArgsError::InvalidValue {
                option: "qr-ecc",
                value: text,
            })
        })
        .transpose()
}

/// `-N`: a channel ≥ 1 or `auto` (FA-BT-01, FA-BT-03).
fn bt_channel(matches: &ArgMatches) -> Result<Option<BtChannel>, ArgsError> {
    if string(matches, "bt-channel").as_deref() == Some("auto") {
        return Ok(Some(BtChannel::Auto));
    }
    Ok(strict_positive(matches, "bt-channel")?.map(BtChannel::Fixed))
}

/// Strict integer; the range is a rule of the core (V21).
fn strict_integer(matches: &ArgMatches, id: &'static str) -> Result<Option<i64>, ArgsError> {
    let Some(text) = string(matches, id) else {
        return Ok(None);
    };
    let digits = text.strip_prefix('-').unwrap_or(&text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ArgsError::InvalidValue {
            option: id,
            value: text,
        });
    }
    text.parse::<i64>()
        .map(Some)
        .map_err(|_| ArgsError::InvalidValue {
            option: id,
            value: text,
        })
}

/// A positional argument: an image like `-I` if it ends in `.png` (any case), otherwise text like
/// `-t` (FA-CLI-01, Q-44, Q-73). Only the ending counts; a missing file is a load error.
fn positional(argument: String) -> PrintCommand {
    let is_png = argument
        .len()
        .checked_sub(4)
        .and_then(|start| argument.get(start..))
        .is_some_and(|end| end.eq_ignore_ascii_case(".png"));
    if is_png {
        PrintCommand::Image(argument, true)
    } else {
        PrintCommand::Text(argument)
    }
}

/// A print command with its position on the command line.
#[derive(Clone)]
enum PrintCommand {
    Text(String),
    Newline(String),
    Image(String, bool),
    Cutmark,
    Pad(i64),
    QrCode(String),
    Align(String),
    Cut,
}

fn print_commands(matches: &ArgMatches) -> Vec<(usize, PrintCommand)> {
    let mut commands = Vec::new();
    let mut values = |id: &str, make: &dyn Fn(String) -> PrintCommand| {
        if let (Some(indices), Some(values)) =
            (matches.indices_of(id), matches.get_many::<String>(id))
        {
            commands.extend(
                indices
                    .zip(values)
                    .map(|(index, value)| (index, make(value.clone()))),
            );
        }
    };
    values("text", &PrintCommand::Text);
    values("positional", &positional);
    values("newline", &PrintCommand::Newline);
    values("image", &|path| PrintCommand::Image(path, false));
    values("image-scaled", &|path| PrintCommand::Image(path, true));
    values("pad", &|value| PrintCommand::Pad(strtol(&value)));
    values("qrcode", &PrintCommand::QrCode);
    values("align", &PrintCommand::Align);
    for (id, command) in [
        ("cutmark", PrintCommand::Cutmark),
        ("cut", PrintCommand::Cut),
    ] {
        if is_given(matches, id)
            && let Some(indices) = matches.indices_of(id)
        {
            commands.extend(indices.map(|index| (index, command.clone())));
        }
    }
    commands.sort_by_key(|(index, _)| *index);
    commands
}

fn transports(matches: &ArgMatches) -> Vec<TransportKind> {
    let mut found: Vec<(usize, TransportKind)> = Vec::new();
    for (id, kind) in [
        ("usb", TransportKind::Usb),
        ("bluetooth-address", TransportKind::Bluetooth),
        ("bt-port", TransportKind::Bluetooth),
        ("lp", TransportKind::Lp),
    ] {
        if is_given(matches, id)
            && let Some(indices) = matches.indices_of(id)
        {
            found.extend(indices.map(|index| (index, kind)));
        }
    }
    found.sort_by_key(|(index, _)| *index);
    found.into_iter().map(|(_, kind)| kind).collect()
}

fn to_arguments(
    matches: &ArgMatches,
    platform: Platform,
    notes: &mut ParseNotes,
) -> Result<Arguments, ArgsError> {
    let mut builder = JobListBuilder::new();
    for (_, command) in print_commands(matches) {
        match command {
            PrintCommand::Text(text) => builder.text(&text),
            PrintCommand::Newline(text) => builder.newline(&text),
            PrintCommand::Image(path, scaled) => {
                builder.image(path, scaled);
                Ok(())
            }
            PrintCommand::Cutmark => {
                builder.cutmark();
                Ok(())
            }
            PrintCommand::Pad(pixels) => {
                builder.pad(pixels);
                Ok(())
            }
            PrintCommand::QrCode(content) => {
                builder.qrcode(&content);
                Ok(())
            }
            PrintCommand::Cut => {
                builder.cut();
                Ok(())
            }
            PrintCommand::Align(value) => {
                builder.align(Align::parse(&value).unwrap_or_else(|| {
                    notes.unknown_alignment = true;
                    Align::Left
                }));
                Ok(())
            }
        }
        .map_err(ArgsError::Validation)?;
    }
    Ok(Arguments {
        given: OPTION_IDS
            .iter()
            .filter(|(id, _)| is_given(matches, id))
            .map(|(_, option)| *option)
            .collect(),
        cuts: builder.cuts().to_vec(),
        jobs: builder.build(),
        font: string(matches, "font"),
        code_font: string(matches, "code-font"),
        font_size: string(matches, "font-size").map(|v| strtol(&v)),
        font_margin: string(matches, "font-margin").map(|v| strtol(&v)),
        write_png: string(matches, "write-png").map(Into::into),
        force_tape_width: string(matches, "force-tape-width").map_or(0, |v| strtol(&v)),
        copies: string(matches, "copies").map(|v| strtol(&v)),
        timeout: string(matches, "timeout").map(|v| strtol(&v)),
        markdown: switch(matches, "markdown", "no-markdown"),
        middlemark: switch(matches, "middlemark", "no-middlemark"),
        qr_ecc: qr_ecc(matches)?,
        chain: switch(matches, "chain", "no-chain"),
        precut: switch(matches, "precut", "no-precut"),
        preview: switch(matches, "preview", "no-preview"),
        debug: switch(matches, "debug", "no-debug"),
        quiet: switch(matches, "quiet", "no-quiet"),
        cut: is_given(matches, "cut"),
        info: is_given(matches, "info"),
        margin: strict_integer(matches, "margin")?,
        transports: transports(matches),
        bluetooth_address: matches
            .get_many::<String>("bluetooth-address")
            .and_then(Iterator::last)
            .cloned(),
        bt_channel: bt_channel(matches)?,
        bt_port: matches
            .get_many::<String>("bt-port")
            .and_then(Iterator::last)
            .cloned(),
        model: string(matches, "model"),
        lp_dpi: strict_positive(matches, "lp-dpi")?,
        lp_width_px: strict_positive(matches, "lp-width-px")?,
        lp_options: string(matches, "lp-options"),
        config_file: string(matches, "config").map(Into::into),
        no_config: is_given(matches, "no-config"),
        platform,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_is_consistent() {
        for platform in Platform::ALL {
            command_for(platform).debug_assert();
        }
    }

    #[test]
    fn fa_plt_05_hidden_options_and_epilog() {
        let help = |platform| command_for(platform).render_help().to_string();
        let linux = help(Platform::Linux);
        assert!(linux.contains("--bluetooth-address") && !linux.contains("--bt-port"));
        assert!(linux.contains("~/.config/pt-print/config.toml"));
        let windows = help(Platform::Windows);
        assert!(windows.contains("--bt-port") && !windows.contains("--bt-channel"));
        assert!(!windows.contains("--lp") && windows.contains("PowerShell"));
        assert!(windows.contains("%APPDATA%\\pt-print\\config.toml"));
        let macos = help(Platform::MacOs);
        assert!(macos.contains("--lp-options") && !macos.contains("--bluetooth-address"));
        assert!(macos.contains("~/Library/Application Support/pt-print/config.toml"));
        assert!(linux.starts_with(ABOUT) && windows.starts_with(ABOUT));
    }

    #[test]
    fn fa_cli_02_strtol() {
        assert_eq!(strtol("42"), 42);
        assert_eq!(strtol("  -7x"), -7);
        assert_eq!(strtol("+3"), 3);
        assert_eq!(strtol("abc"), 0);
        assert_eq!(strtol(""), 0);
        assert_eq!(strtol("99999999999999999999999"), i64::MAX);
    }
}
