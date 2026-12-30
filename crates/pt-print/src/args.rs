// SPDX-License-Identifier: GPL-3.0-only
//! Command line syntax (FR-CLI-01…11): `clap` definition and mapping to [`Arguments`].
//!
//! Only syntax lives here (unknown options, missing values, number formats). Every rule about
//! combinations and values is in `pt-print-core` (NFR-12).

use std::ffi::OsString;

use clap::{Arg, ArgAction, ArgMatches, Command};
use pt_print_core::{
    Align, Angle, Arguments, BtChannel, DataFile, Direction, Dither, Ends, FontQuery, FontSetting,
    FontSize, FrameStyle, GivenValue, JobListBuilder, Length, Ligatures, LineDistribution,
    LineSpacing, MAX_CUT_EVERY, MAX_IMAGE_THRESHOLD, MAX_TEXT_THRESHOLD, OptionId, Overlay,
    Platform, QrEcc, Sequence, SymbolFonts, TapeInfo, TextFileKind, TransportKind, VAlign, VBox,
    ValidationError, VerticalSetting, ViewBox, cable_diameter_in_range, column_gap_in_range,
    draw_stroke_in_range, line_gap_in_range, max_len_in_range, measure_extra_valid, tape_of_width,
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
    /// `--help`, `--version`: text for stdout.
    Text(String),
    /// `--usage`.
    Usage,
    /// `--version`, with `--verbose` the build (FR-CLI-05, FR-EXT-19).
    Version {
        /// `--verbose`.
        verbose: bool,
    },
    /// `--list-supported`, with `--verbose` one line per model (FR-INF-02, FR-EXT-19).
    ListSupported {
        /// `--verbose`.
        verbose: bool,
    },
    /// `--list-symbols` (FR-INF-03).
    ListSymbols(List),
    /// `--list-connected-usb`, with `--verbose` the USB ID and the access (FR-EXT-02, FR-EXT-19).
    ListConnected {
        /// `--verbose`.
        verbose: bool,
    },
    /// `--list-fonts` (FR-EXT-13).
    ListFonts(List, FontQuery),
    /// `--list-ports` (Windows, macOS; FR-PLT-02, Q-90).
    ListPorts {
        /// `-v`: the details of every port (FR-EXT-19).
        verbose: bool,
    },
    /// `--list-bluetooth` (Linux; FR-EXT-14).
    /// `--list-bluetooth`, with `--verbose` the state of every printer (FR-EXT-14, FR-EXT-19).
    ListBluetooth {
        /// `--verbose`.
        verbose: bool,
    },
    /// Normal run.
    Run(Box<Arguments>),
}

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
        option: &'static str,
        /// The value as given.
        value: String,
    },
    /// Not a width of `--tape-width` or `--require-tape` (FR-OUT-02, Q-191 (7), exit 1).
    InvalidTapeWidth {
        /// The option.
        option: &'static str,
        /// The value as given.
        value: String,
    },
    /// A rule found while building the job list (V6).
    Validation(ValidationError),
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

/// An order-dependent switch without a value, like `--cutmark`: one index per occurrence
/// (FR-CLI-03).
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
        let hidden = OPTION_IDS
            .iter()
            .any(|(id, option)| arg.get_id() == *id && !platform.supports(*option));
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
        if arg.get_id() == "feed" {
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
            appended(value("text", "text", "text").short('t')).help(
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
            appended(value("text-file", "text-file", "file")).help(
                "Print the text of a UTF-8 file, line by line, like --text; \\n stays as it is; - \
                 reads it from stdin",
            ),
            appended(value("newline", "newline", "text").short('n')).help(
                "Add text in a new line. \\n and \\u are replaced as in --text",
            ),
            appended(value("image", "image", "file").short('i'))
                .help("Print the given png image (converted to black/white); - reads it from stdin"),
            appended(value("image-scaled", "image-scaled", "file").short('I')).help(
                "Print the given png image (converted to black/white), scaled down if higher \
                 than the tape width; - reads it from stdin",
            ),
            appended(value("image-threshold", "image-threshold", "percent")).help(
                "Luminance in percent below which a dot of an image is black, 1-100 (default 50); \
                 larger is darker",
            ),
            // The value only with `=`, so that `--dither photo.png` keeps the image (FR-EXT-11).
            appended(value("dither", "dither", "pattern"))
                .num_args(0..=1)
                .require_equals(true)
                .default_missing_value("pairs")
                .help(
                    "Print the gray tones of images as a pattern of dots, e.g. for photos; with \
                     --high-resolution of pairs of dots: pairs (default), or of every dot: fine, \
                     sharper, but dark tones become black",
                ),
            order_switch("no-dither", "Switch off --dither"),
            appended(value("qrcode", "qrcode", "text").short('Q'))
                .help("Print <text> as a QR code across the tape"),
            appended(value("pad", "pad", "length").short('p')).help(
                "Add blank tape: mm (default, e.g. 5 or 2.5), cm or px (e.g. 30px); 0.1-100 mm or \
                 1-1000 px",
            ),
            // The value only with `=`, so that `--vline 5` keeps the text `5` (FR-MRK-04).
            appended(value("vline", "vline", "length"))
                .num_args(0..=1)
                .require_equals(true)
                .default_missing_value("1px")
                .help(
                    "Print a vertical line over the width of the tape, 1 px thick or <length>: \
                     mm (default), cm or px, 0.1-100 mm or 1-1000 px; repeat it for a thicker line",
                ),
            appended(value("draw-svg-path", "draw-svg-path", "data")).help(
                "Draw SVG path data, the attribute d of an SVG path, e.g. 'M0 0L9 9H30', as high as \
                 the tape or as --draw-viewbox says",
            ),
            appended(value("draw-viewbox", "draw-viewbox", "min-x min-y width height")).help(
                "Area of the drawings in the coordinates of their path, scaled to the \
                 height of the tape, as viewBox in SVG, e.g. '0 0 32 24'; none: the bounding box \
                 of the path (default)",
            ),
            appended(value("draw-stroke", "draw-stroke", "length")).help(
                "Thickness of the lines of the drawings on the tape: mm (default), cm or \
                 px, 0.1-10 mm or 1-100 px (default 2px)",
            ),
            order_switch(
                "draw-fill",
                "Fill the drawings instead of drawing their lines, e.g. for icons",
            ),
            order_switch("no-draw-fill", "Switch off --draw-fill"),
            // The value only with `=`, so that `--overlay Cellar` keeps the text (FR-OUT-10).
            appended(value("overlay", "overlay", "color"))
                .num_args(0..=1)
                .require_equals(true)
                .default_missing_value("black")
                .help(
                    "Draw the next text, image or other content on top of the previous one \
                     instead of after it, both centered: black (default), or white to cut it out",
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
            // Append without value, like --cutmark: one index per occurrence (Q-92).
            Arg::new("cut")
                .short('C')
                .long("cut")
                .action(ArgAction::Append)
                .num_args(0)
                .default_missing_value("")
                .help(
                    "Cut the tape here; without anything to print: cut immediately; between texts \
                     and other content only with --multi-label",
                ),
            flag("multi-label", "multi-label").help(
                "Print several labels, cut between them with --cut; settings such as --align or \
                 --frame then apply from their position on instead of to the whole label",
            ),
        ])
        .next_help_heading(TEXT_FORMAT)
        .args([
            flag("markdown", "markdown").short('m').help(
                "Interpret texts as Markdown: **bold**, *italic*, ++underline++, \
                 ~~strikethrough~~, `code`, --- (rule between lines), ![alt](file.png)",
            ),
            flag("latex", "latex").help(
                "Set LaTeX formulas between $ in texts, also with --markdown, e.g. \
                 '$R_1 = 10\\,\\mathrm{k}\\Omega$' (single quotes); \\$ is the character $",
            ),
            appended(value("font", "font", "file>|<name"))
                .help("Use font <file> or <name>[:<style>...]; auto = the built-in Roboto (default), also with styles, e.g. auto:bold"),
            appended(value("code-font", "code-font", "name"))
                .help("Font for inline code with --markdown; auto = the built-in Roboto Mono (default)"),
            appended(value("symbol-fonts", "symbol-fonts", "fonts")).help(
                "Fonts for characters the font lacks, separated by commas and searched in this \
                 order, e.g. 'Segoe UI Emoji,auto'; auto = the built-in ones (default)",
            ),
            appended(value("font-size", "font-size", "size"))
                .short('s')
                .alias("fontsize")
                .help("Font size in pt, e.g. 8.5; auto (default) or 0: as large as the tape allows"),
            appended(value("min-font-size", "min-font-size", "pt"))
                .help("Smallest automatic font size of the texts (default 4)"),
            appended(value("max-font-size", "max-font-size", "pt")).help(
                "Largest automatic font size of the texts (0.01-144); none: no limit",
            ),
            // removed in M11.5 (V29): accepted only to name --vmargin
            value("font-margin", "font-margin", "size")
                .alias("fontmargin")
                .hide(true),
            value("text-threshold", "text-threshold", "percent").help(
                "Coverage in percent from which a dot of text is black, 1-100 or auto (default: \
                 44, 36 with --high-resolution); smaller is heavier",
            ),
            appended(value("ligatures", "ligatures", "standard|all")).help(
                "Ligatures of the texts: standard (those of the font such as fi, default), \
                 all (also its optional ones, e.g. ff and st in Roboto)",
            ),
            appended(value("direction", "direction", "auto|ltr|rtl")).help(
                "Base direction of the lines of the texts, for mixed text from right to left: \
                 auto (from the first letter, default), ltr, rtl",
            ),
        ])
        .next_help_heading(TEXT_LAYOUT)
        .args([
            appended(value("align", "align", "left|center|right").short('a')).help(
                "Align the lines of the texts (default: left, right for text from right to left)",
            ),
            appended(value("valign", "valign", "center|top|bottom")).help(
                "top/bottom: set the lines of the texts as a compact block at that edge, \
                 before --line-distribution; center (default): as --line-distribution says",
            ),
            appended(value(
                "line-distribution",
                "line-distribution",
                "around|evenly|between|stack",
            ))
            .help(
                "Distribute the free space across the tape for the texts: around \
                 (margins half a gap, default), evenly (margins as gaps), between (no margins), \
                 stack (lines at the font's line spacing)",
            ),
            appended(value("line-spacing", "line-spacing", "factor")).help(
                "Baseline distance of the texts as a factor of the font's line spacing \
                 (0.5-5, e.g. 1.2); auto: not set",
            ),
            appended(value("line-gap", "line-gap", "length")).help(
                "Added to the baseline distance of the texts: mm (default, e.g. 1.5), cm or \
                 px (e.g. 4px); 0-20 mm or 0-300 px; auto: not set",
            ),
            // Append without value, like --cutmark: one index per occurrence (FR-CLI-03).
            Arg::new("tight-lines")
                .long("tight-lines")
                .action(ArgAction::Append)
                .num_args(0)
                .default_missing_value("")
                .help(
                    "Set the lines of the texts closer: descenders may reach down to \
                     the capitals of the next line, larger automatic font size",
                ),
            Arg::new("no-tight-lines")
                .long("no-tight-lines")
                .action(ArgAction::Append)
                .num_args(0)
                .default_missing_value("")
                .help("Switch off --tight-lines"),
            appended(value("vbox", "vbox", "ink|measure|font|cap")).help(
                "Line box of the texts for font size and position: ink (default), \
                 measure (measuring text), font (ascender to descender), cap (capitals, \
                 descenders outside)",
            ),
            appended(value("measure-extra", "measure-extra", "characters")).help(
                "Characters added to the measuring text of --vbox measure for all texts, e.g. ÄÖÜ (at most 100)",
            ),
            appended(value("max-length", "max-length", "length")).help(
                "Maximum length of the texts, the font gets smaller: mm (default), cm or \
                 px, e.g. 60 or 300px; 1-1000 mm; none: no limit",
            ),
            appended(value("fixed-length", "fixed-length", "length")).help(
                "Fixed length of the texts, padded by -a, the font gets smaller: mm \
                 (default), cm or px, e.g. 60 or 300px; 1-1000 mm; none: off",
            ),
            // Append without value, like --cutmark: one index per occurrence (FR-CLI-03).
            Arg::new("wrap")
                .short('W')
                .long("wrap")
                .action(ArgAction::Append)
                .num_args(0)
                .default_missing_value("")
                .help(
                    "Wrap the lines of the texts into --max-length or --fixed-length, as \
                     large as possible",
                ),
            Arg::new("no-wrap")
                .long("no-wrap")
                .alias("no-W")
                .action(ArgAction::Append)
                .num_args(0)
                .default_missing_value("")
                .help("Switch off --wrap"),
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
            appended(value("angle", "angle", "90|180|270|-90"))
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
            appended(value("column-gap", "column-gap", "length")).help(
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
            appended(value("cable-diameter", "cable-diameter", "length")).help(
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
            value("margin", "margin", "length").help(
                "Margin before and after the label: mm (default, e.g. 2.5), cm or px (e.g. 20px), one \
                 value or <before>:<after>; 2-127 mm or 14-900 px (28-1800 px with \
                 --high-resolution); auto: the default of the printer (default); with --write-png \
                 white columns in the image",
            ),
            value("feed", "feed", "px")
                .help("Margin before and after the label in px, like --margin <px>px"),
            appended(value("vmargin", "vmargin", "length")).help(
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
            appended(value("frame", "frame", "style"))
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
            appended(value("frame-stroke", "frame-stroke", "length")).help(
                "Thickness of the lines of the frames, of the thin line if they differ: mm (default), cm or px, 0.1-10 mm or \
                 1-100 px (default 2px)",
            ),
            flag("mirror", "mirror").help(
                "Mirror the label along the tape, e.g. for clear tape read through a window",
            ),
            flag("full-width", "full-width").help(
                "Use the whole width of the tape up to its edges, beyond the print area of the \
                 printer manual",
            ),
            flag("middlemark", "middlemark").short('M').help(
                "Print a 1mm mark at the top and bottom edge, in the middle of the finished label",
            ),
            value("qr-ecc", "qr-ecc", "low|medium|quartile|high")
                .help("Error correction of QR codes: low, medium (default), quartile or high"),
            flag("force", "force").short('f').help(
                "Print with a warning instead of failing if an image or text does not fit (it is \
                 clipped), --vmargin has no effect or a QR code is hard to scan",
            ),
        ])
        .next_help_heading(PRINTING)
        .args([
            value("copies", "copies", "number").help("Sets the number of identical prints"),
            value("sequence", "sequence", "from:to[:step]").help(
                "Print one label for each number, which replaces {n} in texts, QR codes and image \
                 paths, e.g. 1:24, 01:24 (two digits) or 24:1; {{ and }} print braces",
            ),
            value("data", "data", "file").help(
                "Print one label for each row of a table with tab-separated values (- for stdin); \
                 its first line names the columns, whose values replace {name} as with --sequence",
            ),
            value("require-tape", "require-tape", "mm").help(
                "Print only if a tape of this width in mm is in the printer, otherwise stop with \
                 an error: 3.5, 6, 9, 12, 18, 21, 24 or 36",
            ),
            flag("auto-cut", "auto-cut").short('A').alias("precut").help(
                "Add a cut before the label (useful in chain mode for cuts with minimal waste)",
            ),
            flag("chain", "chain")
                .short('8')
                .help("Skip final feed of label and any automatic cut"),
            value("cut-every", "cut-every", "n").help(
                "With --copies, cut after every <n> labels (0-99, default 1; none or 0: only at \
                 the end)",
            ),
            flag("halfcut", "halfcut").help(
                "Cut only the tape, not its backing, between labels (printers with a half cutter)",
            ),
            flag("compensate-cut", "compensate-cut").help(
                "With automatic cutting, send the raster line twice that the printer loses when \
                 it stops to cut (PT-P710BT)",
            ),
            flag("high-resolution", "high-resolution")
                .short('H')
                .alias("hires")
                .help(
                "Print with twice the resolution along the tape (printers that support it); the \
                 label keeps its length",
            ),
        ])
        .next_help_heading(OUTPUT)
        .args([
            value("write-png", "write-png", "file")
                .short('w')
                .alias("writepng")
                .help("Instead of printing, write output to png <file>"),
            value("tape-width", "tape-width", "mm").help(
                "Tape width in mm, use together with --write-png or --preview without a printer \
                 connected: 3.5, 6, 9, 12, 18, 21, 24 or 36 (36 needs --model)",
            ),
            value("force-tape-width", "force-tape-width", "px").help(
                "Set tape width in pixels, use together with --write-png or --preview without a \
                 printer connected",
            ),
            flag("preview", "preview").short('P').help(
                "Show the image and ask before printing or writing; with --tape-width or \
                 --force-tape-width and without --write-png only show it",
            ),
        ])
        .next_help_heading(CONNECTION)
        .args([
            flag("usb", "usb").short('U').help("Print via USB (default)"),
            value("usb-serial", "usb-serial", "serial|auto")
                .alias("serial")
                .help("Use the USB printer with this serial number (see --list-connected-usb), or auto (default) for the first one found"),
            appended(bluetooth_short(
                value("bt-address", "bt-address", "MAC|auto"),
                platform == Platform::Linux,
            ))
            .help(
                "Print via Bluetooth (RFCOMM) to the paired printer <MAC> (see --list-bluetooth), or \
                 auto for the only paired one",
            ),
            value("bt-channel", "bt-channel", "n|auto")
                .short('N')
                .help("RFCOMM channel, or auto (default) to search channels 1-30"),
            appended(bluetooth_short(
                value("bt-port", "bt-port", "port"),
                platform != Platform::Linux,
            ))
            .help(match platform {
                Platform::MacOs => {
                    "Print via Bluetooth to the paired printer on serial port <port> \
                     (e.g. /dev/cu.PT-P710BT)"
                }
                _ => "Print via Bluetooth to the paired printer on serial port <port> (e.g. COM5)",
            }),
            value("model", "model", "name")
                .help("Printer model for Bluetooth and --tape-width (default PT-P710BT, see --list-supported)"),
            value("timeout", "timeout", "seconds")
                .help(
                "Timeout waiting for the printer status; auto (default): 1, or a minimum known for the \
                 printer; none or 0: no limit",
            ),
            flag("compress", "compress").help(
                "Send the raster lines compressed (PT-P710BT, PT-P750W); fewer bytes, e.g. for \
                 Bluetooth",
            ),
            flag("lp", "lp").short('L').help("Print via lp to a CUPS printer"),
            value("lp-dpi", "lp-dpi", "dpi").help("Render resolution for --lp (default 203)"),
            value("lp-width-px", "lp-width-px", "px")
                .help("Tape width in pixels for --lp (default 203)"),
            value("lp-options", "lp-options", "options")
                .help("Additional arguments for lp (split like a shell)"),
        ])
        .next_help_heading(CONFIG)
        .args([
            value("config", "config", "file").help("Read this configuration file"),
            flag("no-config", "no-config").help("Do not read a configuration file"),
            flag("show-config", "show-config").help(
                "Show the effective configuration as TOML with where each value comes from, \
                 with --verbose also the defaults; prints nothing",
            ),
            flag("no-multi-label", "no-multi-label")
                .help("Switch off multi-label from the configuration"),
            flag("no-markdown", "no-markdown")
                .alias("no-m")
                .help("Switch off markdown from the configuration"),
            flag("no-latex", "no-latex").help("Switch off latex from the configuration"),
            flag("no-mirror", "no-mirror").help("Switch off mirror from the configuration"),
            flag("no-full-width", "no-full-width")
                .help("Switch off full-width from the configuration"),
            flag("no-middlemark", "no-middlemark")
                .alias("no-M")
                .help("Switch off middlemark from the configuration"),
            flag("no-auto-cut", "no-auto-cut")
                .alias("no-A")
                .help("Switch off auto-cut from the configuration"),
            flag("no-chain", "no-chain")
                .alias("no-8")
                .help("Switch off chain from the configuration"),
            flag("no-halfcut", "no-halfcut").help("Switch off halfcut from the configuration"),
            flag("no-compensate-cut", "no-compensate-cut")
                .help("Switch off compensate-cut from the configuration"),
            flag("no-high-resolution", "no-high-resolution")
                .alias("no-H")
                .help("Switch off high-resolution from the configuration"),
            flag("no-preview", "no-preview")
                .alias("no-P")
                .help("Switch off preview from the configuration"),
            flag("no-compress", "no-compress").help("Switch off compress from the configuration"),
            flag("no-quiet", "no-quiet")
                .alias("no-q")
                .help("Switch off quiet from the configuration"),
            flag("no-debug", "no-debug").help("Switch off debug from the configuration"),
        ])
        .next_help_heading(INFORMATION)
        .args([
            flag("info", "info").help("Show info about detected tape"),
            flag("list-supported", "list-supported").help("Show printers supported by this version, with --verbose their properties"),
            // Nothing is printed, so all words after it belong to it (Q-221).
            value("list-symbols", "list-symbols", "word")
                .num_args(0..)
                .allow_hyphen_values(false)
                .help(
                    "Find built-in symbols by English words, e.g. battery, or list the group \
                     <word>; without <word>: show the groups, with --force all symbols; with \
                     --verbose also the search words, with --preview also as a picture",
                ),
            // as `--list-symbols` (Q-229)
            value("list-fonts", "list-fonts", "word")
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
            flag("list-connected-usb", "list-connected-usb")
                .alias("list-connected")
                .help("Show the connected USB printers and their serial numbers, with --verbose also USB ID and access"),
            flag("list-bluetooth", "list-bluetooth")
                .help("Show the paired Bluetooth printers and their addresses (for -B), with --verbose also their state"),
            flag("list-ports", "list-ports")
                .help(
                    "Show the serial ports, e.g. of paired Bluetooth printers (for --bt-port), with \
                     --verbose also their USB device or Bluetooth address",
                ),
            flag("quiet", "quiet")
                .short('q')
                .help("Print nothing but errors and the requested output"),
            flag("verbose", "verbose")
                .short('v')
                .help(
                    "Show more: the properties of --list-supported, the search words of \
                     --list-symbols, the files of --list-fonts, USB ID and access with \
                     --list-connected-usb, the state of paired Bluetooth printers, the details of serial ports, the build with --version, all keys with --show-config, \
                     a line per label of a series or copies",
                ),
            flag("debug", "debug").help("Enable debug output"),
            Arg::new("help").short('h').long("help").action(ArgAction::Help).help("Give this help list"),
            flag("usage", "usage").help("Give a short usage message"),
            Arg::new("version")
                .short('V')
                .long("version")
                .action(ArgAction::SetTrue)
                .help("Print program version, with --verbose also the build"),
        ])
}

/// Mapping of `clap` IDs to [`OptionId`] for the "given" set.
const OPTION_IDS: &[(&str, OptionId)] = &[
    ("debug", OptionId::Debug),
    ("no-debug", OptionId::NoDebug),
    ("quiet", OptionId::Quiet),
    ("no-quiet", OptionId::NoQuiet),
    ("force", OptionId::Force),
    ("font", OptionId::Font),
    ("code-font", OptionId::CodeFont),
    ("symbol-fonts", OptionId::SymbolFonts),
    ("font-size", OptionId::FontSize),
    ("font-margin", OptionId::FontMargin),
    ("text-threshold", OptionId::TextThreshold),
    ("write-png", OptionId::WritePng),
    ("force-tape-width", OptionId::ForceTapeWidth),
    ("tape-width", OptionId::TapeWidth),
    ("require-tape", OptionId::RequireTape),
    ("copies", OptionId::Copies),
    ("sequence", OptionId::Sequence),
    ("data", OptionId::Data),
    ("timeout", OptionId::Timeout),
    ("text", OptionId::Text),
    ("positional", OptionId::Positional),
    ("text-file", OptionId::TextFile),
    ("newline", OptionId::Newline),
    ("image", OptionId::Image),
    ("image-scaled", OptionId::ImageScaled),
    ("cutmark", OptionId::Cutmark),
    ("pad", OptionId::Pad),
    ("vline", OptionId::VLine),
    ("overlay", OptionId::Overlay),
    ("qrcode", OptionId::QrCode),
    ("draw-svg-path", OptionId::DrawSvgPath),
    ("draw-viewbox", OptionId::DrawViewBox),
    ("draw-stroke", OptionId::DrawStroke),
    ("image-threshold", OptionId::ImageThreshold),
    ("dither", OptionId::Dither),
    ("no-dither", OptionId::NoDither),
    ("draw-fill", OptionId::DrawFill),
    ("no-draw-fill", OptionId::NoDrawFill),
    ("qr-ecc", OptionId::QrEcc),
    ("markdown", OptionId::Markdown),
    ("no-markdown", OptionId::NoMarkdown),
    ("latex", OptionId::Latex),
    ("no-latex", OptionId::NoLatex),
    ("middlemark", OptionId::Middlemark),
    ("no-middlemark", OptionId::NoMiddlemark),
    ("cut", OptionId::Cut),
    ("chain", OptionId::Chain),
    ("no-chain", OptionId::NoChain),
    ("auto-cut", OptionId::AutoCut),
    ("no-auto-cut", OptionId::NoAutoCut),
    ("margin", OptionId::Margin),
    // `--feed` is `--margin <n>px` (Q-107).
    ("feed", OptionId::Margin),
    ("cut-every", OptionId::CutEvery),
    ("multi-label", OptionId::MultiLabel),
    ("no-multi-label", OptionId::NoMultiLabel),
    ("mirror", OptionId::Mirror),
    ("no-mirror", OptionId::NoMirror),
    ("high-resolution", OptionId::HighResolution),
    ("no-high-resolution", OptionId::NoHighResolution),
    ("compress", OptionId::Compress),
    ("no-compress", OptionId::NoCompress),
    ("halfcut", OptionId::Halfcut),
    ("no-halfcut", OptionId::NoHalfcut),
    ("full-width", OptionId::FullWidth),
    ("no-full-width", OptionId::NoFullWidth),
    ("compensate-cut", OptionId::CompensateCut),
    ("no-compensate-cut", OptionId::NoCompensateCut),
    ("align", OptionId::Align),
    ("valign", OptionId::VAlign),
    ("line-distribution", OptionId::LineDistribution),
    ("line-spacing", OptionId::LineSpacing),
    ("line-gap", OptionId::LineGap),
    ("ligatures", OptionId::Ligatures),
    ("direction", OptionId::Direction),
    ("vbox", OptionId::VBox),
    ("tight-lines", OptionId::TightLines),
    ("no-tight-lines", OptionId::NoTightLines),
    ("max-length", OptionId::MaxLen),
    ("max-font-size", OptionId::MaxFontSize),
    ("min-font-size", OptionId::MinFontSize),
    ("fixed-length", OptionId::FixedLen),
    ("wrap", OptionId::Wrap),
    ("no-wrap", OptionId::NoWrap),
    ("rotate", OptionId::Rotate),
    ("no-rotate", OptionId::NoRotate),
    ("rotate-repeat", OptionId::RotateRepeat),
    ("no-rotate-repeat", OptionId::NoRotateRepeat),
    ("angle", OptionId::Angle),
    ("flag", OptionId::Flag),
    ("no-flag", OptionId::NoFlag),
    ("fold-marks", OptionId::FoldMarks),
    ("no-fold-marks", OptionId::NoFoldMarks),
    ("cable-diameter", OptionId::CableDiameter),
    ("vmargin", OptionId::VMargin),
    ("invert", OptionId::Invert),
    ("no-invert", OptionId::NoInvert),
    ("frame", OptionId::Frame),
    ("no-frame", OptionId::NoFrame),
    ("frame-stroke", OptionId::FrameStroke),
    ("vertical", OptionId::Vertical),
    ("no-vertical", OptionId::NoVertical),
    ("column-gap", OptionId::ColumnGap),
    ("measure-extra", OptionId::MeasureExtra),
    ("info", OptionId::Info),
    ("usb", OptionId::Usb),
    ("bt-address", OptionId::BtAddress),
    ("bt-channel", OptionId::BtChannel),
    ("bt-port", OptionId::BtPort),
    ("model", OptionId::Model),
    ("usb-serial", OptionId::UsbSerial),
    ("lp", OptionId::Lp),
    ("lp-dpi", OptionId::LpDpi),
    ("lp-width-px", OptionId::LpWidthPx),
    ("lp-options", OptionId::LpOptions),
    ("preview", OptionId::Preview),
    ("no-preview", OptionId::NoPreview),
    ("config", OptionId::Config),
    ("no-config", OptionId::NoConfig),
    ("list-ports", OptionId::ListPorts),
    ("list-bluetooth", OptionId::ListBluetooth),
];

/// Parses the command line (including the program name in `args[0]`) with the option set of
/// `platform`.
///
/// # Errors
/// [`ArgsError`] for syntax errors, invalid values (FR-CLI-10, Q-96) and V6, V26.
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
    // after parsing, so that -v counts after -V too (FR-EXT-19); the help comes first
    if matches.get_flag("version") {
        return Ok(Parsed::Version {
            verbose: matches.get_flag("verbose"),
        });
    }
    let lists = [
        "list-supported",
        "list-symbols",
        "list-fonts",
        "list-connected-usb",
        "list-bluetooth",
        "list-ports",
    ];
    // V58 before the lists (FR-CLI-12, FR-EXT-19); the help and the version come first.
    if lists.iter().any(|id| is_given(&matches, id)) {
        pt_print_core::check_quiet_and_verbose(
            matches.get_flag("quiet"),
            matches.get_flag("verbose"),
        )
        .map_err(ArgsError::Validation)?;
    }
    if matches.get_flag("list-supported") {
        return Ok(Parsed::ListSupported {
            verbose: matches.get_flag("verbose"),
        });
    }
    if matches.contains_id("list-symbols") {
        return list(&matches, "list-symbols").map(Parsed::ListSymbols);
    }
    if matches.contains_id("list-fonts") {
        let words = matches.get_many::<String>("list-fonts");
        let words: Vec<&str> = words.unwrap_or_default().map(String::as_str).collect();
        let query = FontQuery::parse(&words).map_err(ArgsError::Validation)?;
        return list(&matches, "list-fonts").map(|list| Parsed::ListFonts(list, query));
    }
    if matches.get_flag("list-connected-usb") {
        return Ok(Parsed::ListConnected {
            verbose: matches.get_flag("verbose"),
        });
    }
    for (id, option, parsed) in [
        (
            "list-ports",
            OptionId::ListPorts,
            Parsed::ListPorts {
                verbose: matches.get_flag("verbose"),
            },
        ),
        (
            "list-bluetooth",
            OptionId::ListBluetooth,
            Parsed::ListBluetooth {
                verbose: matches.get_flag("verbose"),
            },
        ),
    ] {
        if matches.get_flag(id) {
            // V25: hidden on the other platforms, but parsed to name it.
            return if platform.supports(option) {
                Ok(parsed)
            } else {
                Err(ArgsError::Validation(ValidationError::NotSupported(option)))
            };
        }
    }
    if matches.get_flag("usage") {
        return Ok(Parsed::Usage);
    }
    to_arguments(&matches, platform).map(|args| Parsed::Run(Box::new(args)))
}

/// The words of the list `id` and its picture. Other options are ignored, `-t` and `-s` too
/// without `--preview` (FR-EXT-15, Q-231 (8)).
fn list(matches: &ArgMatches, id: &str) -> Result<List, ArgsError> {
    let values = |id: &str| -> Vec<&str> {
        let values = matches.get_many::<String>(id).unwrap_or_default();
        values.map(String::as_str).collect()
    };
    let words = values(id).join(" ").trim().to_owned();
    let [force, verbose, quiet] = ["force", "verbose", "quiet"].map(|id| matches.get_flag(id));
    if !matches.get_flag("preview") {
        return Ok(List {
            words,
            force,
            verbose,
            quiet,
            picture: None,
        });
    }
    let sample = if id == "list-fonts" {
        pt_print_core::font_sample(&values("text"), matches.contains_id("newline"))
    } else {
        pt_print_core::check_symbol_picture(&words, force).map(|()| None)
    };
    let size = values("font-size").pop().map(str::to_owned);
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

fn is_given(matches: &ArgMatches, id: &str) -> bool {
    matches.value_source(id) == Some(clap::parser::ValueSource::CommandLine)
}

fn string(matches: &ArgMatches, id: &str) -> Option<String> {
    matches.get_one::<String>(id).cloned()
}

/// `--usb-serial`: not empty (FR-EXT-02), `None` for `auto`, which has no abbreviations (Q-207).
fn usb_serial(matches: &ArgMatches) -> Result<Option<String>, ArgsError> {
    match string(matches, "usb-serial") {
        Some(value) if value.is_empty() => Err(ArgsError::InvalidValue {
            option: "usb-serial",
            value,
        }),
        Some(value) if value == AUTO => Ok(None),
        serial => Ok(serial),
    }
}

/// The last value of an option, completed if it abbreviates a word (Q-187).
fn word_given<'a>(matches: &'a ArgMatches, id: &str) -> Option<&'a str> {
    matches
        .get_one::<String>(id)
        .map(|value| full_word(id, value))
}

/// Last command-line index of an argument (for "last one wins" between switch pairs).
fn last_index(matches: &ArgMatches, id: &str) -> Option<usize> {
    if !is_given(matches, id) {
        return None;
    }
    matches.indices_of(id).and_then(Iterator::max)
}

/// `-m` vs. `--no-markdown` and friends: the later one wins (FR-CFG-03).
fn switch(matches: &ArgMatches, on: &str, off: &str) -> Option<bool> {
    match (last_index(matches, on), last_index(matches, off)) {
        (None, None) => None,
        (on, off) => Some(on > off),
    }
}

/// Strict integer `>= min`: digits only, no sign (FR-CLI-10, Q-96).
fn strict_number(
    matches: &ArgMatches,
    id: &'static str,
    min: u32,
) -> Result<Option<u32>, ArgsError> {
    let Some(text) = string(matches, id) else {
        return Ok(None);
    };
    match text.parse::<u32>() {
        Ok(value) if value >= min && !text.starts_with('+') => Ok(Some(value)),
        _ => Err(ArgsError::InvalidValue {
            option: id,
            value: text,
        }),
    }
}

/// Strict positive integer (FR-CLI-10).
fn strict_positive(matches: &ArgMatches, id: &'static str) -> Result<Option<u32>, ArgsError> {
    strict_number(matches, id, 1)
}

/// Strict integer `>= min` for the fields of [`Arguments`] (Q-96).
fn strict_at_least(
    matches: &ArgMatches,
    id: &'static str,
    min: u32,
) -> Result<Option<i64>, ArgsError> {
    Ok(strict_number(matches, id, min)?.map(i64::from))
}

/// `--font-size`: `auto` or 0 (automatic) or 0.01–144 with up to two decimal places (FR-CLI-02, Q-129).
fn font_size(value: String) -> Result<FontSize, ArgsError> {
    let size = if full_word("font-size", &value) == AUTO {
        Some(FontSize::AUTOMATIC)
    } else {
        FontSize::parse(&value)
    };
    size.ok_or(ArgsError::InvalidValue {
        option: "font-size",
        value,
    })
}

/// `--qr-ecc`: `low`, `medium`, `quartile` or `high` in any case, also abbreviated (FR-QR-01).
fn qr_ecc(matches: &ArgMatches) -> Result<Option<QrEcc>, ArgsError> {
    string(matches, "qr-ecc")
        .map(|text| {
            QrEcc::parse(full_word("qr-ecc", &text.to_ascii_lowercase())).ok_or(
                ArgsError::InvalidValue {
                    option: "qr-ecc",
                    value: text,
                },
            )
        })
        .transpose()
}

/// `-N`: a channel ≥ 1 or `auto` (FR-BT-01, FR-BT-03).
fn bt_channel(matches: &ArgMatches) -> Result<Option<BtChannel>, ArgsError> {
    if word_given(matches, "bt-channel") == Some(AUTO) {
        return Ok(Some(BtChannel::Auto));
    }
    Ok(strict_positive(matches, "bt-channel")?.map(BtChannel::Fixed))
}

/// `--cut-every`: 0–99, `none` = 0 (FR-OUT-05).
fn cut_every(matches: &ArgMatches) -> Result<Option<u32>, ArgsError> {
    if word_given(matches, "cut-every") == Some(NONE) {
        return Ok(Some(0));
    }
    match strict_number(matches, "cut-every", 0)? {
        Some(n) if n > MAX_CUT_EVERY => Err(ArgsError::InvalidValue {
            option: "cut-every",
            value: n.to_string(),
        }),
        n => Ok(n),
    }
}

/// `--text-threshold`: 1–100 (FR-TXT-06), `None` for `auto`; the message names the value as given.
fn text_threshold(matches: &ArgMatches) -> Result<Option<u8>, ArgsError> {
    if word_given(matches, "text-threshold") == Some(AUTO) {
        return Ok(None);
    }
    let invalid = || ArgsError::InvalidValue {
        option: "text-threshold",
        value: string(matches, "text-threshold").unwrap_or_default(),
    };
    match strict_number(matches, "text-threshold", 1)? {
        Some(n) => u8::try_from(n)
            .ok()
            .filter(|&n| n <= MAX_TEXT_THRESHOLD)
            .map(Some)
            .ok_or_else(invalid),
        None => Ok(None),
    }
}

/// `--timeout`: seconds, `none` = 0 (no limit), `None` for `auto` (FR-CLI-02).
fn timeout(matches: &ArgMatches) -> Result<Option<i64>, ArgsError> {
    match word_given(matches, "timeout") {
        Some(AUTO) => Ok(None),
        Some(NONE) => Ok(Some(0)),
        _ => strict_at_least(matches, "timeout", 0),
    }
}

/// `--measure-extra`: at most 100 characters, no line break (Q-141).
fn measure_extra(matches: &ArgMatches) -> Result<Option<String>, ArgsError> {
    match string(matches, "measure-extra") {
        Some(value) if !measure_extra_valid(&value) => Err(ArgsError::InvalidValue {
            option: "measure-extra",
            value,
        }),
        value => Ok(value),
    }
}

/// `--sequence <from>:<to>[:<step>]` (FR-EXT-08).
fn sequence(matches: &ArgMatches) -> Result<Option<Sequence>, ArgsError> {
    string(matches, "sequence")
        .map(|value| {
            Sequence::parse(&value).ok_or(ArgsError::InvalidValue {
                option: "sequence",
                value,
            })
        })
        .transpose()
}

/// `--tape-width <mm>`, `--require-tape <mm>`: a tape of the table (FR-OUT-02, FR-EXT-10, Q-190).
fn tape_width(
    matches: &ArgMatches,
    option: &'static str,
) -> Result<Option<&'static TapeInfo>, ArgsError> {
    string(matches, option)
        .map(|value| tape_of_width(&value).ok_or(ArgsError::InvalidTapeWidth { option, value }))
        .transpose()
}

/// `--margin <length>` or `--feed <px>` (= `--margin <px>px`, Q-107), the later one wins; `None`
/// also for `--margin auto`, which the core tells from a missing option (Q-187).
fn margin(matches: &ArgMatches) -> Result<Option<Ends>, ArgsError> {
    let margin = string(matches, "margin")
        .filter(|value| full_word("margin", value) != AUTO)
        .map(|value| {
            Ends::parse(&value).ok_or(ArgsError::InvalidValue {
                option: "margin",
                value,
            })
        })
        .transpose()?;
    // `--feed` keeps one value (Q-142)
    let feed = strict_number(matches, "feed", 0)?.map(|px| Ends::both(Length::Px(px)));
    Ok(
        if last_index(matches, "feed") > last_index(matches, "margin") {
            feed
        } else {
            margin
        },
    )
}

/// Value with which the program chooses, as without the option (Q-187), e.g. of `--line-spacing` and
/// `--line-gap` (Q-138).
const AUTO: &str = "auto";

/// Value of `--max-length` and `--max-font-size` for no limit (Q-144 (1)), of `--draw-viewbox` for
/// the bounding box (Q-176 (2)).
const NONE: &str = "none";

/// The fixed words an option takes besides numbers and lengths (FR-CLI-10, Q-187).
pub(crate) fn words(option: &str) -> &'static [&'static str] {
    match option {
        "align" => &["left", "center", "right"],
        "valign" => &["center", "top", "bottom"],
        "line-distribution" => &["around", "evenly", "between", "stack"],
        "ligatures" => &["standard", "all"],
        "direction" => &[AUTO, "ltr", "rtl"],
        "vbox" => &["ink", "measure", "font", "cap"],
        "frame" => &[
            "square",
            "round",
            "double",
            "dashed",
            "lines",
            "thick-thin",
            "thin-thick",
            "thick-thin-round",
            "thin-thick-round",
        ],
        "overlay" => &["black", "white"],
        "dither" => &["pairs", "fine"],
        "qr-ecc" => &["low", "medium", "quartile", "high"],
        "font-size" | "text-threshold" | "margin" | "bt-address" | "bt-channel"
        | "line-spacing" | "line-gap" | "column-gap" => &[AUTO],
        "timeout" => &[AUTO, NONE],
        "cut-every" | "max-length" | "fixed-length" | "max-font-size" | "cable-diameter"
        | "draw-viewbox" => &[NONE],
        _ => &[],
    }
}

/// `value`, or the word of `option` it abbreviates if there is only one (FR-CLI-10, Q-187). An
/// ambiguous abbreviation stays as it is and is an invalid value (Q-188 (2)).
fn full_word<'a>(option: &str, value: &'a str) -> &'a str {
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

/// A limit of the automatic font size (FR-LAY-03): as `--font-size`, but not 0.
fn size_limit(value: &str) -> Option<FontSize> {
    FontSize::parse(value).filter(|size| !size.is_automatic())
}

/// A whole number from 1 to `max`: digits only (FR-CLI-10).
fn percent(value: &str, max: u8) -> Option<u8> {
    let digits = value.bytes().all(|byte| byte.is_ascii_digit());
    let number = digits.then(|| value.parse().ok()).flatten();
    number.filter(|number| (1..=max).contains(number))
}

/// An option of the vertical placement (FR-TXT-07): unknown or out-of-range values are invalid.
fn vertical_setting(option: &'static str, value: String) -> Result<VerticalSetting, ArgsError> {
    let word = full_word(option, &value);
    let setting = match option {
        "valign" => VAlign::parse(word).map(VerticalSetting::VAlign),
        "line-distribution" => LineDistribution::parse(word).map(VerticalSetting::Distribution),
        "ligatures" => Ligatures::parse(word).map(VerticalSetting::Ligatures),
        "direction" => Direction::parse(word).map(VerticalSetting::Direction),
        "vbox" => VBox::parse(word).map(VerticalSetting::VBox),
        "tight-lines" => Some(VerticalSetting::TightLines(true)),
        // M11.7: `none` is no limit (Q-144 (1))
        "max-length" if word == NONE => Some(VerticalSetting::MaxLen(None)),
        "max-font-size" if word == NONE => Some(VerticalSetting::MaxFontSize(None)),
        "fixed-length" if word == NONE => Some(VerticalSetting::FixedLen(None)),
        "wrap" => Some(VerticalSetting::Wrap(true)),
        "no-wrap" => Some(VerticalSetting::Wrap(false)),
        "rotate" => Some(VerticalSetting::Rotate(true)),
        "no-rotate" => Some(VerticalSetting::Rotate(false)),
        "rotate-repeat" => Some(VerticalSetting::RotateRepeat(true)),
        "no-rotate-repeat" => Some(VerticalSetting::RotateRepeat(false)),
        "angle" => Angle::parse(&value).map(VerticalSetting::Angle),
        "flag" => Some(VerticalSetting::Flag(true)),
        "no-flag" => Some(VerticalSetting::Flag(false)),
        "fold-marks" => Some(VerticalSetting::FoldMarks(true)),
        "no-fold-marks" => Some(VerticalSetting::FoldMarks(false)),
        "cable-diameter" if word == NONE => Some(VerticalSetting::CableDiameter(None)),
        "cable-diameter" => Length::parse(&value)
            .filter(|diameter| cable_diameter_in_range(*diameter))
            .map(|diameter| VerticalSetting::CableDiameter(Some(diameter))),
        "fixed-length" => Length::parse(&value)
            .filter(|length| max_len_in_range(*length))
            .map(|length| VerticalSetting::FixedLen(Some(length))),
        "max-length" => Length::parse(&value)
            .filter(|length| max_len_in_range(*length))
            .map(|length| VerticalSetting::MaxLen(Some(length))),
        "max-font-size" => size_limit(&value).map(|size| VerticalSetting::MaxFontSize(Some(size))),
        "min-font-size" => size_limit(&value).map(VerticalSetting::MinFontSize),
        "no-tight-lines" => Some(VerticalSetting::TightLines(false)),
        "invert" => Some(VerticalSetting::Invert(true)),
        "no-invert" => Some(VerticalSetting::Invert(false)),
        "frame" => FrameStyle::parse(word).map(|style| VerticalSetting::Frame(Some(style))),
        "no-frame" => Some(VerticalSetting::Frame(None)),
        // the range of --draw-stroke (Q-179 (4))
        "frame-stroke" => Length::parse(&value)
            .filter(|stroke| draw_stroke_in_range(*stroke))
            .map(VerticalSetting::FrameStroke),
        "vertical" => Some(VerticalSetting::Upright(true)),
        "no-vertical" => Some(VerticalSetting::Upright(false)),
        "column-gap" if word == AUTO => Some(VerticalSetting::ColumnGap(None)),
        "column-gap" => Length::parse(&value)
            .filter(|gap| column_gap_in_range(*gap))
            .map(|gap| VerticalSetting::ColumnGap(Some(gap))),
        "vmargin" => Ends::parse(&value).map(VerticalSetting::VMargin),
        "draw-viewbox" if word == NONE => Some(VerticalSetting::DrawViewBox(None)),
        "draw-viewbox" => {
            ViewBox::parse(&value).map(|area| VerticalSetting::DrawViewBox(Some(area)))
        }
        "draw-stroke" => Length::parse(&value)
            .filter(|stroke| draw_stroke_in_range(*stroke))
            .map(VerticalSetting::DrawStroke),
        "image-threshold" => {
            percent(&value, MAX_IMAGE_THRESHOLD).map(VerticalSetting::ImageThreshold)
        }
        "dither" => Dither::parse(word).map(VerticalSetting::Dither),
        "no-dither" => Some(VerticalSetting::Dither(Dither::Off)),
        "draw-fill" => Some(VerticalSetting::DrawFill(true)),
        "no-draw-fill" => Some(VerticalSetting::DrawFill(false)),
        // `auto`: not given (Q-138, Q-187)
        "line-spacing" if word == AUTO => Some(VerticalSetting::Spacing(None)),
        "line-gap" if word == AUTO => Some(VerticalSetting::Gap(None)),
        "line-spacing" => LineSpacing::parse(&value).map(|s| VerticalSetting::Spacing(Some(s))),
        _ => Length::parse(&value)
            .filter(|gap| line_gap_in_range(*gap))
            .map(|gap| VerticalSetting::Gap(Some(gap))),
    };
    setting.ok_or(ArgsError::InvalidValue { option, value })
}

/// A length in mm or px (Q-94); the range is a rule of the core (V21, V27, V35).
fn length(option: &'static str, value: String) -> Result<Length, ArgsError> {
    Length::parse(&value).ok_or(ArgsError::InvalidValue { option, value })
}

/// The value of `--overlay` (FR-OUT-10).
fn overlay(value: String) -> Result<Overlay, ArgsError> {
    Overlay::parse(full_word("overlay", &value)).ok_or(ArgsError::InvalidValue {
        option: "overlay",
        value,
    })
}

/// The endings of Markdown files as positional arguments (FR-CLI-01, Q-178).
const MARKDOWN_ENDINGS: [&str; 7] = ["md", "markdown", "mdown", "mdwn", "mkd", "mkdn", "mkdown"];

/// A positional argument (FR-CLI-01): stdin for `-`; by its ending (any case) an image like `-I`
/// (Q-44, Q-73) or a text file like `--text-file` (Q-178); otherwise text like `-t`. Only the
/// ending counts; a missing file is an error.
fn positional(argument: String) -> PrintCommand {
    if argument == "-" {
        return PrintCommand::TextFile(argument, TextFileKind::Detect);
    }
    let ending = argument
        .rsplit_once('.')
        .map(|(_, ending)| ending.to_ascii_lowercase());
    match ending.as_deref() {
        Some("png") => PrintCommand::Image(argument, true),
        Some("txt") => PrintCommand::TextFile(argument, TextFileKind::Text),
        Some(ending) if MARKDOWN_ENDINGS.contains(&ending) => {
            PrintCommand::TextFile(argument, TextFileKind::Markdown)
        }
        _ => PrintCommand::Text(argument),
    }
}

/// A print command with its position on the command line.
#[derive(Clone)]
enum PrintCommand {
    Text(String),
    TextFile(String, TextFileKind),
    Newline(String),
    Image(String, bool),
    Cutmark,
    Pad(String),
    VLine(String),
    QrCode(String),
    SvgPath(String),
    Overlay(String),
    Align(String),
    Font(String),
    CodeFont(String),
    SymbolFonts(String),
    FontSize(String),
    /// An option of FR-TXT-07: its id and value.
    Vertical(&'static str, String),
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
    values("text-file", &|path| {
        PrintCommand::TextFile(path, TextFileKind::Text)
    });
    values("newline", &PrintCommand::Newline);
    values("image", &|path| PrintCommand::Image(path, false));
    values("image-scaled", &|path| PrintCommand::Image(path, true));
    values("pad", &PrintCommand::Pad);
    values("vline", &PrintCommand::VLine);
    values("qrcode", &PrintCommand::QrCode);
    values("draw-svg-path", &PrintCommand::SvgPath);
    values("overlay", &PrintCommand::Overlay);
    values("align", &PrintCommand::Align);
    values("font", &PrintCommand::Font);
    values("code-font", &PrintCommand::CodeFont);
    values("symbol-fonts", &PrintCommand::SymbolFonts);
    values("font-size", &PrintCommand::FontSize);
    for id in [
        "valign",
        "line-distribution",
        "line-spacing",
        "line-gap",
        "ligatures",
        "direction",
        "vbox",
        "tight-lines",
        "no-tight-lines",
        "vmargin",
        "max-length",
        "max-font-size",
        "min-font-size",
        "fixed-length",
        "wrap",
        "no-wrap",
        "rotate",
        "no-rotate",
        "rotate-repeat",
        "no-rotate-repeat",
        "angle",
        "flag",
        "no-flag",
        "fold-marks",
        "no-fold-marks",
        "cable-diameter",
        "invert",
        "no-invert",
        "frame",
        "no-frame",
        "frame-stroke",
        "vertical",
        "no-vertical",
        "column-gap",
        "draw-viewbox",
        "draw-stroke",
        "image-threshold",
        "dither",
        "no-dither",
        "draw-fill",
        "no-draw-fill",
    ] {
        values(id, &|value| PrintCommand::Vertical(id, value));
    }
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

/// The options of FR-CLI-03 and FR-CLI-08 that apply from their position on; for
/// `--show-config` their value before the first print command counts (FR-EXT-19).
const ORDERED: &[&str] = &[
    "align",
    "font",
    "code-font",
    "symbol-fonts",
    "font-size",
    "valign",
    "line-distribution",
    "line-spacing",
    "line-gap",
    "ligatures",
    "direction",
    "vbox",
    "tight-lines",
    "vmargin",
    "max-length",
    "max-font-size",
    "min-font-size",
    "fixed-length",
    "wrap",
    "rotate",
    "rotate-repeat",
    "angle",
    "flag",
    "fold-marks",
    "cable-diameter",
    "invert",
    "frame",
    "vertical",
    "column-gap",
    "image-threshold",
    "dither",
];

/// The values of the command line for the keys of the configuration file (`--show-config`,
/// FR-EXT-19), in command-line order: a key's own option, its `--no-…` switch, the transport of
/// `-U`, `-B` and `-L`, and `--feed` for `margin`. An option of [`ORDERED`] counts only before the
/// first print command.
fn config_given(matches: &ArgMatches, platform: Platform) -> Vec<(String, GivenValue)> {
    let command = command_for(platform);
    let first_print = print_commands(matches)
        .iter()
        .filter(|(_, command)| {
            !matches!(
                command,
                PrintCommand::Align(_)
                    | PrintCommand::Font(_)
                    | PrintCommand::CodeFont(_)
                    | PrintCommand::SymbolFonts(_)
                    | PrintCommand::FontSize(_)
                    | PrintCommand::Vertical(..)
                    | PrintCommand::Cut
            )
        })
        .map(|(index, _)| *index)
        .min()
        .unwrap_or(usize::MAX);
    let mut found: Vec<(usize, String, GivenValue)> = Vec::new();
    let mut add = |key: &str, id: &str, value: &dyn Fn(Option<&str>) -> GivenValue| {
        // not every key has an option of this name on every platform
        let Some(arg) = command.get_arguments().find(|arg| arg.get_id() == id) else {
            return;
        };
        if !is_given(matches, id) {
            return;
        }
        let indices: Vec<usize> = matches.indices_of(id).map_or_default(Iterator::collect);
        let limit = if ORDERED.contains(&key) {
            first_print
        } else {
            usize::MAX
        };
        if arg.get_action().takes_values() {
            let values = matches.get_many::<String>(id).into_iter().flatten();
            for (index, text) in indices.iter().zip(values) {
                if *index < limit {
                    found.push((*index, key.to_owned(), value(Some(text))));
                }
            }
        } else {
            for index in indices.iter().filter(|index| **index < limit) {
                found.push((*index, key.to_owned(), value(None)));
            }
        }
    };
    for &(key, _) in pt_print_core::CONFIG_KEYS {
        add(key, key, &|text| match text {
            Some(text) => GivenValue::Text(full_word(key, text).to_owned()),
            None => GivenValue::Switch(true),
        });
        add(key, &format!("no-{key}"), &|_| GivenValue::Switch(false));
    }
    add("margin", "feed", &|text| {
        GivenValue::Text(format!("{}px", text.unwrap_or_default()))
    });
    for (id, transport) in [
        ("usb", "usb"),
        ("bt-address", "bluetooth"),
        ("bt-port", "bluetooth"),
        ("lp", "lp"),
    ] {
        add("transport", id, &|_| GivenValue::Text(transport.to_owned()));
    }
    found.sort_by_key(|(index, ..)| *index);
    found
        .into_iter()
        .map(|(_, key, value)| (key, value))
        .collect()
}

fn transports(matches: &ArgMatches) -> Vec<TransportKind> {
    let mut found: Vec<(usize, TransportKind)> = Vec::new();
    for (id, kind) in [
        ("usb", TransportKind::Usb),
        ("bt-address", TransportKind::Bluetooth),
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

/// The print commands in command-line order (FR-CLI-03).
fn job_list(matches: &ArgMatches) -> Result<JobListBuilder, ArgsError> {
    let mut builder = JobListBuilder::new();
    for (_, command) in print_commands(matches) {
        match command {
            PrintCommand::Text(text) => builder.text(&text),
            PrintCommand::TextFile(path, kind) => builder.text_file(path, kind),
            PrintCommand::Newline(text) => builder.newline(&text),
            PrintCommand::Image(path, scaled) => builder.image(path, scaled),
            PrintCommand::Cutmark => builder.cutmark(),
            PrintCommand::Pad(value) => builder.pad(length("pad", value)?),
            PrintCommand::VLine(value) => builder.vline(length("vline", value)?),
            PrintCommand::QrCode(content) => builder.qrcode(&content),
            PrintCommand::SvgPath(data) => builder.svg_path(&data),
            PrintCommand::Overlay(value) => builder.overlay(overlay(value)?),
            PrintCommand::Cut => builder.cut(),
            PrintCommand::Align(value) => {
                let align =
                    Align::parse(full_word("align", &value)).ok_or(ArgsError::InvalidValue {
                        option: "align",
                        value,
                    })?;
                builder.align(align);
            }
            PrintCommand::Font(font) => builder.font(FontSetting::Font(font)),
            PrintCommand::CodeFont(font) => builder.font(FontSetting::CodeFont(font)),
            PrintCommand::SymbolFonts(value) => {
                let fonts = SymbolFonts::parse(&value).ok_or(ArgsError::InvalidValue {
                    option: "symbol-fonts",
                    value,
                })?;
                builder.font(FontSetting::SymbolFonts(fonts));
            }
            PrintCommand::FontSize(value) => {
                builder.font(FontSetting::Size(font_size(value)?));
            }
            PrintCommand::Vertical(option, value) => {
                builder.vertical(vertical_setting(option, value)?);
            }
        }
    }
    Ok(builder)
}

fn to_arguments(matches: &ArgMatches, platform: Platform) -> Result<Arguments, ArgsError> {
    let builder = job_list(matches)?;
    Ok(Arguments {
        given: OPTION_IDS
            .iter()
            .filter(|(id, _)| is_given(matches, id))
            .map(|(_, option)| *option)
            .collect(),
        cuts: builder.cuts().to_vec(),
        text_files: builder.text_files().to_vec(),
        // set by the caller, who knows stdin
        stdin_is_terminal: false,
        measure_extra: measure_extra(matches)?,
        text_threshold: text_threshold(matches)?,
        write_png: string(matches, "write-png").map(Into::into),
        force_tape_width: strict_number(matches, "force-tape-width", 1)?,
        tape_width: tape_width(matches, "tape-width")?,
        require_tape: tape_width(matches, "require-tape")?,
        copies: strict_at_least(matches, "copies", 1)?,
        sequence: sequence(matches)?,
        data: string(matches, "data").map(|path| DataFile {
            path: path.into(),
            table: None,
        }),
        timeout: timeout(matches)?,
        markdown: switch(matches, "markdown", "no-markdown"),
        latex: switch(matches, "latex", "no-latex"),
        middlemark: switch(matches, "middlemark", "no-middlemark"),
        qr_ecc: qr_ecc(matches)?,
        chain: switch(matches, "chain", "no-chain"),
        auto_cut: switch(matches, "auto-cut", "no-auto-cut"),
        multi_label: switch(matches, "multi-label", "no-multi-label"),
        setting_inside_block: builder.setting_inside_block(),
        jobs: builder.build(),
        mirror: switch(matches, "mirror", "no-mirror"),
        cut_every: cut_every(matches)?,
        high_resolution: switch(matches, "high-resolution", "no-high-resolution"),
        compress: switch(matches, "compress", "no-compress"),
        halfcut: switch(matches, "halfcut", "no-halfcut"),
        full_width: switch(matches, "full-width", "no-full-width"),
        compensate_cut: switch(matches, "compensate-cut", "no-compensate-cut"),
        preview: switch(matches, "preview", "no-preview"),
        debug: switch(matches, "debug", "no-debug"),
        quiet: switch(matches, "quiet", "no-quiet"),
        verbose: is_given(matches, "verbose"),
        cut: is_given(matches, "cut"),
        info: is_given(matches, "info"),
        force: is_given(matches, "force"),
        margin: margin(matches)?,
        transports: transports(matches),
        bt_address: matches
            .get_many::<String>("bt-address")
            .and_then(Iterator::last)
            .map(|value| full_word("bt-address", value).to_owned()),
        bt_channel: bt_channel(matches)?,
        bt_port: matches
            .get_many::<String>("bt-port")
            .and_then(Iterator::last)
            .cloned(),
        model: string(matches, "model"),
        usb_serial: usb_serial(matches)?,
        lp_dpi: strict_positive(matches, "lp-dpi")?,
        lp_width_px: strict_positive(matches, "lp-width-px")?,
        lp_options: string(matches, "lp-options"),
        config_file: string(matches, "config").map(Into::into),
        no_config: is_given(matches, "no-config"),
        show_config: is_given(matches, "show-config"),
        config_given: config_given(matches, platform),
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

    /// The names in messages (V7, V25, …) are the long options that the user can type, and no new
    /// option is forgotten in [`OPTION_IDS`].
    #[test]
    fn v25_option_names_in_messages_match_the_command_line() {
        for platform in Platform::ALL {
            let command = command_for(platform);
            let mut without_id = Vec::new();
            for arg in command.get_arguments() {
                let id = arg.get_id().as_str();
                let Some((_, option)) = OPTION_IDS.iter().find(|(known, _)| *known == id) else {
                    without_id.push(id);
                    continue;
                };
                let expected = match id {
                    // positional arguments are named like `--text`, `--feed` is `--margin` (Q-107)
                    "positional" => Some("text"),
                    "feed" => Some("margin"),
                    _ => arg.get_long(),
                };
                assert_eq!(Some(option.long()), expected, "{id}: {option:?}");
            }
            // they only show something and take part in no rule
            without_id.sort_unstable();
            assert_eq!(
                without_id,
                [
                    "help",
                    "list-connected-usb",
                    "list-fonts",
                    "list-supported",
                    "list-symbols",
                    "show-config",
                    "usage",
                    "verbose",
                    "version"
                ]
            );
            for (id, option) in OPTION_IDS {
                assert!(
                    command.get_arguments().any(|arg| arg.get_id() == *id),
                    "{id} ({option:?}) is no option of the command line"
                );
            }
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
        assert_eq!(args.chain, Some(true));
        assert_eq!(args.auto_cut, Some(true));
        assert_eq!(args.high_resolution, Some(true));
    }

    #[test]
    fn q_208_short_option_of_the_font_size() {
        let sizes = |args: &[&str]| -> Vec<FontSize> {
            let jobs = run(args, Platform::Linux).jobs;
            jobs.into_iter()
                .filter_map(|job| match job {
                    pt_print_core::Job::Font(FontSetting::Size(size)) => Some(size),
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
                assert_eq!(args.jobs, expected.jobs, "{option}");
                assert_eq!(args.given, expected.given, "{option}");
            }
        }
    }

    #[test]
    fn q_124_aliases() {
        let args = run(&["--precut", "x"], Platform::Linux);
        assert_eq!(args.auto_cut, Some(true));
        assert!(args.given.contains(&OptionId::AutoCut));
        let args = run(&["--auto-cut", "--no-auto-cut", "x"], Platform::Linux);
        assert_eq!(args.auto_cut, Some(false));
        // --no-auto-cut has no alias (Q-124).
        assert!(matches!(
            parse(["pt-print", "--no-precut", "x"], Platform::Linux),
            Err(ArgsError::Syntax(_))
        ));
        for option in ["--list-connected", "--list-connected-usb"] {
            assert!(matches!(
                parse(["pt-print", option], Platform::Linux),
                Ok(Parsed::ListConnected { verbose: false })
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
        assert_eq!(args.chain, Some(false));
        assert_eq!(args.auto_cut, Some(false));
        assert_eq!(args.high_resolution, Some(false));
        assert_eq!(args.preview, Some(false));
        assert_eq!(args.quiet, Some(false));
        // Case matters: -m is --markdown, -M is --middlemark.
        let args = run(&["--no-m", "x"], Platform::Linux);
        assert_eq!((args.markdown, args.middlemark), (Some(false), None));
        let args = run(&["--no-M", "x"], Platform::Linux);
        assert_eq!((args.markdown, args.middlemark), (None, Some(false)));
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
        assert_eq!(args.bt_address.as_deref(), Some("EC:79:49:00:11:22"));
        assert_eq!(args.bt_port, None);
        for platform in [Platform::Windows, Platform::MacOs] {
            let args = run(&["-B", "COM5", "x"], platform);
            assert_eq!(args.bt_port.as_deref(), Some("COM5"));
            assert_eq!(args.bt_address, None);
            assert_eq!(args.transports, [TransportKind::Bluetooth]);
        }
    }
}
