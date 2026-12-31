// SPDX-License-Identifier: GPL-3.0-only
//! Command line syntax (FR-CLI-01…11): `clap` definition and mapping to [`Arguments`].
//!
//! Only syntax lives here (unknown options, missing values, number formats). Every rule about
//! combinations and values is in `pt-print-core` (NFR-12).

use std::ffi::OsString;
use std::ops::RangeInclusive;
use std::str::FromStr;

use clap::{Arg, ArgAction, ArgMatches, Command};
use pt_print_core::{
    AUTO, Align, Arguments, Auto, BtChannel, DEFAULT_MODEL, DataFile, Direction, Dither, Ends,
    FontQuery, FontSize, FrameStyle, GivenValue, GlobalOptions, JobListBuilder, Length, Ligatures,
    LineDistribution, MAX_CUT_EVERY, MAX_FORCED_WIDTH_PX, MAX_LP_DPI, MAX_LP_WIDTH_PX,
    MAX_TEXT_THRESHOLD, NONE, OptionId, Overlay, Platform, QrEcc, RowHeight, Scope, Sequence,
    Setting, Switch, Switches, TapeInfo, TextFileKind, TransportKind, VAlign, VBox,
    ValidationError, measure_extra_valid, setting, tape_of_width, tape_widths_text,
};

/// Program name used in messages.
pub const PROGRAM: &str = "pt-print";

/// Head of the help text, the same on every platform (FR-CLI-05, Q-74).
const ABOUT: &str = "pt-print is a command line tool to print labels on Brother P-Touch printers.";

/// Line breaks with a Unix shell (FR-TXT-01a).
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

/// Line breaks with PowerShell and cmd.exe (FR-PLT-05).
const LINE_BREAKS_WINDOWS: &str = "\
Line breaks in text (all equivalent):
  pt-print -t 'foo\\nbar\\nbaz'      the program splits at the literal \\n
  pt-print 'foo\\nbar\\nbaz'         the same as positional argument
  pt-print -t \"foo`nbar`nbaz\"      PowerShell: real line breaks
  pt-print -t foo -n bar -n baz    single lines (also in cmd.exe)
Texts starting with '-' go after '--': pt-print -- -5V";

/// The help epilog: configuration file and line breaks of the platform (FR-CLI-05, FR-PLT-05).
fn epilog(platform: Platform) -> String {
    let line_breaks = match platform {
        Platform::Windows => LINE_BREAKS_WINDOWS,
        Platform::Linux | Platform::MacOs => LINE_BREAKS_UNIX,
    };
    format!(
        "Words as values can be abbreviated: -a r, --valign t, --font-size a.\n\n\
         Configuration file: {}.\n\n{line_breaks}",
        platform.config_file_hint()
    )
}

// The groups of `--help`, in this order (FR-CLI-05, Q-159).
const CONTENT: &str = "content (printed in the order given)";
const TEXT_FORMAT: &str = "text format";
const TEXT_LAYOUT: &str = "text layout (for all texts, with --multi-label for the following ones)";
const LABEL: &str = "label";
const PRINTING: &str = "printing and cutting";
const OUTPUT: &str = "output and preview";
const CONNECTION: &str = "printer connection";
const CONFIG: &str = "configuration";
const INFORMATION: &str = "information and messages";

/// What the command line asks for before any rule is applied.
#[derive(Debug)]
pub enum Parsed {
    /// `--help`: text for stdout.
    Text(String),
    /// `--usage`.
    Usage,
    /// `--version`, with `--verbose` the build (FR-CLI-05, FR-EXT-19).
    Version {
        /// `--verbose`.
        verbose: bool,
    },
    /// A list without words to search for, with `--verbose` its details (FR-EXT-19).
    ListPrinters {
        /// What it shows.
        printers: Printers,
        /// `--verbose`.
        verbose: bool,
    },
    /// `--list-symbols` (FR-INF-03).
    ListSymbols(List),
    /// `--list-fonts` (FR-EXT-13).
    ListFonts(List, FontQuery),
    /// Normal run.
    Run(Box<Arguments>),
}

/// What a list without words to search for shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Printers {
    /// `--list-supported`, with `--verbose` one line per model (FR-INF-02).
    Supported,
    /// `--list-connected-usb`, with `--verbose` the USB ID and the access (FR-EXT-02).
    ConnectedUsb,
    /// `--list-ports` (Windows, macOS; FR-PLT-02, Q-90).
    Ports,
    /// `--list-bluetooth`, with `--verbose` the state of every printer (Linux; FR-EXT-14).
    Bluetooth,
}

/// What an option that only shows a list lists.
#[derive(Debug, Clone, Copy)]
enum Listed {
    Printers(Printers),
    Symbols,
    Fonts,
}

/// The options that only show a list; the first one of them that is given counts.
const LISTS: [(OptionId, Listed); 6] = [
    (
        OptionId::ListSupported,
        Listed::Printers(Printers::Supported),
    ),
    (OptionId::ListSymbols, Listed::Symbols),
    (OptionId::ListFonts, Listed::Fonts),
    (
        OptionId::ListConnectedUsb,
        Listed::Printers(Printers::ConnectedUsb),
    ),
    (OptionId::ListPorts, Listed::Printers(Printers::Ports)),
    (
        OptionId::ListBluetooth,
        Listed::Printers(Printers::Bluetooth),
    ),
];

/// A list to search, with a picture if `--preview` is given (FR-EXT-15).
#[derive(Debug)]
pub struct List {
    /// The words to search for; may be empty.
    pub words: String,
    /// `--force`: more entries.
    pub force: bool,
    /// `--verbose`: further columns.
    pub verbose: bool,
    /// `--quiet`: no notes.
    pub quiet: bool,
    /// What the picture shows; `None` without `--preview`.
    pub picture: Option<Picture>,
}

/// The picture of a [`List`].
#[derive(Debug)]
pub struct Picture {
    /// `--font-size`.
    pub size: FontSize,
    /// The sample for fonts, if `--text` is given.
    pub sample: Option<String>,
}

/// Errors of the command-line layer.
#[derive(Debug)]
pub enum ArgsError {
    /// Syntax error from `clap` (exit 64).
    Syntax(clap::Error),
    /// Number of a new option not valid (FR-CLI-10, exit 1).
    InvalidValue {
        /// Long option name.
        option: OptionId,
        /// The value as given.
        value: String,
    },
    /// Not a width of `--tape-width` or `--require-tape` (FR-OUT-02, Q-191 (7), exit 1).
    InvalidTapeWidth {
        /// The option.
        option: OptionId,
        /// The value as given.
        value: String,
    },
    /// A rule that is checked while parsing: an option that this platform does not have, or the
    /// words of a picture with symbols or fonts (FR-EXT-15).
    Validation(ValidationError),
}

/// An option with a value; its ID is its long name, as in [`OptionId::long`].
fn value(name: &'static str, value_name: &'static str) -> Arg {
    Arg::new(name)
        .long(name)
        .value_name(value_name)
        .num_args(1)
        .allow_hyphen_values(true)
}

fn flag(name: &'static str) -> Arg {
    Arg::new(name).long(name).action(ArgAction::SetTrue)
}

fn appended(arg: Arg) -> Arg {
    arg.action(ArgAction::Append)
}

/// An option without a value whose place counts, like `--cutmark` (FR-CLI-03). Append without a
/// value gives one index per occurrence; Count keeps only the last one.
fn order_switch(id: &'static str, help: &'static str) -> Arg {
    Arg::new(id)
        .long(id)
        .action(ArgAction::Append)
        .num_args(0)
        .default_missing_value("")
        .help(help)
}

/// `-B` selects the Bluetooth printer: `--bt-address` on Linux, `--bt-port` on Windows and macOS
/// (FR-CLI-01, chapter 18, Q-124). Both options are parsed on every platform (V25), so only the
/// one of the platform gets the short option.
fn bluetooth_short(arg: Arg, on_this_platform: bool) -> Arg {
    if on_this_platform {
        arg.short('B')
    } else {
        arg
    }
}

/// The `clap` command of the platform this program is built for (FR-CLI-01…11).
pub fn command() -> Command {
    command_for(Platform::current())
}

/// The `clap` command of `platform`: options the platform does not support are hidden from help
/// and usage, but still parsed, so that V25 can name them (chapter 18, Q-78).
pub fn command_for(platform: Platform) -> Command {
    // `mut_args` keeps the order of the definition (README, NFR-07); `mut_arg` would move the
    // hidden options to the end.
    definition(platform).mut_args(|arg| {
        let hidden = option_of(&arg).is_some_and(|option| !platform.supports(option));
        // `--font-margin` stays hidden everywhere (removed, V29)
        let hidden = hidden || arg.is_hide_set();
        arg.hide(hidden)
    })
}

/// [`command_for`] as the program runs it: `--help` leaves out `--feed`, the C name of
/// `--margin <px>px`, like the aliases. The man pages and the README keep it, so they are
/// generated from [`command_for`] (FR-CLI-05, Q-205).
pub(crate) fn program_command(platform: Platform) -> Command {
    command_for(platform).mut_args(|arg| {
        if option_of(&arg) == Some(OptionId::Feed) {
            arg.hide(true)
        } else {
            arg
        }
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
        .next_help_heading(CONTENT)
        .args([
            appended(value("text", "text").short('t')).help(
                "Print line of <text>. If the text contains spaces, use quotation marks around \
                 it. \\n will be replaced by a newline, \\u03a9 or \\u{3a9} by this Unicode \
                 character",
            ),
            Arg::new("positional")
                .value_name("TEXT")
                .action(ArgAction::Append)
                .num_args(1..)
                // next to --text; `clap` puts positional arguments last by default
                .display_order(0)
                .help(
                    "Text, like --text at the same position; a file ending in .png is an image, \
                     like --image-scaled, one ending in .txt a text, like --text-file, one ending \
                     in .md too, with --markdown; - reads a text or a png image from stdin",
                ),
            appended(value("text-file", "file")).help(
                "Print the text of a UTF-8 file, line by line, like --text; \\n stays as it is; - \
                 reads it from stdin",
            ),
            appended(value("newline", "text").short('n')).help(
                "Add text in a new line. \\n and \\u are replaced as in --text",
            ),
            appended(value("image", "file").short('i'))
                .help("Print the given png image (converted to black/white); - reads it from stdin"),
            appended(value("image-scaled", "file").short('I')).help(
                "Print the given png image (converted to black/white), scaled down if higher \
                 than the tape width; - reads it from stdin",
            ),
            appended(value("image-threshold", "percent")).help(
                "Luminance in percent below which a dot of an image is black, 1-100 (default 50); \
                 larger is darker",
            ),
            // The value only with `=`, so that `--dither photo.png` keeps the image (FR-EXT-11).
            appended(value("dither", "pattern"))
                .num_args(0..=1)
                .require_equals(true)
                .default_missing_value("pairs")
                .help(
                    "Print the gray tones of images as a pattern of dots, e.g. for photos; with \
                     --high-resolution of pairs of dots: pairs (default), or of every dot: fine, \
                     sharper, but dark tones become black",
                ),
            order_switch("no-dither", "Switch off --dither"),
            appended(value("qrcode", "text").short('Q'))
                .help("Print <text> as a QR code across the tape"),
            appended(value("pad", "length").short('p')).help(
                "Add blank tape: mm (default, e.g. 5 or 2.5), cm or px (e.g. 30px); 0.1-100 mm or \
                 1-1000 px",
            ),
            // The value only with `=`, so that `--vline 5` keeps the text `5` (FR-MRK-04).
            appended(value("vline", "length"))
                .num_args(0..=1)
                .require_equals(true)
                .default_missing_value("1px")
                .help(
                    "Print a vertical line over the width of the tape, 1 px thick or <length>: \
                     mm (default), cm or px, 0.1-100 mm or 1-1000 px; repeat it for a thicker line",
                ),
            appended(value("draw-svg-path", "data")).help(
                "Draw SVG path data, the attribute d of an SVG path, e.g. 'M0 0L9 9H30', as high as \
                 the tape or as --draw-viewbox says",
            ),
            appended(value("draw-viewbox", "min-x min-y width height")).help(
                "Area of the drawings in the coordinates of their path, scaled to the \
                 height of the tape, as viewBox in SVG, e.g. '0 0 32 24'; none: the bounding box \
                 of the path (default)",
            ),
            appended(value("draw-stroke", "length")).help(
                "Thickness of the lines of the drawings on the tape: mm (default), cm or \
                 px, 0.1-10 mm or 1-100 px (default 2px)",
            ),
            order_switch(
                "draw-fill",
                "Fill the drawings instead of drawing their lines, e.g. for icons",
            ),
            order_switch("no-draw-fill", "Switch off --draw-fill"),
            // The value only with `=`, so that `--overlay Cellar` keeps the text (FR-OUT-10).
            appended(value("overlay", "color"))
                .num_args(0..=1)
                .require_equals(true)
                .default_missing_value("black")
                .help(
                    "Draw the next text, image or other content on top of the previous one \
                     instead of after it, the shorter one centered or placed by --align: black \
                     (default), or white to cut it out",
                ),
            // The value only with `=`, so that `--below 4` keeps the text `4` (FR-OUT-11).
            appended(value("below", "height"))
                .num_args(0..=1)
                .require_equals(true)
                .default_missing_value(NO_VALUE)
                .help(
                    "Put the next text, image or other content below the previous one instead of \
                     after it, e.g. a text below an icon, the shorter one centered or placed by \
                     --align; <height> of its row: mm (default), cm or px, 0.1-100 mm or 1-1417 \
                     px, or 1%-99% (default: equal rows)",
                ),
            appended(value("row-gap", "length")).help(
                "Space between the contents of --below: mm (default), cm or px, 0-20 mm or 0-300 px \
                 (default 0.3)",
            ),
            order_switch("cutmark", "Print a mark where the tape should be cut").short('c'),
            order_switch(
                "cut",
                "Cut the tape here; without anything to print: cut immediately; between texts \
                 and other content only with --multi-label",
            ).short('C'),
            flag("multi-label").help(
                "Print several labels, cut between them with --cut; settings such as --align or \
                 --frame then apply from their position on instead of to the whole label",
            ),
        ])
        .next_help_heading(TEXT_FORMAT)
        .args([
            flag("markdown").short('m').help(
                "Interpret texts as Markdown: **bold**, *italic*, ++underline++, \
                 ~~strikethrough~~, `code`, --- (rule between lines), ![alt](file.png)",
            ),
            flag("latex").help(
                "Set LaTeX formulas between $ in texts, also with --markdown, e.g. \
                 '$R_1 = 10\\,\\mathrm{k}\\Omega$' (single quotes); \\$ is the character $",
            ),
            appended(value("font", "file>|<name"))
                .help("Use font <file> or <name>[:<style>...]; auto = the built-in Roboto (default), also with styles, e.g. auto:bold"),
            appended(value("code-font", "name"))
                .help("Font for inline code with --markdown; auto = the built-in Roboto Mono (default)"),
            appended(value("symbol-fonts", "fonts")).help(
                "Fonts for characters the font lacks, separated by commas and searched in this \
                 order, e.g. 'Segoe UI Emoji,auto'; auto = the built-in ones (default)",
            ),
            appended(value("font-size", "size"))
                .short('s')
                .alias("fontsize")
                .help("Font size in pt, e.g. 8.5; auto (default) or 0: as large as the tape allows"),
            appended(value("min-font-size", "pt"))
                .help("Smallest automatic font size of the texts (default 4)"),
            appended(value("max-font-size", "pt")).help(
                "Largest automatic font size of the texts (0.01-144); none: no limit",
            ),
            // removed in M11.5 (V29): accepted only to name --vmargin
            value("font-margin", "size")
                .alias("fontmargin")
                .hide(true),
            value("text-threshold", "percent").help(
                "Coverage in percent from which a dot of text is black, 1-100 or auto (default: \
                 44, 36 with --high-resolution); smaller is heavier",
            ),
            appended(value("ligatures", "standard|all")).help(
                "Ligatures of the texts: standard (those of the font such as fi, default), \
                 all (also its optional ones, e.g. ff and st in Roboto)",
            ),
            appended(value("direction", "auto|ltr|rtl")).help(
                "Base direction of the lines of the texts, for mixed text from right to left: \
                 auto (from the first letter, default), ltr, rtl",
            ),
        ])
        .next_help_heading(TEXT_LAYOUT)
        .args([
            appended(value("align", "left|center|right").short('a')).help(
                "Align the lines of the texts (default: left, right for text from right to left) \
                 and the shorter content with --overlay and --below (default: center)",
            ),
            appended(value("valign", "center|top|bottom")).help(
                "top/bottom: set the lines of the texts as a compact block at that edge, \
                 before --line-distribution; center (default): as --line-distribution says",
            ),
            appended(value(
                "line-distribution",
                "around|evenly|between|stack",
            ))
            .help(
                "Distribute the free space across the tape for the texts: around \
                 (margins half a gap, default), evenly (margins as gaps), between (no margins), \
                 stack (lines at the font's line spacing)",
            ),
            appended(value("line-spacing", "factor")).help(
                "Baseline distance of the texts as a factor of the font's line spacing \
                 (0.5-5, e.g. 1.2); auto: not set",
            ),
            appended(value("line-gap", "length")).help(
                "Added to the baseline distance of the texts: mm (default, e.g. 1.5), cm or \
                 px (e.g. 4px); 0-20 mm or 0-300 px; auto: not set",
            ),
            order_switch(
                "tight-lines",
                "Set the lines of the texts closer: descenders may reach down to the capitals \
                 of the next line, larger automatic font size",
            ),
            order_switch("no-tight-lines", "Switch off --tight-lines"),
            appended(value("vbox", "ink|measure|font|cap")).help(
                "Line box of the texts for font size and position: ink (default), \
                 measure (measuring text), font (ascender to descender), cap (capitals, \
                 descenders outside)",
            ),
            appended(value("measure-extra", "characters")).help(
                "Characters added to the measuring text of --vbox measure for all texts, e.g. ÄÖÜ (at most 100)",
            ),
            appended(value("max-length", "length")).help(
                "Maximum length of the texts, the font gets smaller: mm (default), cm or \
                 px, e.g. 60 or 300px; 1-1000 mm; none: no limit",
            ),
            appended(value("fixed-length", "length")).help(
                "Fixed length of the texts, padded by -a, the font gets smaller: mm \
                 (default), cm or px, e.g. 60 or 300px; 1-1000 mm; none: off",
            ),
            order_switch(
                "wrap",
                "Wrap the lines of the texts into --max-length or --fixed-length, as large as \
                 possible",
            ).short('W'),
            order_switch("no-wrap", "Switch off --wrap").alias("no-W"),
            order_switch("rotate", "Rotate the texts by --angle").short('r'),
            order_switch("no-rotate", "Switch off --rotate").alias("no-r"),
            order_switch(
                "rotate-repeat",
                "Rotate the texts by --angle and repeat them along --max-length or \
                 --fixed-length",
            ),
            order_switch(
                "no-rotate-repeat",
                "Switch off --rotate-repeat",
            ),
            appended(value("angle", "90|180|270|-90"))
                .allow_negative_numbers(true)
                .help(
                    "Angle of --rotate, --rotate-repeat and --vertical for the texts, \
                     counterclockwise (default 90)",
                ),
            order_switch(
                "vertical",
                "Print the texts with upright letters one below the other along the \
                 tape, each line a column",
            ),
            order_switch("no-vertical", "Switch off --vertical"),
            appended(value("column-gap", "length")).help(
                "Space between the columns of --vertical for the texts: mm (default), cm \
                 or px, 0-20 mm or 0-300 px; auto: half the font size",
            ),
            order_switch(
                "flag",
                "Print the texts as flag labels for cables, --max-length or --fixed-length \
                 long, the text in each half",
            )
            .short('F'),
            order_switch("no-flag", "Switch off --flag").alias("no-F"),
            appended(value("cable-diameter", "length")).help(
                "Cable diameter of the flag labels for the wrap area: mm (default), cm or \
                 px, 1-50 mm; none: a tenth of the length",
            ),
            order_switch("fold-marks", "Fold marks on the flag labels (default)"),
            order_switch(
                "no-fold-marks",
                "No fold marks on the flag labels",
            ),
        ])
        .next_help_heading(LABEL)
        .args([
            value("margin", "length").help(
                "Margin before and after the label: mm (default, e.g. 2.5), cm or px (e.g. 20px), one \
                 value or <before>:<after>; 2-127 mm or 14-900 px (28-1800 px with \
                 --high-resolution); auto: the default of the printer (default); with --write-png \
                 white columns in the image",
            ),
            value("feed", "px")
                .help("Margin before and after the label in px, like --margin <px>px"),
            appended(value("vmargin", "length")).help(
                "Margin at the top and bottom for the texts, images and QR codes, \
                 counted from the edge of the tape: mm (default), cm or px, one value or \
                 <top>:<bottom>, e.g. 1 or 1mm:2mm",
            ),
            order_switch(
                "invert",
                "Print the texts, images, padding and lines white on black (not QR \
                 codes and cut marks)",
            ),
            order_switch("no-invert", "Switch off --invert"),
            // The value only with `=`, so that `--frame Cellar` keeps the text (FR-OUT-09).
            appended(value("frame", "style"))
                .num_args(0..=1)
                .require_equals(true)
                .default_missing_value("square")
                .help(
                    "Print one frame around all texts, images and other content, with \
                     --multi-label up to --no-frame: square (default), round, double, dashed, lines (only at the \
                     top and bottom), thick-thin, thin-thick (outer line first), \
                     thick-thin-round or thin-thick-round",
                ),
            order_switch("no-frame", "No frame; with --multi-label the end of --frame"),
            appended(value("frame-stroke", "length")).help(
                "Thickness of the lines of the frames, of the thin line if they differ: mm (default), cm or px, 0.1-10 mm or \
                 1-100 px (default 2px)",
            ),
            flag("mirror").help(
                "Mirror the label along the tape, e.g. for clear tape read through a window",
            ),
            flag("full-width").help(
                "Use the whole width of the tape up to its edges, beyond the print area of the \
                 printer manual",
            ),
            flag("middlemark").short('M').help(
                "Print a 1mm mark at the top and bottom edge, in the middle of the finished label",
            ),
            value("qr-ecc", "low|medium|quartile|high")
                .help("Error correction of QR codes: low, medium (default), quartile or high"),
            flag("force").short('f').help(
                "Print with a warning instead of failing if an image or text does not fit (it is \
                 clipped), --vmargin has no effect or a QR code is hard to scan",
            ),
        ])
        .next_help_heading(PRINTING)
        .args([
            value("copies", "number").help("Sets the number of identical prints"),
            value("sequence", "from:to[:step]").help(
                "Print one label for each number, which replaces {n} in texts, QR codes and image \
                 paths, e.g. 1:24, 01:24 (two digits) or 24:1; {{ and }} print braces",
            ),
            value("data", "file").help(
                "Print one label for each row of a table with tab-separated values (- for stdin); \
                 its first line names the columns, whose values replace {name} as with --sequence",
            ),
            value("require-tape", "mm").help(format!(
                "Print only if a tape of this width in mm is in the printer, otherwise stop with \
                 an error: {}",
                tape_widths_text()
            )),
            flag("auto-cut").short('A').alias("precut").help(
                "Add a cut before the label (useful in chain mode for cuts with minimal waste)",
            ),
            flag("chain")
                .short('8')
                .help("Skip final feed of label and any automatic cut"),
            value("cut-every", "n").help(
                "With --copies, cut after every <n> labels (0-99, default 1; none or 0: only at \
                 the end)",
            ),
            flag("halfcut").help(
                "Cut only the tape, not its backing, between labels (printers with a half cutter)",
            ),
            flag("compensate-cut").help(
                "With automatic cutting, send the raster line twice that the printer loses when \
                 it stops to cut (PT-P710BT)",
            ),
            flag("high-resolution")
                .short('H')
                .alias("hires")
                .help(
                "Print with twice the resolution along the tape (printers that support it); the \
                 label keeps its length",
            ),
        ])
        .next_help_heading(OUTPUT)
        .args([
            value("write-png", "file")
                .short('w')
                .alias("writepng")
                .help("Instead of printing, write output to png <file>"),
            value("tape-width", "mm").help(format!(
                "Tape width in mm, use together with --write-png or --preview without a printer \
                 connected: {} (36 needs --model)",
                tape_widths_text()
            )),
            value("force-tape-width", "px").help(
                "Set tape width in pixels, use together with --write-png or --preview without a \
                 printer connected",
            ),
            flag("preview").short('P').help(
                "Show the image and ask before printing or writing; with --tape-width or \
                 --force-tape-width and without --write-png only show it",
            ),
        ])
        .next_help_heading(CONNECTION)
        .args([
            flag("usb").short('U').help("Print via USB (default)"),
            value("usb-serial", "serial|auto")
                .alias("serial")
                .help("Use the USB printer with this serial number (see --list-connected-usb), or auto (default) for the first one found"),
            appended(bluetooth_short(
                value("bt-address", "MAC|auto"),
                platform == Platform::Linux,
            ))
            .help(
                "Print via Bluetooth (RFCOMM) to the paired printer <MAC> (see --list-bluetooth), or \
                 auto for the only paired one",
            ),
            value("bt-channel", "n|auto")
                .short('N')
                .help("RFCOMM channel, or auto (default) to search channels 1-30"),
            appended(bluetooth_short(
                value("bt-port", "port"),
                platform != Platform::Linux,
            ))
            .help(match platform {
                Platform::MacOs => {
                    "Print via Bluetooth to the paired printer on serial port <port> \
                     (e.g. /dev/cu.PT-P710BT)"
                }
                _ => "Print via Bluetooth to the paired printer on serial port <port> (e.g. COM5)",
            }),
            value("model", "name")
                .help(format!(
                    "Printer model for Bluetooth and --tape-width (default {DEFAULT_MODEL}, see \
                     --list-supported)"
                )),
            value("timeout", "seconds")
                .help(
                "Timeout waiting for the printer status; auto (default): 1, or a minimum known for the \
                 printer; none or 0: no limit",
            ),
            flag("compress").help(
                "Send the raster lines compressed (PT-P710BT, PT-P750W); fewer bytes, e.g. for \
                 Bluetooth",
            ),
            flag("lp").short('L').help("Print via lp to a CUPS printer"),
            value("lp-dpi", "dpi").help("Render resolution for --lp (default 203)"),
            value("lp-width-px", "px")
                .help("Tape width in pixels for --lp (default 203)"),
            value("lp-options", "options")
                .help("Additional arguments for lp (split like a shell)"),
        ])
        .next_help_heading(CONFIG)
        .args([
            value("config", "file").help("Read this configuration file"),
            flag("no-config").help("Do not read a configuration file"),
            flag("show-config").help(
                "Show the effective configuration as TOML with where each value comes from, \
                 with --verbose also the defaults; prints nothing",
            ),
            flag("no-multi-label")
                .help("Switch off multi-label from the configuration"),
            flag("no-markdown")
                .alias("no-m")
                .help("Switch off markdown from the configuration"),
            flag("no-latex").help("Switch off latex from the configuration"),
            flag("no-mirror").help("Switch off mirror from the configuration"),
            flag("no-full-width")
                .help("Switch off full-width from the configuration"),
            flag("no-middlemark")
                .alias("no-M")
                .help("Switch off middlemark from the configuration"),
            flag("no-auto-cut")
                .alias("no-A")
                .help("Switch off auto-cut from the configuration"),
            flag("no-chain")
                .alias("no-8")
                .help("Switch off chain from the configuration"),
            flag("no-halfcut").help("Switch off halfcut from the configuration"),
            flag("no-compensate-cut")
                .help("Switch off compensate-cut from the configuration"),
            flag("no-high-resolution")
                .alias("no-H")
                .help("Switch off high-resolution from the configuration"),
            flag("no-preview")
                .alias("no-P")
                .help("Switch off preview from the configuration"),
            flag("no-compress").help("Switch off compress from the configuration"),
            flag("no-quiet")
                .alias("no-q")
                .help("Switch off quiet from the configuration"),
            flag("no-debug").help("Switch off debug from the configuration"),
        ])
        .next_help_heading(INFORMATION)
        .args([
            flag("info").help("Show info about detected tape"),
            flag("list-supported").help("Show printers supported by this version, with --verbose their properties"),
            // Nothing is printed, so all words after it belong to it (Q-221).
            value("list-symbols", "word")
                .num_args(0..)
                .allow_hyphen_values(false)
                .help(
                    "Find built-in symbols by English words, e.g. battery, or list the group \
                     <word>; without <word>: show the groups, with --force all symbols; with \
                     --verbose also the search words, with --preview also as a picture",
                ),
            // as `--list-symbols` (Q-229)
            value("list-fonts", "word")
                .num_args(0..)
                .allow_hyphen_values(false)
                .help(
                    "List the fonts for --font, --code-font and --symbol-fonts, with <word> only \
                     those with it in the name, e.g. mono; a word with a colon is a property, e.g. \
                     :mono, :handwriting, :thai,lao or :chars=ÄÖ; without one for the script \
                     only fonts for Latin letters and symbols, :all for all; one line per \
                     family, with --force also \
                     its members; with --verbose also the files, with --preview also as a \
                     picture with the text of -t in the size of -s",
                ),
            flag("list-connected-usb")
                .alias("list-connected")
                .help("Show the connected USB printers and their serial numbers, with --verbose also USB ID and access"),
            flag("list-bluetooth")
                .help("Show the paired Bluetooth printers and their addresses (for -B), with --verbose also their state"),
            flag("list-ports")
                .help(
                    "Show the serial ports, e.g. of paired Bluetooth printers (for --bt-port), with \
                     --verbose also their USB device or Bluetooth address",
                ),
            flag("quiet")
                .short('q')
                .help("Print nothing but errors and the requested output"),
            flag("verbose")
                .short('v')
                .help(
                    "Show more: the properties of --list-supported, the search words of \
                     --list-symbols, the files of --list-fonts, USB ID and access with \
                     --list-connected-usb, the state of paired Bluetooth printers, the details of serial ports, the build with --version, all keys with --show-config, \
                     a line per label of a series or copies",
                ),
            flag("debug").help("Enable debug output"),
            Arg::new("help").short('h').long("help").action(ArgAction::Help).help("Give this help list"),
            flag("usage").help("Give a short usage message"),
            Arg::new("version")
                .short('V')
                .long("version")
                .action(ArgAction::SetTrue)
                .help("Print program version, with --verbose also the build"),
        ])
}

/// The options of the command line.
fn options() -> impl Iterator<Item = OptionId> {
    let all = OptionId::ALL.iter().copied();
    all.filter(|option| option.is_option())
}

/// The `clap` ID of an option: its long name, except for the positional arguments.
fn id(option: OptionId) -> &'static str {
    match option {
        OptionId::Positional => "positional",
        _ => option.long(),
    }
}

/// The option of a `clap` ID.
pub(crate) fn option_of(arg: &Arg) -> Option<OptionId> {
    options().find(|option| arg.get_id() == id(*option))
}

/// Parses the command line (including the program name in `args[0]`) with the option set of
/// `platform`.
///
/// # Errors
/// [`ArgsError`] for syntax errors, invalid values (FR-CLI-10, Q-96) and
/// [`ArgsError::Validation`].
pub fn parse<I, T>(args: I, platform: Platform) -> Result<Parsed, ArgsError>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let matches = match program_command(platform).try_get_matches_from(args) {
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
    let verbose = is_given(&matches, OptionId::Verbose);
    // after parsing, so that -v counts after -V too (FR-EXT-19); the help comes first
    if is_given(&matches, OptionId::Version) {
        return Ok(Parsed::Version { verbose });
    }
    let mut lists = LISTS.into_iter();
    if let Some((option, listed)) = lists.find(|(option, _)| is_given(&matches, *option)) {
        return list(&matches, platform, option, listed);
    }
    if is_given(&matches, OptionId::Usage) {
        return Ok(Parsed::Usage);
    }
    to_arguments(&matches, platform).map(|args| Parsed::Run(Box::new(args)))
}

/// The list of `option`, one of [`LISTS`].
fn list(
    matches: &ArgMatches,
    platform: Platform,
    option: OptionId,
    listed: Listed,
) -> Result<Parsed, ArgsError> {
    let verbose = is_given(matches, OptionId::Verbose);
    // V58 (FR-CLI-12, FR-EXT-19)
    pt_print_core::check_quiet_and_verbose(is_given(matches, OptionId::Quiet), verbose)
        .map_err(ArgsError::Validation)?;
    // V25: hidden on the other platforms, but parsed to name it
    if !platform.supports(option) {
        return Err(ArgsError::Validation(ValidationError::NotSupported(option)));
    }
    match listed {
        Listed::Printers(printers) => Ok(Parsed::ListPrinters { printers, verbose }),
        Listed::Symbols => search(matches, option).map(Parsed::ListSymbols),
        Listed::Fonts => {
            let words = matches.get_many::<String>(id(option)).unwrap_or_default();
            let words: Vec<&str> = words.map(String::as_str).collect();
            let query = FontQuery::parse(&words).map_err(ArgsError::Validation)?;
            search(matches, option).map(|list| Parsed::ListFonts(list, query))
        }
    }
}

/// The words of `list` and its picture. Other options are ignored, `-t` and `-s` too
/// without `--preview` (FR-EXT-15, Q-231 (8)).
fn search(matches: &ArgMatches, list: OptionId) -> Result<List, ArgsError> {
    let values = |option: OptionId| -> Vec<&str> {
        let values = matches.get_many::<String>(id(option)).unwrap_or_default();
        values.map(String::as_str).collect()
    };
    let words = values(list).join(" ").trim().to_owned();
    let [force, verbose, quiet] = [OptionId::Force, OptionId::Verbose, OptionId::Quiet]
        .map(|option| is_given(matches, option));
    if !is_given(matches, OptionId::Preview) {
        return Ok(List {
            words,
            force,
            verbose,
            quiet,
            picture: None,
        });
    }
    let sample = if list == OptionId::ListFonts {
        pt_print_core::font_sample(
            &values(OptionId::Text),
            is_given(matches, OptionId::Newline),
        )
    } else {
        pt_print_core::check_symbol_picture(&words, force).map(|()| None)
    };
    let size = values(OptionId::FontSize).pop().map(str::to_owned);
    Ok(List {
        picture: Some(Picture {
            sample: sample.map_err(ArgsError::Validation)?,
            size: size.map(font_size).transpose()?.unwrap_or_default(),
        }),
        words,
        force,
        verbose,
        quiet,
    })
}

/// The usage line for `--usage`.
pub fn usage(platform: Platform) -> String {
    format!("{}\n", command_for(platform).render_usage())
}

fn is_given(matches: &ArgMatches, option: OptionId) -> bool {
    matches.value_source(id(option)) == Some(clap::parser::ValueSource::CommandLine)
}

/// The last value of an option.
fn string(matches: &ArgMatches, option: OptionId) -> Option<String> {
    matches.get_one::<String>(id(option)).cloned()
}

/// The last value of an option as `read` understands it, `None` for an invalid one; the error names
/// the value as given (FR-CLI-10).
fn read<T>(
    matches: &ArgMatches,
    option: OptionId,
    read: impl FnOnce(&str) -> Option<T>,
) -> Result<Option<T>, ArgsError> {
    string(matches, option)
        .map(|value| read(&value).ok_or(ArgsError::InvalidValue { option, value }))
        .transpose()
}

/// [`read`] for an option with the word `auto`, also abbreviated (Q-187).
fn read_or_auto<T>(
    matches: &ArgMatches,
    option: OptionId,
    other: impl FnOnce(&str) -> Option<T>,
) -> Result<Option<Auto<T>>, ArgsError> {
    read(matches, option, |text| match full_word(option, text) {
        AUTO => Some(Auto::Auto),
        _ => other(text).map(Auto::Fixed),
    })
}

/// `--usb-serial`: not empty (FR-EXT-02); `auto` has no abbreviations (Q-207).
fn usb_serial(matches: &ArgMatches) -> Result<Option<Auto<String>>, ArgsError> {
    read(matches, OptionId::UsbSerial, |text| match text {
        "" => None,
        AUTO => Some(Auto::Auto),
        serial => Some(Auto::Fixed(serial.to_owned())),
    })
}

/// Last command-line index of an argument (for "last one wins" between switch pairs).
fn last_index(matches: &ArgMatches, option: OptionId) -> Option<usize> {
    if !is_given(matches, option) {
        return None;
    }
    matches.indices_of(id(option)).and_then(Iterator::max)
}

/// `-m` vs. `--no-markdown` and the other switches: the later one wins (FR-CFG-03).
fn switches(matches: &ArgMatches) -> Switches {
    let given = |switch: &Switch| {
        let on = switch.option();
        let off = on.switched_off()?;
        match (last_index(matches, on), last_index(matches, off)) {
            (None, None) => None,
            (on, off) => Some((*switch, on > off)),
        }
    };
    Switch::ALL.iter().filter_map(given).collect()
}

/// The number of `text` if it consists of digits only, without a sign, and lies in `range`
/// (FR-CLI-10, Q-96).
fn number<T: FromStr + PartialOrd>(text: &str, range: &RangeInclusive<T>) -> Option<T> {
    let digits = text.bytes().all(|byte| byte.is_ascii_digit());
    let number = digits.then(|| text.parse().ok()).flatten();
    number.filter(|number| range.contains(number))
}

/// A number from 1 to `max` (FR-CLI-10).
fn positive(matches: &ArgMatches, option: OptionId, max: u32) -> Result<Option<u32>, ArgsError> {
    read(matches, option, |text| number(text, &(1..=max)))
}

/// `--font-size` of the pictures of a list.
fn font_size(value: String) -> Result<FontSize, ArgsError> {
    let option = OptionId::FontSize;
    pt_print_core::font_size(full_word(option, &value))
        .ok_or(ArgsError::InvalidValue { option, value })
}

/// `--qr-ecc`: `low`, `medium`, `quartile` or `high` in any case, also abbreviated (FR-QR-01).
fn qr_ecc(matches: &ArgMatches) -> Result<Option<QrEcc>, ArgsError> {
    let option = OptionId::QrEcc;
    read(matches, option, |text| {
        QrEcc::parse(full_word(option, &text.to_ascii_lowercase()))
    })
}

/// `-N`: a channel ≥ 1 or `auto` (FR-BT-01, FR-BT-03).
fn bt_channel(matches: &ArgMatches) -> Result<Option<BtChannel>, ArgsError> {
    let channel = |text: &str| number(text, &(1..=u32::MAX));
    let channel = read_or_auto(matches, OptionId::BtChannel, channel)?;
    Ok(channel.map(|channel| channel.fixed().map_or(BtChannel::Auto, BtChannel::Fixed)))
}

/// `--cut-every`: 0–99, `none` = 0 (FR-OUT-05).
fn cut_every(matches: &ArgMatches) -> Result<Option<u32>, ArgsError> {
    let option = OptionId::CutEvery;
    read(matches, option, |text| match full_word(option, text) {
        NONE => Some(0),
        _ => number(text, &(0..=MAX_CUT_EVERY)),
    })
}

/// `--text-threshold`: 1–100 (FR-TXT-06) or `auto`.
fn text_threshold(matches: &ArgMatches) -> Result<Option<Auto<u8>>, ArgsError> {
    read_or_auto(matches, OptionId::TextThreshold, |text| {
        number(text, &(1..=MAX_TEXT_THRESHOLD))
    })
}

/// `--timeout`: seconds, `none` = 0 (no limit), or `auto` (FR-CLI-02).
fn timeout(matches: &ArgMatches) -> Result<Option<Auto<u32>>, ArgsError> {
    let option = OptionId::Timeout;
    read_or_auto(matches, option, |text| match full_word(option, text) {
        NONE => Some(0),
        _ => number(text, &(0..=u32::MAX)),
    })
}

/// `--measure-extra`: at most 100 characters, no line break (Q-141).
fn measure_extra(matches: &ArgMatches) -> Result<Option<String>, ArgsError> {
    read(matches, OptionId::MeasureExtra, |text| {
        measure_extra_valid(text).then(|| text.to_owned())
    })
}

/// `--sequence <from>:<to>[:<step>]` (FR-EXT-08).
fn sequence(matches: &ArgMatches) -> Result<Option<Sequence>, ArgsError> {
    read(matches, OptionId::Sequence, Sequence::parse)
}

/// `--tape-width <mm>`, `--require-tape <mm>`: a tape of the table (FR-OUT-02, FR-EXT-10, Q-190).
fn tape_width(
    matches: &ArgMatches,
    option: OptionId,
) -> Result<Option<&'static TapeInfo>, ArgsError> {
    string(matches, option)
        .map(|value| tape_of_width(&value).ok_or(ArgsError::InvalidTapeWidth { option, value }))
        .transpose()
}

/// `--margin <length>` or `--feed <px>` (= `--margin <px>px`, Q-107), the later one wins.
fn margin(matches: &ArgMatches) -> Result<Option<Auto<Ends>>, ArgsError> {
    let margin = read_or_auto(matches, OptionId::Margin, Ends::parse)?;
    // `--feed` keeps one value (Q-142)
    let feed = read(matches, OptionId::Feed, |text| {
        number(text, &(0..=u32::MAX))
    })?;
    let feed = feed.map(|px| Auto::Fixed(Ends::both(Length::Px(px))));
    Ok(
        if last_index(matches, OptionId::Feed) > last_index(matches, OptionId::Margin) {
            feed
        } else {
            margin
        },
    )
}

/// The fixed words an option takes besides numbers and lengths (FR-CLI-10, Q-187).
pub(crate) fn words(option: OptionId) -> &'static [&'static str] {
    match option {
        OptionId::Align => Align::WORDS,
        OptionId::VAlign => VAlign::WORDS,
        OptionId::LineDistribution => LineDistribution::WORDS,
        OptionId::Ligatures => Ligatures::WORDS,
        OptionId::Direction => Direction::WORDS,
        OptionId::VBox => VBox::WORDS,
        OptionId::Frame => FrameStyle::WORDS,
        OptionId::Overlay => Overlay::WORDS,
        OptionId::Dither => Dither::WORDS,
        OptionId::QrEcc => QrEcc::WORDS,
        OptionId::FontSize
        | OptionId::TextThreshold
        | OptionId::Margin
        | OptionId::BtAddress
        | OptionId::BtChannel
        | OptionId::LineSpacing
        | OptionId::LineGap
        | OptionId::ColumnGap => &[AUTO],
        OptionId::Timeout => &[AUTO, NONE],
        OptionId::CutEvery
        | OptionId::MaxLen
        | OptionId::FixedLen
        | OptionId::MaxFontSize
        | OptionId::CableDiameter
        | OptionId::DrawViewBox => &[NONE],
        _ => &[],
    }
}

/// `value`, or the word of `option` it abbreviates if there is only one (FR-CLI-10, Q-187). An
/// ambiguous abbreviation stays as it is and is an invalid value (Q-188 (2)).
fn full_word(option: OptionId, value: &str) -> &str {
    let words = words(option);
    if value.is_empty() || words.contains(&value) {
        return value;
    }
    let mut found = words.iter().filter(|word| word.starts_with(value));
    match (found.next(), found.next()) {
        (Some(word), None) => word,
        _ => value,
    }
}

/// An order-dependent option (FR-CLI-03): unknown or out-of-range values are invalid.
fn order_setting(option: OptionId, value: String) -> Result<Setting, ArgsError> {
    setting(option, full_word(option, &value)).ok_or(ArgsError::InvalidValue { option, value })
}

/// A length in mm or px (Q-94); the range is a rule of the core (V21, V27, V35).
fn length(option: OptionId, value: String) -> Result<Length, ArgsError> {
    Length::parse(&value).ok_or(ArgsError::InvalidValue { option, value })
}

/// The value of `--overlay` (FR-OUT-10).
fn overlay(value: String) -> Result<Overlay, ArgsError> {
    Overlay::parse(full_word(OptionId::Overlay, &value)).ok_or(ArgsError::InvalidValue {
        option: OptionId::Overlay,
        value,
    })
}

/// Stands for `--below` without a value, as no argument can contain it; `--below=` is an error.
const NO_VALUE: &str = "\0";

/// The value of `--below` (FR-OUT-11).
fn row_height(value: String) -> Result<Option<RowHeight>, ArgsError> {
    if value == NO_VALUE {
        return Ok(None);
    }
    let height = RowHeight::parse(&value).map(Some);
    height.ok_or(ArgsError::InvalidValue {
        option: OptionId::Below,
        value,
    })
}

/// The endings of Markdown files as positional arguments (FR-CLI-01, Q-178).
const MARKDOWN_ENDINGS: [&str; 7] = ["md", "markdown", "mdown", "mdwn", "mkd", "mkdn", "mkdown"];

/// A positional argument (FR-CLI-01): stdin for `-`; by its ending (any case) an image like `-I`
/// (Q-44, Q-73) or a text file like `--text-file` (Q-178); otherwise text like `-t`. Only the
/// ending counts; a missing file is an error.
fn positional(builder: &mut JobListBuilder, argument: String) {
    if argument == "-" {
        return builder.text_file(argument, TextFileKind::Detect);
    }
    let ending = argument
        .rsplit_once('.')
        .map(|(_, ending)| ending.to_ascii_lowercase());
    match ending.as_deref() {
        Some("png") => builder.image(argument, true),
        Some("txt") => builder.text_file(argument, TextFileKind::Text),
        Some(ending) if MARKDOWN_ENDINGS.contains(&ending) => {
            builder.text_file(argument, TextFileKind::Markdown);
        }
        _ => builder.text(&argument),
    }
}

/// The options whose position counts, with index and value, in command-line order (FR-CLI-03). A
/// switch has an empty value.
fn in_order(matches: &ArgMatches) -> Vec<(usize, OptionId, String)> {
    let mut found = Vec::new();
    for option in options().filter(|option| option.scope() != Scope::Global) {
        let indices = matches.indices_of(id(option)).into_iter().flatten();
        let values = matches.get_many::<String>(id(option)).into_iter().flatten();
        found.extend(
            indices
                .zip(values)
                .map(|(index, value)| (index, option, value.clone())),
        );
    }
    found.sort_by_key(|(index, ..)| *index);
    found
}

/// The values of the command line for the keys of the configuration file (`--show-config`,
/// FR-EXT-19), in command-line order: a key's own option, its `--no-…` switch, the transport of
/// `-U`, `-B` and `-L`, and `--feed` for `margin`. A setting that applies from its position on
/// counts only before the first content.
fn config_given(matches: &ArgMatches, platform: Platform) -> Vec<(OptionId, GivenValue)> {
    let command = command_for(platform);
    let first_content = in_order(matches)
        .iter()
        .find(|(_, option, _)| option.scope() == Scope::Content && *option != OptionId::Cut)
        .map_or(usize::MAX, |(index, ..)| *index);
    let mut found: Vec<(usize, OptionId, GivenValue)> = Vec::new();
    for arg in command.get_arguments() {
        let Some(option) = option_of(arg).filter(|option| is_given(matches, *option)) else {
            continue;
        };
        let limit = match option.scope() {
            Scope::Setting => first_content,
            Scope::Content | Scope::Global => usize::MAX,
        };
        // an order-dependent switch has empty values, see `order_switch`
        let switch = !arg.get_action().takes_values() || arg.get_num_args() == Some(0.into());
        let texts: Vec<Option<&str>> = if switch {
            vec![None; matches.indices_of(id(option)).map_or(0, Iterator::count)]
        } else {
            let values = matches.get_many::<String>(id(option)).into_iter();
            values.flatten().map(|text| Some(text.as_str())).collect()
        };
        let indices = matches.indices_of(id(option)).into_iter().flatten();
        for (index, text) in indices.zip(texts).filter(|(index, _)| *index < limit) {
            let values = key_values(option, text).into_iter().flatten();
            found.extend(values.map(|(key, value)| (index, key, value)));
        }
    }
    found.sort_by_key(|(index, ..)| *index);
    found
        .into_iter()
        .map(|(_, key, value)| (key, value))
        .collect()
}

/// The keys of the configuration file that an option stands for, with their values; `text`: its
/// value, `None` for a switch.
fn key_values(option: OptionId, text: Option<&str>) -> [Option<(OptionId, GivenValue)>; 2] {
    let transport = transport(option).map(|kind| {
        let name = GivenValue::Text(kind.name().to_owned());
        (OptionId::Transport, name)
    });
    let on = option.switched_on();
    let own = if option == OptionId::Feed {
        let length = format!("{}px", text.unwrap_or_default());
        Some((OptionId::Margin, GivenValue::Text(length)))
    } else if !on.is_key() {
        None
    } else if on != option {
        Some((on, GivenValue::Switch(false)))
    } else {
        let value = text.map_or(GivenValue::Switch(true), |text| {
            GivenValue::Text(full_word(option, text).to_owned())
        });
        Some((option, value))
    };
    [own, transport]
}

/// The transport that an option selects (FR-CLI-07).
fn transport(option: OptionId) -> Option<TransportKind> {
    match option {
        OptionId::Usb => Some(TransportKind::Usb),
        OptionId::BtAddress | OptionId::BtPort => Some(TransportKind::Bluetooth),
        OptionId::Lp => Some(TransportKind::Lp),
        _ => None,
    }
}

/// The transports in command-line order (V7).
fn transports(matches: &ArgMatches) -> Vec<TransportKind> {
    let mut found: Vec<(usize, TransportKind)> = Vec::new();
    for option in options().filter(|option| is_given(matches, *option)) {
        if let (Some(kind), Some(indices)) = (transport(option), matches.indices_of(id(option))) {
            found.extend(indices.map(|index| (index, kind)));
        }
    }
    found.sort_by_key(|(index, _)| *index);
    found.into_iter().map(|(_, kind)| kind).collect()
}

/// The content and its settings in command-line order (FR-CLI-03).
fn job_list(matches: &ArgMatches) -> Result<JobListBuilder, ArgsError> {
    let mut builder = JobListBuilder::new();
    for (_, option, value) in in_order(matches) {
        match option {
            OptionId::Text => builder.text(&value),
            OptionId::Positional => positional(&mut builder, value),
            OptionId::TextFile => builder.text_file(value, TextFileKind::Text),
            OptionId::Newline => builder.newline(&value),
            OptionId::Image => builder.image(value, false),
            OptionId::ImageScaled => builder.image(value, true),
            OptionId::Cutmark => builder.cutmark(),
            OptionId::Pad => builder.pad(length(option, value)?),
            OptionId::VLine => builder.vline(length(option, value)?),
            OptionId::QrCode => builder.qrcode(&value),
            OptionId::DrawSvgPath => builder.svg_path(&value),
            OptionId::Overlay => builder.overlay(overlay(value)?),
            OptionId::Below => builder.below(row_height(value)?),
            OptionId::Cut => builder.cut(),
            option => builder.setting(order_setting(option, value)?),
        }
    }
    Ok(builder)
}

/// The options that the configuration file has too.
fn global_options(matches: &ArgMatches) -> Result<GlobalOptions, ArgsError> {
    Ok(GlobalOptions {
        switches: switches(matches),
        measure_extra: measure_extra(matches)?,
        text_threshold: text_threshold(matches)?,
        copies: positive(matches, OptionId::Copies, u32::MAX)?,
        timeout: timeout(matches)?,
        qr_ecc: qr_ecc(matches)?,
        cut_every: cut_every(matches)?,
        margin: margin(matches)?,
        bt_address: matches
            .get_many::<String>(id(OptionId::BtAddress))
            .and_then(Iterator::last)
            .map(|value| full_word(OptionId::BtAddress, value).to_owned()),
        bt_channel: bt_channel(matches)?,
        bt_port: matches
            .get_many::<String>(id(OptionId::BtPort))
            .and_then(Iterator::last)
            .cloned(),
        model: string(matches, OptionId::Model),
        usb_serial: usb_serial(matches)?,
        lp_dpi: positive(matches, OptionId::LpDpi, MAX_LP_DPI)?,
        lp_width_px: positive(matches, OptionId::LpWidthPx, MAX_LP_WIDTH_PX)?,
        lp_options: string(matches, OptionId::LpOptions),
    })
}

fn to_arguments(matches: &ArgMatches, platform: Platform) -> Result<Arguments, ArgsError> {
    let builder = job_list(matches)?;
    let show_config = is_given(matches, OptionId::ShowConfig);
    Ok(Arguments {
        given: options()
            .filter(|option| is_given(matches, *option))
            .map(|option| match option {
                OptionId::Feed => OptionId::Margin,
                _ => option,
            })
            .collect(),
        global: global_options(matches)?,
        // set by the caller, who knows stdin
        stdin_is_terminal: false,
        write_png: string(matches, OptionId::WritePng).map(Into::into),
        force_tape_width: positive(matches, OptionId::ForceTapeWidth, MAX_FORCED_WIDTH_PX)?,
        tape_width: tape_width(matches, OptionId::TapeWidth)?,
        require_tape: tape_width(matches, OptionId::RequireTape)?,
        sequence: sequence(matches)?,
        data: string(matches, OptionId::Data).map(|path| DataFile {
            path: path.into(),
            table: None,
        }),
        setting_inside_block: builder.setting_inside_block(),
        entries: builder.build(),
        verbose: is_given(matches, OptionId::Verbose),
        cut: is_given(matches, OptionId::Cut),
        info: is_given(matches, OptionId::Info),
        force: is_given(matches, OptionId::Force),
        transports: transports(matches),
        config_file: string(matches, OptionId::Config).map(Into::into),
        no_config: is_given(matches, OptionId::NoConfig),
        show_config,
        config_given: if show_config {
            config_given(matches, platform)
        } else {
            Vec::new()
        },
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

    /// The names in messages (V7, V25, …) are the long options that the user can type; the table
    /// of the options and the command line have the same ones.
    #[test]
    fn v25_option_names_in_messages_match_the_command_line() {
        for platform in Platform::ALL {
            let command = command_for(platform);
            let mut known: Vec<_> = options().collect();
            for arg in command.get_arguments() {
                let option = option_of(arg).unwrap_or_else(|| {
                    panic!("--{} is missing in the options of options.rs", arg.get_id())
                });
                known.retain(|known| *known != option);
                match option {
                    OptionId::Positional => assert_eq!(arg.get_long(), None),
                    _ => assert_eq!(arg.get_long(), Some(option.long())),
                }
            }
            assert_eq!(known, [], "not on the command line");
        }
    }

    /// FR-CLI-03: every setting of the table is read, none falls through to "no setting".
    #[test]
    fn fr_cli_03_every_setting_is_read() {
        let values = [
            "1", "0 0 1 1", "90", "auto", "left", "center", "around", "all", "ink", "square",
            "pairs",
        ];
        for option in options().filter(|option| option.scope() == Scope::Setting) {
            let given = |value: &&str| {
                let args = [
                    "pt-print".to_owned(),
                    format!("--{}={value}", option.long()),
                ];
                parse(args, Platform::Linux).is_ok()
            };
            let args = ["pt-print".to_owned(), format!("--{}", option.long())];
            let switch = parse(args, Platform::Linux).is_ok();
            assert!(switch || values.iter().any(given), "--{}", option.long());
        }
    }

    #[test]
    fn fr_plt_05_hidden_options_and_epilog() {
        let help = |platform| command_for(platform).render_help().to_string();
        let linux = help(Platform::Linux);
        assert!(linux.contains("--bt-address") && !linux.contains("--bt-port"));
        assert!(linux.contains("~/.config/pt-print/config.toml"));
        let windows = help(Platform::Windows);
        assert!(windows.contains("--bt-port") && !windows.contains("--bt-channel"));
        assert!(!windows.contains("--lp") && windows.contains("PowerShell"));
        assert!(windows.contains("%APPDATA%\\pt-print\\config.toml"));
        let macos = help(Platform::MacOs);
        assert!(macos.contains("--lp-options") && !macos.contains("--bt-address"));
        assert!(macos.contains("~/Library/Application Support/pt-print/config.toml"));
        assert!(linux.starts_with(ABOUT) && windows.starts_with(ABOUT));
    }

    fn run(args: &[&str], platform: Platform) -> Arguments {
        match parse(
            std::iter::once("pt-print").chain(args.iter().copied()),
            platform,
        ) {
            Ok(Parsed::Run(arguments)) => *arguments,
            other => panic!("{args:?}: {other:?}"),
        }
    }

    #[test]
    fn q_124_short_options() {
        let args = run(&["-8AH", "x"], Platform::Linux);
        assert_eq!(args.global.switches.given(Switch::Chain), Some(true));
        assert_eq!(args.global.switches.given(Switch::AutoCut), Some(true));
        assert_eq!(
            args.global.switches.given(Switch::HighResolution),
            Some(true)
        );
    }

    #[test]
    fn q_208_short_option_of_the_font_size() {
        let sizes = |args: &[&str]| -> Vec<FontSize> {
            let jobs = run(args, Platform::Linux).jobs();
            jobs.into_iter()
                .filter_map(|job| match job {
                    pt_print_core::Job::Setting(Setting::Font(
                        pt_print_core::FontSetting::Size(size),
                    )) => Some(size),
                    _ => None,
                })
                .collect()
        };
        let points = |value| vec![FontSize::parse(value).unwrap()];
        assert_eq!(sizes(&["-s", "8.5", "x"]), points("8.5"));
        assert_eq!(sizes(&["-s8.5", "x"]), points("8.5"));
        assert_eq!(sizes(&["-ms", "12", "x"]), points("12"));
        for automatic in ["auto", "0"] {
            assert_eq!(sizes(&["-s", automatic, "x"]), [FontSize::AUTOMATIC]);
        }
        // a setting like -a (Q-212): both count
        assert_eq!(
            sizes(&["--font-size", "8", "-s", "9", "x"]),
            [points("8"), points("9")].concat()
        );
    }

    #[test]
    fn q_182_abbreviated_names_of_the_lengths() {
        for (new, old) in [
            ("--max-length", ["--max-len", "--max-le"]),
            ("--fixed-length", ["--fixed-len", "--fixed-le"]),
        ] {
            let expected = run(&[new, "60", "x"], Platform::Linux);
            for option in old {
                let args = run(&[option, "60", "x"], Platform::Linux);
                assert_eq!(args.jobs(), expected.jobs(), "{option}");
                assert_eq!(args.given, expected.given, "{option}");
            }
        }
    }

    #[test]
    fn q_124_aliases() {
        let args = run(&["--precut", "x"], Platform::Linux);
        assert_eq!(args.global.switches.given(Switch::AutoCut), Some(true));
        assert!(args.given.contains(&OptionId::AutoCut));
        let args = run(&["--auto-cut", "--no-auto-cut", "x"], Platform::Linux);
        assert_eq!(args.global.switches.given(Switch::AutoCut), Some(false));
        // --no-auto-cut has no alias (Q-124).
        assert!(matches!(
            parse(["pt-print", "--no-precut", "x"], Platform::Linux),
            Err(ArgsError::Syntax(_))
        ));
        for option in ["--list-connected", "--list-connected-usb"] {
            assert!(matches!(
                parse(["pt-print", option], Platform::Linux),
                Ok(Parsed::ListPrinters {
                    printers: Printers::ConnectedUsb,
                    verbose: false
                })
            ));
        }
        // No alias for the old name (Q-124).
        assert!(matches!(
            parse(
                ["pt-print", "--bluetooth-address", "EC:79:49:00:11:22"],
                Platform::Linux
            ),
            Err(ArgsError::Syntax(_))
        ));
    }

    /// FR-CLI-01, Q-209: every switch with a short option `-x` and a `--no-…` has `--no-x`.
    #[test]
    fn q_209_no_with_the_short_option() {
        for platform in Platform::ALL {
            let command = command_for(platform);
            let mut found = Vec::new();
            for arg in command.get_arguments() {
                let (Some(short), Some(long)) = (arg.get_short(), arg.get_long()) else {
                    continue;
                };
                let negative = format!("no-{long}");
                let Some(negative) = command
                    .get_arguments()
                    .find(|other| other.get_long() == Some(negative.as_str()))
                else {
                    continue;
                };
                let alias = format!("no-{short}");
                let aliases = negative.get_all_aliases().unwrap_or_default();
                assert!(aliases.contains(&alias.as_str()), "--{alias}");
                found.push(short);
            }
            found.sort_unstable();
            assert_eq!(found, ['8', 'A', 'F', 'H', 'M', 'P', 'W', 'm', 'q', 'r']);
        }
    }

    #[test]
    fn q_209_no_with_the_short_option_switches_off() {
        let args = run(
            &["--no-8", "--no-A", "--no-H", "--no-P", "--no-q", "x"],
            Platform::Linux,
        );
        assert_eq!(args.global.switches.given(Switch::Chain), Some(false));
        assert_eq!(args.global.switches.given(Switch::AutoCut), Some(false));
        assert_eq!(
            args.global.switches.given(Switch::HighResolution),
            Some(false)
        );
        assert_eq!(args.global.switches.given(Switch::Preview), Some(false));
        assert_eq!(args.global.switches.given(Switch::Quiet), Some(false));
        // Case matters: -m is --markdown, -M is --middlemark.
        let args = run(&["--no-m", "x"], Platform::Linux);
        assert_eq!(
            (
                args.global.switches.given(Switch::Markdown),
                args.global.switches.given(Switch::Middlemark)
            ),
            (Some(false), None)
        );
        let args = run(&["--no-M", "x"], Platform::Linux);
        assert_eq!(
            (
                args.global.switches.given(Switch::Markdown),
                args.global.switches.given(Switch::Middlemark)
            ),
            (None, Some(false))
        );
        // Order-dependent switches count at their position like the long form.
        for (short, option) in [
            ("--no-W", OptionId::NoWrap),
            ("--no-r", OptionId::NoRotate),
            ("--no-F", OptionId::NoFlag),
        ] {
            let args = run(&[short, "x"], Platform::Linux);
            assert!(args.given.contains(&option), "{short}");
        }
        // No short option, no such form; -C has no --no-cut.
        assert!(matches!(
            parse(["pt-print", "--no-C", "x"], Platform::Linux),
            Err(ArgsError::Syntax(_))
        ));
    }

    #[test]
    fn q_124_short_b_per_platform() {
        let args = run(&["-B", "EC:79:49:00:11:22", "x"], Platform::Linux);
        assert_eq!(args.global.bt_address.as_deref(), Some("EC:79:49:00:11:22"));
        assert_eq!(args.global.bt_port, None);
        for platform in [Platform::Windows, Platform::MacOs] {
            let args = run(&["-B", "COM5", "x"], platform);
            assert_eq!(args.global.bt_port.as_deref(), Some("COM5"));
            assert_eq!(args.global.bt_address, None);
            assert_eq!(args.transports, [TransportKind::Bluetooth]);
        }
    }
}
