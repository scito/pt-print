// SPDX-License-Identifier: GPL-3.0-only
//! Rules about option combinations and values (FR-CLI-06) and merging with the configuration
//! (FR-CFG-03).

use std::borrow::Cow;
use std::ops::RangeInclusive;

use pt_print_protocol::{DeviceInfo, device};
use pt_print_render::{
    Angle, Ends, FontSetting, FontSize, InvalidCharacter, Job, Vertical, VerticalSetting,
    is_font_file, overlay_group,
};

use crate::arguments::{Arguments, TransportKind};
use crate::config::ConfigValues;
use crate::font_query::valid_filters;
use crate::jobs::{label_settings, setting_option, split_escaped};
use crate::options::OptionId;
use crate::platform::Platform;
use crate::records::{Filler, MAX_RECORDS, Records, Source, UnknownPlaceholder};
use crate::request::{
    AUTO_BT_ADDRESS, Action, BtAddress, DEFAULT_BT_CHANNEL, DEFAULT_CODE_FONT, DEFAULT_COPIES,
    DEFAULT_CUT_EVERY, DEFAULT_FONT, DEFAULT_LP_DPI, DEFAULT_LP_WIDTH_PX, DEFAULT_MODEL,
    LabelRequest, LpTarget, OutputTarget, PrinterTarget, Settings, WidthSource,
};
use crate::text_file::{STDIN, TextFileKind};

/// `--margin` in hundredths of a mm: 2–127 mm (V21, Ref. 2.3.3).
const MARGIN_CENTI_MM: RangeInclusive<u32> = 200..=12_700;

/// `--margin` in dots: 14–900 at 180 dpi (V21, Ref. 2.3.3); with `--high-resolution` 28–1800
/// (Ref-E5 2.3.3, FR-PRN-07).
const fn margin_px(high_resolution: bool) -> RangeInclusive<u32> {
    if high_resolution { 28..=1800 } else { 14..=900 }
}

/// `--pad` and `--vline` in hundredths of a mm and in px: 0.1–100 mm, 1–1000 px (V27, Q-94; V35).
const PAD: (RangeInclusive<u32>, RangeInclusive<u32>) = (10..=10_000, 1..=1000);

/// Whether both values of a `--margin` lie in their range at the resolution in use (V21, Q-142).
fn margin_in_range(margin: Ends, high_resolution: bool) -> bool {
    margin.within(&MARGIN_CENTI_MM, &margin_px(high_resolution))
}

/// Whether a `margin` of the configuration file lies in one of the ranges (FR-CFG-02): 2–127 mm
/// or 14–1800 px; V21 checks the resolution in use when it applies (FR-PRN-07).
pub(crate) fn margin_possible(margin: Ends) -> bool {
    margin.within(&MARGIN_CENTI_MM, &(14..=1800))
}

/// A violated rule (FR-CLI-06). The `Display` text is the message of the specification.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValidationError {
    /// FR-CLI-11.
    #[error("Options --config and --no-config can't be used together")]
    ConfigAndNoConfig,
    /// No print command writes or shows anything: there is `--tape-width`, but no output.
    #[error("Option --write-png or --preview missing")]
    WritePngMissing,
    /// `--force-tape-width` or `--tape-width`.
    #[error("Options {} and --info can't be used together", .0)]
    TapeWidthWithInfo(OptionId),
    /// Both options for the tape width (Q-190).
    #[error("Options --force-tape-width and --tape-width can't be used together")]
    TwoTapeWidths,
    /// Q-191 (8): width of the tape in mm and name of the model.
    #[error("a tape of {0} mm does not fit {1}, use --model")]
    TapeTooWide(u8, &'static str),
    /// A font file for `--markdown`, which needs the styles of a family.
    #[error("Option --markdown requires a font name, not a font file")]
    MarkdownFontFile,
    /// `-a` or an option of FR-TXT-07 between a text block and its `-n` (Q-91, M11.2;
    /// only with `--multi-label`, Q-195).
    #[error("Option {0} can't be used between --text and --newline")]
    SettingInsideBlock(OptionId),
    /// Q-194: without `--multi-label` a setting applies to the whole label.
    #[error("{0} is given with different values, use --multi-label")]
    DifferentValues(OptionId),
    /// `-C` between print commands of the only label (Q-194).
    #[error("--cut between print commands needs --multi-label")]
    CutWithoutMultiLabel,
    /// Nothing below `--overlay` (FR-OUT-10).
    #[error("Option --overlay requires a print command before it on the same label")]
    NothingBelowOverlay,
    /// Nothing on top of it (FR-OUT-10).
    #[error("Option --overlay requires a print command after it on the same label")]
    NothingAfterOverlay,
    /// FR-OUT-10: the text below or on top is a flag label.
    #[error("Option --overlay can't be used with --flag")]
    OverlayWithFlag,
    /// More than one of `-U`, `-B` and `-L`.
    #[error("Options {} are mutually exclusive", .0.transport_options("and"))]
    TransportsExclusive(Platform),
    /// An option of Bluetooth without `-B`.
    #[error("Option {} requires {}", .0, .1.bluetooth_option())]
    RequiresBluetooth(OptionId, Platform),
    /// An option of `lp` without `-L`.
    #[error("Option {} requires --lp", .0)]
    RequiresLp(OptionId),
    /// An option of the printer itself with `-L`.
    #[error("Option {} can't be used with --lp", .0)]
    NotWithLp(OptionId),
    /// A tape width without a printer, but with a transport.
    #[error("Option {} can't be used with {}", .0, .1.transport_options("or"))]
    TapeWidthWithTransport(OptionId, Platform),
    /// FR-EXT-10: no printer, so no tape to check.
    #[error("Option --require-tape can't be used with {}", .0)]
    RequireTapeWithoutPrinter(OptionId),
    /// Neither a MAC address nor `auto`.
    #[error("invalid bluetooth address '{0}'")]
    InvalidBluetoothAddress(String),
    /// No model of the device table.
    #[error("unknown printer model '{0}' (see --list-supported)")]
    UnknownModel(String),
    /// `true` with `--high-resolution` (FR-PRN-07).
    #[error("Option --margin must be between 2 and 127 mm or {} px", if *.0 { "28 and 1800" } else { "14 and 900" })]
    MarginOutOfRange(bool),
    /// Range of `--pad` (Q-94).
    #[error("Option --pad must be between 0.1 and 100 mm or 1 and 1000 px")]
    PadOutOfRange,
    /// Range of `--vline` (FR-MRK-04, Q-152).
    #[error("Option --vline must be between 0.1 and 100 mm or 1 and 1000 px")]
    VLineOutOfRange,
    /// `--margin` with `-L`, where the driver decides.
    #[error("Option --margin can't be used with --lp")]
    MarginWithLp,
    /// `--usb-serial` with another transport (FR-EXT-02).
    #[error("Option --usb-serial can only be used with --usb")]
    UsbSerialNotUsb,
    /// `-q` with `--debug` (FR-CLI-12).
    #[error("Options --quiet and --debug can't be used together")]
    QuietAndDebug,
    /// `-q` with `-v` (FR-CLI-12, FR-EXT-19).
    #[error("Options --quiet and --verbose can't be used together")]
    QuietAndVerbose,
    /// `--font-margin` was removed (M11.5, Q-128).
    #[error("Option --font-margin was removed, use --vmargin")]
    FontMarginRemoved,
    /// `-W` without `--max-length` or `--fixed-length` for a text block (M11.9, Q-146 (1)).
    #[error("Option --wrap requires --max-length or --fixed-length")]
    WrapWithoutLength,
    /// `--rotate-repeat` without `--max-length` or `--fixed-length` for a text block (M11.10,
    /// Q-147 (4)).
    #[error("Option --rotate-repeat requires --max-length or --fixed-length")]
    RepeatWithoutLength,
    /// `-F` without `--max-length` or `--fixed-length` for a text block (M11.11, Q-148 (1)).
    #[error("Option --flag requires --max-length or --fixed-length")]
    FlagWithoutLength,
    /// `-F` with `--rotate-repeat` for a text block (M11.11).
    #[error("Option --flag can't be used with --rotate-repeat")]
    FlagWithRepeat,
    /// A flag option on the command line without a `-F` text block (M11.11, Q-148 (1)).
    #[error("Option {0} can only be used with --flag")]
    RequiresFlag(OptionId),
    /// `-F` with an `--angle` of the command line for a text block (M11.11, Q-148 (1)).
    #[error("Option --angle can't be used with --flag")]
    AngleWithFlag,
    /// `-r` and `--rotate-repeat` for a text block (M11.10, Q-147 (1)).
    #[error("Options --rotate and --rotate-repeat are mutually exclusive")]
    RotateAndRepeat,
    /// `-W` with `-r` or `--rotate-repeat` for a text block (M11.10, Q-147 (4)).
    #[error("Text wrap is not implemented for rotated text")]
    WrapRotated,
    /// `--angle` on the command line without a rotated text block (M11.10, Q-147 (1)).
    #[error("Option --angle requires --rotate, --rotate-repeat or --vertical")]
    AngleWithoutRotation,
    /// `--vertical` with another layout mode or `-m` for a text block (M12.4, Q-155).
    #[error("Option --vertical can't be combined with {0}")]
    VerticalWith(OptionId),
    /// `--column-gap` on the command line without a `--vertical` text block (M12.4).
    #[error("Option --column-gap can only be used with --vertical")]
    ColumnGapWithoutVertical,
    /// `--vertical` with the angle 180 (M12.4, Q-155).
    #[error("Option --vertical requires --angle 90 or 270")]
    VerticalUpsideDown,
    /// `-m` and `-W` for a text block (M11.9, Q-15).
    #[error("Option --markdown can't be combined with --wrap")]
    MarkdownWithWrap,
    /// `--latex` with `-W` (FR-TEX-03).
    #[error("Option --latex can't be combined with --wrap")]
    LatexWithWrap,
    /// `-` for stdin more than once (FR-TXT-08).
    #[error("standard input can only be read once")]
    StdinTwice,
    /// The positional argument `-` with a terminal as stdin (FR-CLI-01, Q-178).
    #[error("standard input is a terminal, use -t - to print a dash")]
    StdinIsTerminal,
    /// `--fixed-length` with `--max-length` for a text block (M11.8, Q-145 (3)).
    #[error("--fixed-length cannot be combined with --max-length")]
    FixedLenWithMaxLen,
    /// `--min-font-size` larger than `--max-font-size` for a text block (M11.7, Q-144).
    #[error("--min-font-size {0} is larger than --max-font-size {1}")]
    MinAboveMax(FontSize, FontSize),
    /// `--tight-lines` with `--line-spacing` or `--line-gap` for a text block (M11.6, Q-143).
    #[error("--tight-lines cannot be combined with --line-spacing or --line-gap")]
    TightLinesWithSpacing,
    /// FR-CFG-04: Bluetooth transport from the configuration file without an address (Windows,
    /// macOS: without a port).
    #[error("transport 'bluetooth' requires '{}'", .0.bluetooth_option().long())]
    BluetoothWithoutAddress(Platform),
    /// An option the platform hides (chapter 18).
    #[error("Option {} is not supported on this platform", .0)]
    NotSupported(OptionId),
    /// FR-LP-02: unclosed quote or backslash at the end (Q-66).
    #[error("invalid value for --lp-options: '{0}'")]
    InvalidLpOptions(String),
    /// FR-TXT-01b, Q-211: `\u` with a value that is no character for a label.
    #[error(transparent)]
    InvalidCharacter(#[from] InvalidCharacter),
    /// A series without a placeholder; the option and the first placeholder (FR-EXT-08).
    #[error("Option {} requires {what} in a text, a QR code or the path of an image", .0, what = placeholder(*.0, .1))]
    NoPlaceholder(OptionId, String),
    /// A placeholder that is no column (FR-EXT-08).
    #[error(transparent)]
    UnknownPlaceholder(#[from] UnknownPlaceholder),
    /// A long series; the option and its number of records (FR-EXT-08).
    #[error("{} has {count} {what}, more than {MAX_RECORDS} only with --force", .0, count = .1, what = records_of(*.0))]
    TooManyRecords(OptionId, u64),
    /// Both options for a series (FR-EXT-09).
    #[error("Options --sequence and --data can't be used together")]
    SequenceWithData,
    /// FR-EXT-15: the sample of the picture of `--list-fonts` is not one line.
    #[error("Option --text must be given once, with one line, for --list-fonts with --preview")]
    FontSample,
    /// FR-EXT-15: the picture of `--list-symbols` without a word and `--force`.
    #[error("Option --preview requires a word, a group or --force with --list-symbols")]
    PictureWithoutWord,
    /// FR-EXT-13: an unknown filter of `--list-fonts`.
    #[error("unknown property ':{0}' for --list-fonts, use {valid}", valid = valid_filters())]
    UnknownFontProperty(String),
}

impl ValidationError {
    /// The rule ID of the specification, e.g. `V7`; the only place that has it.
    pub fn id(&self) -> &'static str {
        match self {
            Self::ConfigAndNoConfig => "FR-CLI-11",
            Self::WritePngMissing => "V1",
            Self::TapeWidthWithInfo(_) => "V2",
            Self::TwoTapeWidths => "V42",
            Self::TapeTooWide(..) => "V43",
            Self::MarkdownFontFile => "V4",
            Self::SettingInsideBlock(_) => "V26",
            Self::DifferentValues(_) => "V44",
            Self::CutWithoutMultiLabel => "V45",
            Self::NothingBelowOverlay => "V46",
            Self::NothingAfterOverlay => "V47",
            Self::OverlayWithFlag => "V48",
            Self::InvalidCharacter(_) => "V49",
            Self::NoPlaceholder(..) => "V53",
            Self::UnknownPlaceholder(_) => "V54",
            Self::TooManyRecords(..) => "V55",
            Self::SequenceWithData => "V56",
            Self::FontSample => "V50",
            Self::PictureWithoutWord => "V51",
            Self::UnknownFontProperty(_) => "V57",
            Self::TransportsExclusive(_) => "V7",
            Self::RequiresBluetooth(..) => "V8",
            Self::RequiresLp(_) => "V9",
            Self::NotWithLp(_) => "V10",
            Self::TapeWidthWithTransport(..) => "V11",
            Self::RequireTapeWithoutPrinter(_) => "V52",
            Self::InvalidBluetoothAddress(_) => "V12",
            Self::UnknownModel(_) => "V13",
            Self::MarginOutOfRange(_) => "V21",
            Self::PadOutOfRange => "V27",
            Self::VLineOutOfRange => "V35",
            Self::MarginWithLp => "V22",
            Self::QuietAndDebug => "V23",
            Self::QuietAndVerbose => "V58",
            Self::FontMarginRemoved => "V29",
            Self::TightLinesWithSpacing => "V30",
            Self::MinAboveMax(..) => "V31",
            Self::FixedLenWithMaxLen => "V32",
            Self::WrapWithoutLength | Self::RepeatWithoutLength | Self::FlagWithoutLength => "V16",
            Self::FlagWithRepeat => "V17",
            Self::RequiresFlag(_) => "V19",
            Self::AngleWithFlag => "V34",
            Self::RotateAndRepeat => "V15",
            Self::WrapRotated => "V18",
            Self::AngleWithoutRotation => "V33",
            Self::VerticalWith(_) => "V36",
            Self::ColumnGapWithoutVertical => "V37",
            Self::VerticalUpsideDown => "V38",
            Self::MarkdownWithWrap => "V20",
            Self::LatexWithWrap => "V39",
            Self::StdinTwice => "V40",
            Self::StdinIsTerminal => "V41",
            Self::UsbSerialNotUsb => "V28",
            Self::BluetoothWithoutAddress(_) => "FR-CFG-04",
            Self::NotSupported(_) => "V25",
            Self::InvalidLpOptions(_) => "FR-LP-02",
        }
    }
}

/// The missing placeholder, for V53; `name`: the first one there is.
fn placeholder(option: OptionId, name: &str) -> String {
    if option == OptionId::Data {
        format!("a placeholder such as {{{name}}}")
    } else {
        format!("{{{name}}}")
    }
}

/// The records of `--data` or `--sequence`, for V55.
fn records_of(option: OptionId) -> &'static str {
    if option == OptionId::Data {
        "rows"
    } else {
        "numbers"
    }
}

/// Whether `address` has the form `XX:XX:XX:XX:XX:XX` with hex digits (V12).
pub fn is_valid_bluetooth_address(address: &str) -> bool {
    let groups: Vec<&str> = address.split(':').collect();
    groups.len() == 6
        && groups
            .iter()
            .all(|group| group.len() == 2 && group.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Whether `value` is allowed for `-B` and `bt-address`: a MAC address or `auto` (FR-EXT-16).
pub(crate) fn is_bluetooth_value(value: &str) -> bool {
    value == AUTO_BT_ADDRESS || is_valid_bluetooth_address(value)
}

/// V40: stdin is read by one `-i`, `-I`, `--text-file`, `--data` or positional `-` at most. V41: the
/// positional `-` does not wait for input from a terminal.
fn check_stdin(args: &Arguments) -> Result<(), ValidationError> {
    let images = args.jobs.iter().filter_map(|job| match job {
        Job::Image { path, .. } => Some(path),
        _ => None,
    });
    let files = args.text_files.iter().map(|file| &file.path);
    let data = args.data.iter().map(|data| &data.path);
    if images
        .chain(files)
        .chain(data)
        .filter(|path| path.as_os_str() == STDIN)
        .count()
        > 1
    {
        return Err(ValidationError::StdinTwice);
    }
    if args.stdin_is_terminal
        && args
            .text_files
            .iter()
            .any(|file| file.kind == TextFileKind::Detect)
    {
        return Err(ValidationError::StdinIsTerminal);
    }
    Ok(())
}

/// The lengths of `--pad` (V27) and `--vline` (V35).
fn check_job_lengths(jobs: &[Job]) -> Result<(), ValidationError> {
    let outside = |length: &pt_print_render::Length| !length.within(&PAD.0, &PAD.1);
    if jobs
        .iter()
        .any(|job| matches!(job, Job::Pad(pad) if outside(pad)))
    {
        return Err(ValidationError::PadOutOfRange);
    }
    if jobs
        .iter()
        .any(|job| matches!(job, Job::VLine(line) if outside(line)))
    {
        return Err(ValidationError::VLineOutOfRange);
    }
    Ok(())
}

/// Applies all rules and merges the command line with the configuration (FR-CLI-06, FR-CFG-03).
///
/// Checks run in this order: `--config`/`--no-config`, V25, V46, V47, V26 or V45 and V44, V42, V1,
/// V2, V4, V27, V35, V56, V7, V8, V9, V10, V11, V12, V13, V43, V21, V22, V23, V58, V55, V54, V49,
/// V53; the first violation is returned.
///
/// # Errors
/// The first violated rule as [`ValidationError`].
pub fn resolve(args: &Arguments, config: &ConfigValues) -> Result<LabelRequest, ValidationError> {
    let markdown = markdown(args, config);
    let latex = args.latex.or(config.latex).unwrap_or(false);
    // A transport from the configuration counts for the checks unless the command line names one
    // (FR-CFG-04). Without a printer it has no effect (Q-190).
    let forced = tape_width_option(args);
    let transport = args
        .transport()
        .or(config.transport.filter(|_| forced.is_none()));
    let preview = args.preview.or(config.preview).unwrap_or(false);

    if args.config_file.is_some() && args.no_config {
        return Err(ValidationError::ConfigAndNoConfig);
    }
    check_removed(args)?;
    // V25
    if let Some(option) = args
        .given
        .iter()
        .copied()
        .find(|option| !args.platform.supports(*option))
    {
        return Err(ValidationError::NotSupported(option));
    }
    check_overlays(&args.jobs, &args.cuts)?;
    let multi_label = args.multi_label.or(config.multi_label).unwrap_or(false);
    let args = &one_or_more_labels(args, multi_label)?;
    check_tape_width(args, preview)?;
    // V4
    if markdown && has_font_file(&args.jobs, config) {
        return Err(ValidationError::MarkdownFontFile);
    }
    check_job_lengths(&args.jobs)?;
    if args.sequence.is_some() && args.data.is_some() {
        return Err(ValidationError::SequenceWithData);
    }
    check_stdin(args)?;
    check_transport_options(args, transport)?;
    let high_resolution = args
        .high_resolution
        .or(config.high_resolution)
        .unwrap_or(false);
    let margin = check_margin(args, config, transport, high_resolution)?;
    if args.quiet == Some(true) && args.debug == Some(true) {
        return Err(ValidationError::QuietAndDebug);
    }
    check_quiet_and_verbose(args.quiet == Some(true), args.verbose)?;
    let (debug, quiet) = debug_and_quiet(args, config);

    let settings = Settings {
        // The font before the first of its options (FR-CLI-03, Q-212).
        font: config.font.as_deref().unwrap_or(DEFAULT_FONT).to_owned(),
        code_font: config
            .code_font
            .as_deref()
            .unwrap_or(DEFAULT_CODE_FONT)
            .to_owned(),
        symbol_fonts: config.symbol_fonts.clone().unwrap_or_default(),
        font_size: config.font_size.unwrap_or(FontSize::AUTOMATIC),
        // `None`: the default of the resolution in use (FR-TXT-06).
        text_threshold: text_threshold(args, config),
        // Alignment before the first `-a` (Q-91); without the key by the text (FR-EXT-18).
        align: config.align,
        // The order-dependent settings before the first of their options (FR-CLI-03).
        vertical: vertical(config),
        measure_extra: measure_extra(args, config),
        markdown,
        latex,
        middlemark: args.middlemark.or(config.middlemark).unwrap_or(false),
        qr_ecc: args.qr_ecc.or(config.qr_ecc).unwrap_or_default(),
        chain: args.chain.or(config.chain).unwrap_or(false),
        precut: args.auto_cut.or(config.auto_cut).unwrap_or(false),
        high_resolution,
        compress: args.compress.or(config.compress).unwrap_or(false),
        halfcut: args.halfcut.or(config.halfcut).unwrap_or(false),
        full_width: args.full_width.or(config.full_width).unwrap_or(false),
        require_tape: args.require_tape,
        compensate_cut: args
            .compensate_cut
            .or(config.compensate_cut)
            .unwrap_or(false),
        // FR-CFG-04: from the file without effect with another transport.
        usb_serial: usb_serial(args, config)
            .filter(|_| matches!(transport, None | Some(TransportKind::Usb))),
        mirror: args.mirror.or(config.mirror).unwrap_or(false),
        cut_every: args
            .cut_every
            .or(config.cut_every)
            .unwrap_or(DEFAULT_CUT_EVERY),
        preview,
        debug,
        quiet,
        verbose: args.verbose,
        force: args.force,
        copies: args.copies.or(config.copies).unwrap_or(DEFAULT_COPIES),
        timeout: given_or(args, OptionId::Timeout, args.timeout, config.timeout),
        margin,
    };
    check_blocks(&args.jobs, settings.vertical, markdown, latex)?;
    let action = action(args, config, transport)?;
    labels(args, settings, action)
}

/// The request with its sections, with `--sequence` or `--data` those of every record (FR-EXT-08,
/// FR-EXT-09; V49, V53–V55). Without a label (`--info`, only `-C`) the series has no effect, and
/// before [`crate::prepare`] has read the table there is none.
fn labels(
    args: &Arguments,
    settings: Settings,
    action: Action,
) -> Result<LabelRequest, ValidationError> {
    let (latex, markdown) = (settings.latex, settings.markdown);
    let split = |record: Option<&Filler>| {
        let jobs = split_escaped(&args.jobs, &args.text_files, latex, markdown, record)?;
        Ok::<_, ValidationError>(sections(&jobs, &args.cuts))
    };
    let renders = !matches!(action, Action::Info(_) | Action::Cut(_));
    let table = args.data.as_ref().and_then(|data| data.table.as_ref());
    let source = args.sequence.map(Source::Sequence);
    let source = source.or(table.map(Source::Table));
    let Some(source) = source.filter(|_| renders) else {
        let (sections, cut_before, cut_after) = split(None)?;
        return Ok(LabelRequest {
            sections,
            records: None,
            cut_before,
            cut_after,
            settings,
            action,
        });
    };
    let count = source.count();
    if count > MAX_RECORDS && !args.force {
        return Err(ValidationError::TooManyRecords(source.option(), count));
    }
    let mut request = LabelRequest {
        sections: Vec::new(),
        records: None,
        cut_before: false,
        cut_after: false,
        settings,
        action,
    };
    let mut records = Records {
        names: Vec::new(),
        sections: 1,
    };
    // the first pass of `prepare` does not know yet what the files contain
    let unread = args.text_files.iter().any(|file| file.lines == 0);
    for filler in source.records() {
        let (sections, cut_before, cut_after) = split(Some(&filler))?;
        if !filler.used() && !unread {
            return Err(ValidationError::NoPlaceholder(
                source.option(),
                filler.first(),
            ));
        }
        records.names.push(filler.record);
        // every record has the same print commands
        records.sections = sections.len();
        request.sections.extend(sections);
        (request.cut_before, request.cut_after) = (cut_before, cut_after);
    }
    request.records = Some(records);
    Ok(request)
}

/// V4: whether `--font`, `--code-font` or their configuration keys name a font file. A key counts
/// unless its option stands before the first text block and so replaces it (Q-212).
fn has_font_file(jobs: &[Job], config: &ConfigValues) -> bool {
    let first_text = jobs
        .iter()
        .position(|job| matches!(job, Job::Text(_)))
        .unwrap_or(jobs.len());
    let replaced = |option: OptionId| {
        jobs.iter()
            .take(first_text)
            .any(|job| setting_option(job) == Some(option))
    };
    let from_file = [
        (OptionId::Font, &config.font),
        (OptionId::CodeFont, &config.code_font),
    ]
    .into_iter()
    .filter(|(option, _)| !replaced(*option))
    .filter_map(|(_, font)| font.as_ref());
    jobs.iter()
        .filter_map(|job| match job {
            Job::Font(FontSetting::Font(font) | FontSetting::CodeFont(font)) => Some(font),
            _ => None,
        })
        .chain(from_file)
        .any(|font| is_font_file(font))
}

/// V46, V47: `--overlay` stands between two print commands of the same label (FR-OUT-10).
fn check_overlays(jobs: &[Job], cuts: &[usize]) -> Result<(), ValidationError> {
    let mut below = false;
    let mut overlay = false;
    for (index, job) in jobs.iter().enumerate() {
        if cuts.contains(&index) {
            if overlay {
                break;
            }
            below = false;
        }
        match job {
            Job::Overlay(_) if overlay => break,
            Job::Overlay(_) if !below => return Err(ValidationError::NothingBelowOverlay),
            Job::Overlay(_) => overlay = true,
            job if job.is_visible() => (below, overlay) = (true, false),
            _ => {}
        }
    }
    if overlay {
        return Err(ValidationError::NothingAfterOverlay);
    }
    Ok(())
}

/// With `--multi-label` the arguments as given; settings apply from their position and `-C`
/// separates labels. Otherwise all print commands form one label and the settings apply to all of
/// it, so they stand before it (FR-CLI-03, Q-194); a cut is possible before and after it.
fn one_or_more_labels(
    args: &Arguments,
    multi_label: bool,
) -> Result<Cow<'_, Arguments>, ValidationError> {
    if multi_label {
        return match args.setting_inside_block {
            Some(option) => Err(ValidationError::SettingInsideBlock(option)),
            None => Ok(Cow::Borrowed(args)),
        };
    }
    let visible = |index: &usize| args.jobs.get(*index).is_some_and(Job::is_visible);
    let (Some(first), Some(last)) = (
        (0..args.jobs.len()).find(visible),
        (0..args.jobs.len()).rfind(visible),
    ) else {
        label_settings(&args.jobs).map_err(ValidationError::DifferentValues)?;
        return Ok(Cow::Borrowed(args));
    };
    if args.cuts.iter().any(|&cut| cut > first && cut <= last) {
        return Err(ValidationError::CutWithoutMultiLabel);
    }
    let mut label = args.clone();
    label.jobs = label_settings(&args.jobs).map_err(ValidationError::DifferentValues)?;
    let settings = label.jobs.len();
    let visible_jobs = args.jobs.iter().filter(|job| job.is_visible());
    label
        .jobs
        .extend(visible_jobs.cloned().map(|job| match job {
            // the settings apply to the whole label, not from a line on
            Job::Text(block) => Job::Text(block.lines.into()),
            job => job,
        }));
    // the places among the print commands stay the same
    let moved = |index: usize| {
        let before = args.jobs.iter().take(index);
        settings + before.filter(|job| job.is_visible()).count()
    };
    for cut in &mut label.cuts {
        *cut = moved(*cut);
    }
    for file in &mut label.text_files {
        file.job = moved(file.job);
    }
    Ok(Cow::Owned(label))
}

/// The option that gives the tape width without a printer (FR-OUT-02).
fn tape_width_option(args: &Arguments) -> Option<OptionId> {
    if args.force_tape_width.is_some() {
        Some(OptionId::ForceTapeWidth)
    } else {
        args.tape_width.map(|_| OptionId::TapeWidth)
    }
}

/// V42, V1, V2, V52.
fn check_tape_width(args: &Arguments, preview: bool) -> Result<(), ValidationError> {
    let Some(option) = tape_width_option(args) else {
        return Ok(());
    };
    if args.force_tape_width.is_some() && args.tape_width.is_some() {
        return Err(ValidationError::TwoTapeWidths);
    }
    if args.write_png.is_none() && !preview {
        return Err(ValidationError::WritePngMissing);
    }
    if args.info {
        return Err(ValidationError::TapeWidthWithInfo(option));
    }
    if args.require_tape.is_some() {
        return Err(ValidationError::RequireTapeWithoutPrinter(option));
    }
    Ok(())
}

/// Whether there are print commands besides `-a` and the options of FR-TXT-07; without them
/// `-C` cuts at once (FR-CUT, Q-92).
fn has_print_commands(args: &Arguments) -> bool {
    args.jobs.iter().any(Job::is_visible)
}

/// Splits the jobs at the cuts into sections (FR-CUT, Q-92): sections without visible jobs are
/// dropped (so `-C -C` is one cut), each section starts with the settings of the earlier ones:
/// the alignment (Q-91) and the vertical placement (FR-TXT-07) stay in effect.
/// Returns the sections and whether a cut stands before the first and after the last one.
fn sections(jobs: &[Job], cuts: &[usize]) -> (Vec<Vec<Job>>, bool, bool) {
    let visible = Job::is_visible;
    let (Some(first), Some(last)) = (
        jobs.iter().position(visible),
        jobs.iter().rposition(visible),
    ) else {
        return (vec![jobs.to_vec()], false, false);
    };
    let mut sections = Vec::new();
    let mut settings: Vec<Job> = Vec::new();
    let mut start = 0;
    for end in cuts.iter().copied().chain([jobs.len()]) {
        let part = jobs.get(start..end).unwrap_or_default();
        if part.iter().any(visible) {
            sections.push(settings.iter().chain(part).cloned().collect());
        }
        settings.extend(part.iter().filter(|job| !visible(job)).cloned());
        start = end.max(start);
    }
    let cut_before = cuts.iter().any(|&cut| cut <= first);
    let cut_after = cuts.iter().any(|&cut| cut > last);
    (sections, cut_before, cut_after)
}

/// `-m`: the command line, where a Markdown file switches it on unless `--no-markdown` is given
/// (FR-CLI-01, Q-178), before the configuration file.
fn markdown(args: &Arguments, config: &ConfigValues) -> bool {
    let file = args
        .text_files
        .iter()
        .any(|file| file.kind == TextFileKind::Markdown);
    args.markdown
        .or(file.then_some(true))
        .or(config.markdown)
        .unwrap_or(false)
}

/// `--measure-extra` (Q-141): global, the command line before the configuration file.
fn measure_extra(args: &Arguments, config: &ConfigValues) -> String {
    args.measure_extra
        .clone()
        .or_else(|| config.measure_extra.clone())
        .unwrap_or_default()
}

/// V58: `-q` with `-v` on the command line (FR-CLI-12, FR-EXT-19); also checked before the lists
/// of FR-CLI-05.
///
/// # Errors
/// [`ValidationError::QuietAndVerbose`] if both are given.
pub fn check_quiet_and_verbose(quiet: bool, verbose: bool) -> Result<(), ValidationError> {
    if quiet && verbose {
        Err(ValidationError::QuietAndVerbose)
    } else {
        Ok(())
    }
}

/// `--debug` and `--quiet` after merging (FR-CLI-12, Q-85): the command line wins, and switching
/// one on there switches the other one of the file off; `-v` switches `quiet` of the file off too
/// (Q-241 (6)). V23, V58 and the file check keep both from being on.
pub fn debug_and_quiet(args: &Arguments, config: &ConfigValues) -> (bool, bool) {
    let merged = |own: Option<bool>, other: Option<bool>, file: Option<bool>| match (own, other) {
        (Some(value), _) => value,
        (None, Some(true)) => false,
        (None, _) => file.unwrap_or(false),
    };
    let louder = if args.verbose { Some(true) } else { args.debug };
    (
        merged(args.debug, args.quiet, config.debug),
        merged(args.quiet, louder, config.quiet),
    )
}

/// V7–V13.
fn check_transport_options(
    args: &Arguments,
    transport: Option<TransportKind>,
) -> Result<(), ValidationError> {
    let mut kinds = args.transports.clone();
    kinds.dedup();
    kinds.sort_by_key(|kind| *kind as u8);
    kinds.dedup();
    if kinds.len() > 1 {
        return Err(ValidationError::TransportsExclusive(args.platform));
    }
    let bluetooth = transport == Some(TransportKind::Bluetooth);
    let lp = transport == Some(TransportKind::Lp);
    // `--model` also names the printer of `--tape-width` (Q-190).
    if let Some(option) = first_given(args, &[OptionId::BtChannel, OptionId::Model])
        && !bluetooth
        && !(option == OptionId::Model && args.tape_width.is_some())
    {
        return Err(ValidationError::RequiresBluetooth(option, args.platform));
    }
    if let Some(option) = first_given(
        args,
        &[OptionId::LpDpi, OptionId::LpWidthPx, OptionId::LpOptions],
    ) && !lp
    {
        return Err(ValidationError::RequiresLp(option));
    }
    if lp {
        let lp_conflicts = [
            (args.info, OptionId::Info),
            (args.has(OptionId::Chain), OptionId::Chain),
            (args.has(OptionId::AutoCut), OptionId::AutoCut),
            (args.has(OptionId::Timeout), OptionId::Timeout),
            (args.has(OptionId::CutEvery), OptionId::CutEvery),
            (args.has(OptionId::HighResolution), OptionId::HighResolution),
            (args.has(OptionId::Compress), OptionId::Compress),
            (args.has(OptionId::Halfcut), OptionId::Halfcut),
            (args.has(OptionId::CompensateCut), OptionId::CompensateCut),
            (args.has(OptionId::FullWidth), OptionId::FullWidth),
            (args.require_tape.is_some(), OptionId::RequireTape),
        ];
        if let Some((_, option)) = lp_conflicts.into_iter().find(|(given, _)| *given) {
            return Err(ValidationError::NotWithLp(option));
        }
    }
    // only from the command line: one of the configuration file has no effect (Q-190)
    let forced = tape_width_option(args);
    if let Some(option) = forced
        && transport.is_some()
    {
        return Err(ValidationError::TapeWidthWithTransport(
            option,
            args.platform,
        ));
    }
    if args.has(OptionId::UsbSerial) && (bluetooth || lp || forced.is_some()) {
        return Err(ValidationError::UsbSerialNotUsb);
    }
    if let Some(address) = &args.bt_address
        && !is_bluetooth_value(address)
    {
        return Err(ValidationError::InvalidBluetoothAddress(address.clone()));
    }
    if let Some(model) = &args.model
        && device::find_by_name(model).is_none()
    {
        return Err(ValidationError::UnknownModel(model.clone()));
    }
    Ok(())
}

/// V29: options that were removed (M11.5, Q-128).
fn check_removed(args: &Arguments) -> Result<(), ValidationError> {
    if args.has(OptionId::FontMargin) {
        return Err(ValidationError::FontMarginRemoved);
    }
    Ok(())
}

/// The order-dependent settings before the first of their options: the configuration keys
/// (FR-TXT-07, FR-OUT-06, FR-LAY-02, FR-LAY-03).
fn vertical(config: &ConfigValues) -> Vertical {
    Vertical {
        valign: config.valign.unwrap_or_default(),
        distribution: config.line_distribution.unwrap_or_default(),
        line_spacing: config.line_spacing,
        line_gap: config.line_gap,
        vbox: config.vbox.unwrap_or_default(),
        tight_lines: config.tight_lines.unwrap_or(false),
        max_len: config.max_len,
        max_font_size: config.max_font_size,
        min_font_size: config.min_font_size,
        fixed_len: config.fixed_len,
        wrap: config.wrap.unwrap_or(false),
        rotate: config.rotate.unwrap_or(false),
        rotate_repeat: config.rotate_repeat.unwrap_or(false),
        angle: config.angle.unwrap_or_default(),
        flag: config.flag.unwrap_or(false),
        no_fold_marks: !config.fold_marks.unwrap_or(true),
        cable_diameter: config.cable_diameter,
        invert: config.invert.unwrap_or(false),
        upright: config.vertical.unwrap_or(false),
        column_gap: config.column_gap,
        vmargin: config.vmargin.unwrap_or_default(),
        // no configuration keys (FR-EXT-06, Q-176 (4))
        draw_viewbox: None,
        draw_stroke: None,
        draw_fill: false,
        image_threshold: config.image_threshold,
        dither: config.dither.unwrap_or_default(),
        frame: config.frame,
        // no configuration key (FR-OUT-09)
        frame_stroke: None,
        ligatures: config.ligatures.unwrap_or_default(),
        direction: config.direction.unwrap_or_default(),
    }
}

/// V15–V20, V30–V34, V36–V39, V48: the order-dependent settings of every text block,
/// after the configuration keys and the options before it (FR-CLI-03, Q-143, Q-144 (3),
/// Q-147).
fn check_blocks(
    jobs: &[Job],
    mut vertical: Vertical,
    markdown: bool,
    latex: bool,
) -> Result<(), ValidationError> {
    let mut rotated = false;
    let mut flag = false;
    let mut upright = false;
    // an `--angle` of the command line applies from here (V34)
    let mut angle = false;
    for (index, job) in jobs.iter().enumerate() {
        match job {
            Job::Vertical(setting) => {
                angle |= matches!(setting, VerticalSetting::Angle(_));
                vertical.apply(*setting);
            }
            // V48 (M13.6, Q-197 (3))
            Job::Text(_) if vertical.flag && overlay_group(jobs, index) != (index, index) => {
                return Err(ValidationError::OverlayWithFlag);
            }
            // V36, V38 (M12.4, Q-155)
            Job::Text(_) if let Some(option) = upright_conflict(&vertical, markdown, latex) => {
                return Err(ValidationError::VerticalWith(option));
            }
            Job::Text(_) if vertical.upright && vertical.angle == Angle::Half => {
                return Err(ValidationError::VerticalUpsideDown);
            }
            // V17, V34, V16 (M11.11, Q-148 (1))
            Job::Text(_) if vertical.flag_repeated() => {
                return Err(ValidationError::FlagWithRepeat);
            }
            Job::Text(_) if vertical.flag && angle => return Err(ValidationError::AngleWithFlag),
            Job::Text(_) if vertical.flag_without_length() => {
                return Err(ValidationError::FlagWithoutLength);
            }
            Job::Text(_) if vertical.tight_lines_conflict() => {
                return Err(ValidationError::TightLinesWithSpacing);
            }
            // V15, V18, V16 (M11.10, Q-147)
            Job::Text(_) if vertical.rotation_conflict() => {
                return Err(ValidationError::RotateAndRepeat);
            }
            Job::Text(_) if vertical.wrap_rotated() => return Err(ValidationError::WrapRotated),
            Job::Text(_) if vertical.repeat_without_length() => {
                return Err(ValidationError::RepeatWithoutLength);
            }
            // V20, V16 (M11.9, Q-146 (1))
            Job::Text(_) if vertical.wrap && markdown => {
                return Err(ValidationError::MarkdownWithWrap);
            }
            // V39 (M12.5)
            Job::Text(_) if vertical.wrap && latex => {
                return Err(ValidationError::LatexWithWrap);
            }
            Job::Text(_) if vertical.wrap_without_length() => {
                return Err(ValidationError::WrapWithoutLength);
            }
            Job::Text(_) => {
                if let Some((min, max)) = vertical.size_conflict() {
                    return Err(ValidationError::MinAboveMax(min, max));
                }
                if vertical.length_conflict() {
                    return Err(ValidationError::FixedLenWithMaxLen);
                }
                rotated |= vertical.rotated() || vertical.upright;
                upright |= vertical.upright;
                flag |= vertical.flag;
            }
            _ => {}
        }
    }
    // V33: `--angle` on the command line, the configuration key alone is no error
    let angle = jobs
        .iter()
        .any(|job| matches!(job, Job::Vertical(VerticalSetting::Angle(_))));
    if angle && !rotated {
        return Err(ValidationError::AngleWithoutRotation);
    }
    // V37: the configuration key alone is no error
    let column_gap = jobs
        .iter()
        .any(|job| matches!(job, Job::Vertical(VerticalSetting::ColumnGap(_))));
    if column_gap && !upright {
        return Err(ValidationError::ColumnGapWithoutVertical);
    }
    // V19: the configuration keys alone are no error
    let flag_option = jobs.iter().find_map(|job| match job {
        Job::Vertical(VerticalSetting::FoldMarks(_) | VerticalSetting::CableDiameter(_)) => {
            setting_option(job)
        }
        _ => None,
    });
    if let (Some(option), false) = (flag_option, flag) {
        return Err(ValidationError::RequiresFlag(option));
    }
    Ok(())
}

/// The first option that `--vertical` can't be combined with (V36).
fn upright_conflict(vertical: &Vertical, markdown: bool, latex: bool) -> Option<OptionId> {
    [
        (vertical.rotate, OptionId::Rotate),
        (vertical.rotate_repeat, OptionId::RotateRepeat),
        (vertical.wrap, OptionId::Wrap),
        (vertical.flag, OptionId::Flag),
        (markdown, OptionId::Markdown),
        (latex, OptionId::Latex),
    ]
    .into_iter()
    .find_map(|(applies, option)| (vertical.upright && applies).then_some(option))
}

/// V21, V22. A margin from the configuration only applies when printing via USB/Bluetooth, not to
/// the PNG (Q-199); it is checked against the px range of the resolution in use then (FR-PRN-07).
fn check_margin(
    args: &Arguments,
    config: &ConfigValues,
    transport: Option<TransportKind>,
    high_resolution: bool,
) -> Result<Option<Ends>, ValidationError> {
    let lp = transport == Some(TransportKind::Lp);
    let printing = args.write_png.is_none() && !lp;
    let in_range = |margin: Ends| {
        margin_in_range(margin, high_resolution)
            .then_some(margin)
            .ok_or(ValidationError::MarginOutOfRange(high_resolution))
    };
    let Some(margin) = args.margin else {
        // `--margin auto`: the default of the printer, not the configuration (Q-187)
        return given_or(args, OptionId::Margin, None, config.margin)
            .filter(|_| printing)
            .map(in_range)
            .transpose();
    };
    let margin = in_range(margin)?;
    if lp {
        return Err(ValidationError::MarginWithLp);
    }
    Ok(Some(margin))
}

/// `--text-threshold` (FR-TXT-06): the command line before the configuration file.
fn text_threshold(args: &Arguments, config: &ConfigValues) -> Option<u8> {
    let option = OptionId::TextThreshold;
    given_or(args, option, args.text_threshold, config.text_threshold)
}

/// `--usb-serial` (FR-EXT-02): the command line before the configuration file.
fn usb_serial(args: &Arguments, config: &ConfigValues) -> Option<String> {
    let (own, file) = (args.usb_serial.clone(), config.usb_serial.clone());
    given_or(args, OptionId::UsbSerial, own, file)
}

/// A value of the command line before the one of the configuration file. An option given as `auto`
/// has no value of its own, but still replaces the one of the file (Q-187).
fn given_or<T>(args: &Arguments, option: OptionId, own: Option<T>, file: Option<T>) -> Option<T> {
    if args.has(option) { own } else { own.or(file) }
}

fn first_given(args: &Arguments, options: &[OptionId]) -> Option<OptionId> {
    options.iter().copied().find(|option| args.has(*option))
}

/// `--model`, the configuration key `model` or the default model.
fn model(args: &Arguments, config: &ConfigValues) -> Result<&'static DeviceInfo, ValidationError> {
    let name = args
        .model
        .as_deref()
        .or(config.model.as_deref())
        .unwrap_or(DEFAULT_MODEL);
    device::find_by_name(name).ok_or_else(|| ValidationError::UnknownModel(name.to_owned()))
}

/// Width of the tape in mm that not every print head covers (V43).
const WIDE_TAPE_MM: u8 = 36;

/// The width of `--force-tape-width` or `--tape-width`; V43.
fn width_without_printer(
    args: &Arguments,
    config: &ConfigValues,
) -> Result<Option<WidthSource>, ValidationError> {
    if let Some(px) = args.force_tape_width {
        return Ok(Some(WidthSource::Forced(px)));
    }
    let Some(tape) = args.tape_width else {
        return Ok(None);
    };
    let model = model(args, config)?;
    if tape.status_mm == WIDE_TAPE_MM && tape.px(model.dpi).is_none_or(|px| px > model.max_px) {
        return Err(ValidationError::TapeTooWide(tape.status_mm, model.name));
    }
    Ok(Some(WidthSource::Tape { tape, model }))
}

fn printer_target(
    args: &Arguments,
    config: &ConfigValues,
    transport: Option<TransportKind>,
) -> Result<PrinterTarget, ValidationError> {
    if transport != Some(TransportKind::Bluetooth) {
        return Ok(PrinterTarget::Usb);
    }
    let given = args.model.is_some() || config.model.is_some();
    let model = model(args, config)?;
    let missing = ValidationError::BluetoothWithoutAddress(args.platform);
    if args.platform != Platform::Linux {
        // FR-PLT-02: a serial port managed by the OS.
        let port = args
            .bt_port
            .clone()
            .or_else(|| config.bt_port.clone())
            .ok_or(missing)?;
        return Ok(PrinterTarget::BluetoothPort { port, model });
    }
    let address = args
        .bt_address
        .clone()
        .or_else(|| config.bt_address.clone())
        .filter(|address| address != AUTO_BT_ADDRESS)
        .map_or(BtAddress::Auto, BtAddress::Fixed);
    let model = (given || address != BtAddress::Auto).then_some(model);
    let channel = args
        .bt_channel
        .or(config.bt_channel)
        .unwrap_or(DEFAULT_BT_CHANNEL);
    Ok(PrinterTarget::Bluetooth {
        address,
        channel,
        model,
    })
}

fn lp_target(args: &Arguments, config: &ConfigValues) -> Result<LpTarget, ValidationError> {
    let options = args
        .lp_options
        .as_deref()
        .or(config.lp_options.as_deref())
        .unwrap_or_default();
    Ok(LpTarget {
        dpi: args.lp_dpi.or(config.lp_dpi).unwrap_or(DEFAULT_LP_DPI),
        width_px: args
            .lp_width_px
            .or(config.lp_width_px)
            .unwrap_or(DEFAULT_LP_WIDTH_PX),
        // FR-LP-02: split like a shell would, without calling one.
        options: shlex::split(options)
            .ok_or_else(|| ValidationError::InvalidLpOptions(options.to_owned()))?,
    })
}

fn action(
    args: &Arguments,
    config: &ConfigValues,
    transport: Option<TransportKind>,
) -> Result<Action, ValidationError> {
    if args.info {
        return Ok(Action::Info(printer_target(args, config, transport)?));
    }
    let lp = transport == Some(TransportKind::Lp);
    let without_printer = width_without_printer(args, config)?;
    if let Some(path) = &args.write_png {
        let width = if let Some(width) = without_printer {
            width
        } else if lp {
            WidthSource::Lp(lp_target(args, config)?)
        } else {
            WidthSource::Printer(printer_target(args, config, transport)?)
        };
        return Ok(Action::WritePng {
            path: path.clone(),
            width,
        });
    }
    if let Some(width) = without_printer {
        return Ok(Action::Preview(width));
    }
    if lp {
        return Ok(Action::Print(OutputTarget::Lp(lp_target(args, config)?)));
    }
    let target = printer_target(args, config, transport)?;
    // FR-CUT: `-C` without print commands cuts at once; options with nothing to do are ignored.
    Ok(if args.cut && !has_print_commands(args) {
        Action::Cut(target)
    } else {
        Action::Print(OutputTarget::Printer(target))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::BtChannel;
    use pt_print_render::Length;

    /// Arguments of a Linux command line, whatever platform the tests run on.
    fn linux() -> Arguments {
        Arguments {
            platform: Platform::Linux,
            ..Arguments::default()
        }
    }

    fn given(options: &[OptionId]) -> Arguments {
        Arguments {
            given: options.iter().copied().collect(),
            ..linux()
        }
    }

    fn err(args: &Arguments) -> ValidationError {
        resolve(args, &ConfigValues::default()).unwrap_err()
    }

    #[test]
    fn defaults_print_via_usb() {
        let request = resolve(&linux(), &ConfigValues::default()).unwrap();
        assert_eq!(
            request.action,
            Action::Print(OutputTarget::Printer(PrinterTarget::Usb))
        );
        assert_eq!(request.settings.font, "auto");
        assert_eq!(request.settings.code_font, "auto");
        assert_eq!(
            (request.settings.copies, request.settings.timeout),
            (1, None)
        );
    }

    #[test]
    fn v1_v2_force_tape_width() {
        let mut args = given(&[OptionId::ForceTapeWidth, OptionId::Info]);
        args.force_tape_width = Some(76);
        args.info = true;
        assert_eq!(err(&args), ValidationError::WritePngMissing);
        args.write_png = Some("x.png".into());
        assert_eq!(
            err(&args),
            ValidationError::TapeWidthWithInfo(OptionId::ForceTapeWidth)
        );
        args.info = false;
        let request = resolve(&args, &ConfigValues::default()).unwrap();
        assert_eq!(
            request.action,
            Action::WritePng {
                path: "x.png".into(),
                width: WidthSource::Forced(76)
            }
        );
    }

    #[test]
    fn q_93_cut_alone_with_any_option() {
        let action = |args: &Arguments| resolve(args, &ConfigValues::default()).unwrap().action;
        // Options with nothing to do are ignored (no V3 any more).
        let mut args = given(&[
            OptionId::Cut,
            OptionId::Timeout,
            OptionId::Copies,
            OptionId::Margin,
            OptionId::Usb,
        ]);
        args.cut = true;
        args.copies = Some(2);
        args.jobs = vec![Job::Align(pt_print_render::Align::Center)];
        assert_eq!(action(&args), Action::Cut(PrinterTarget::Usb));
        // --info, -w and -L: no cut, nothing printed or written.
        let mut info = args.clone();
        info.info = true;
        assert_eq!(action(&info), Action::Info(PrinterTarget::Usb));
        let mut png = args.clone();
        png.force_tape_width = Some(76);
        png.transports = vec![];
        png.write_png = Some("x.png".into());
        assert!(matches!(action(&png), Action::WritePng { .. }));
        let mut lp = linux();
        lp.cut = true;
        lp.transports = vec![TransportKind::Lp];
        assert!(matches!(action(&lp), Action::Print(OutputTarget::Lp(_))));
    }

    #[test]
    fn v4_markdown_with_font_file() {
        for font in ["/usr/share/fonts/x.ttf", "Foo.TTF", "x.otf", "x.TTC", "./x"] {
            let args = Arguments {
                markdown: Some(true),
                jobs: vec![Job::Font(FontSetting::Font(font.into()))],
                ..linux()
            };
            assert_eq!(err(&args), ValidationError::MarkdownFontFile, "{font}");
        }
        let args = Arguments {
            markdown: Some(true),
            jobs: vec![Job::Font(FontSetting::CodeFont("mono.ttf".into()))],
            ..linux()
        };
        assert_eq!(err(&args), ValidationError::MarkdownFontFile);
        let args = Arguments {
            jobs: vec![Job::Font(FontSetting::Font("x.ttf".into()))],
            ..linux()
        };
        assert!(resolve(&args, &ConfigValues::default()).is_ok());
    }

    #[test]
    fn v4_font_file_of_the_configuration() {
        // Q-212: the key counts unless --font replaces it for every text block
        let config = ConfigValues {
            font: Some("x.ttf".into()),
            ..ConfigValues::default()
        };
        let text = || Job::Text(vec!["x".into()].into());
        let font = || Job::Font(FontSetting::Font("Roboto".into()));
        let resolved = |jobs: Vec<Job>, multi_label| {
            let args = Arguments {
                markdown: Some(true),
                multi_label: Some(multi_label),
                jobs,
                ..linux()
            };
            resolve(&args, &config).map(|_| ())
        };
        let error = Err(ValidationError::MarkdownFontFile);
        assert_eq!(resolved(vec![text()], false), error);
        assert_eq!(resolved(vec![text(), font()], false), Ok(()));
        assert_eq!(resolved(vec![font(), text()], true), Ok(()));
        assert_eq!(resolved(vec![text(), font(), text()], true), error);
    }

    #[test]
    fn v5_dropped_any_number_of_lines() {
        // M11.1, Q-135: more than 4 lines are no error any more, with and without Markdown
        let five = Job::Text(
            ["a", "---", "b", "c", "d"]
                .map(String::from)
                .into_iter()
                .collect(),
        );
        let mut args = Arguments {
            jobs: vec![five],
            ..linux()
        };
        assert!(resolve(&args, &ConfigValues::default()).is_ok());
        args.markdown = Some(true);
        assert!(resolve(&args, &ConfigValues::default()).is_ok());
    }

    #[test]
    fn v7_transports_exclusive() {
        let mut args = Arguments {
            transports: vec![TransportKind::Usb, TransportKind::Usb],
            ..linux()
        };
        assert!(resolve(&args, &ConfigValues::default()).is_ok());
        args.transports = vec![TransportKind::Usb, TransportKind::Lp, TransportKind::Usb];
        assert_eq!(
            err(&args),
            ValidationError::TransportsExclusive(Platform::Linux)
        );
    }

    #[test]
    fn v8_bluetooth_options() {
        let args = given(&[OptionId::Model, OptionId::BtChannel]);
        assert_eq!(
            err(&args),
            ValidationError::RequiresBluetooth(OptionId::BtChannel, Platform::Linux)
        );
        assert_eq!(
            err(&args).to_string(),
            "Option --bt-channel requires --bt-address"
        );
        // transport from the configuration counts (FR-CFG-04)
        let config = ConfigValues {
            transport: Some(TransportKind::Bluetooth),
            bt_address: Some("EC:79:49:12:34:56".into()),
            ..ConfigValues::default()
        };
        let mut args = given(&[OptionId::BtChannel]);
        args.bt_channel = Some(BtChannel::Fixed(3));
        let request = resolve(&args, &config).unwrap();
        let Action::Print(OutputTarget::Printer(PrinterTarget::Bluetooth {
            channel, model, ..
        })) = request.action
        else {
            panic!("expected bluetooth: {:?}", request.action);
        };
        let model = model.map(|model| model.name);
        assert_eq!((channel, model), (BtChannel::Fixed(3), Some("PT-P710BT")));
        // FR-BT-03, Q-63: without -N and bt-channel the channel is searched (auto)
        let channel_of = |config: &ConfigValues| {
            let request = resolve(&given(&[]), config).unwrap();
            let Action::Print(OutputTarget::Printer(PrinterTarget::Bluetooth { channel, .. })) =
                request.action
            else {
                panic!("expected bluetooth: {:?}", request.action);
            };
            channel
        };
        assert_eq!(channel_of(&config), BtChannel::Auto);
        // a channel number from the configuration file skips the search
        let config = ConfigValues {
            bt_channel: Some(BtChannel::Fixed(2)),
            ..config
        };
        assert_eq!(channel_of(&config), BtChannel::Fixed(2));
    }

    #[test]
    fn v9_lp_options() {
        let args = given(&[OptionId::LpOptions]);
        assert_eq!(err(&args).to_string(), "Option --lp-options requires --lp");
    }

    #[test]
    fn fr_lp_02_options_are_split_like_a_shell() {
        let mut args = given(&[OptionId::Lp, OptionId::LpOptions]);
        args.transports = vec![TransportKind::Lp];
        let target =
            |args: &Arguments| match resolve(args, &ConfigValues::default()).unwrap().action {
                Action::Print(OutputTarget::Lp(lp)) => lp.options,
                other => panic!("expected lp: {other:?}"),
            };
        args.lp_options = Some(r#"-d "Label Printer" -o media=Custom.24x100mm a\ b"#.into());
        assert_eq!(
            target(&args),
            ["-d", "Label Printer", "-o", "media=Custom.24x100mm", "a b"]
        );
        args.lp_options = Some(String::new());
        assert_eq!(target(&args), Vec::<String>::new());
        // Q-66: an unclosed quote is an error.
        args.lp_options = Some("-d 'Label".into());
        assert_eq!(
            err(&args).to_string(),
            "invalid value for --lp-options: '-d 'Label'"
        );
    }

    #[test]
    fn v10_not_with_lp() {
        let mut args = given(&[OptionId::Lp, OptionId::Chain, OptionId::Timeout]);
        args.transports = vec![TransportKind::Lp];
        assert_eq!(
            err(&args).to_string(),
            "Option --chain can't be used with --lp"
        );
    }

    /// `--tape-width` with the preview (FR-OUT-02, FR-PRV-01, Q-190).
    fn tape(value: &str) -> Arguments {
        Arguments {
            tape_width: crate::tape_of_width(value),
            preview: Some(true),
            ..given(&[OptionId::TapeWidth, OptionId::Preview])
        }
    }

    #[test]
    fn q_190_model_of_tape_width() {
        let name =
            |args: &Arguments, config: &ConfigValues| match resolve(args, config).unwrap().action {
                Action::Preview(WidthSource::Tape { tape, model }) => (tape.status_mm, model.name),
                other => panic!("{other:?}"),
            };
        let mut args = tape("12");
        assert_eq!(name(&args, &ConfigValues::default()), (12, "PT-P710BT"));
        // the transport of the file has no effect, its model is the default of --model
        let config = ConfigValues {
            transport: Some(TransportKind::Lp),
            model: Some("PT-P900".into()),
            ..ConfigValues::default()
        };
        assert_eq!(name(&args, &config), (12, "PT-P900"));
        args.model = Some("PT-E560BT".into());
        args.given.insert(OptionId::Model);
        assert_eq!(name(&args, &config), (12, "PT-E560BT"));
    }

    #[test]
    fn v43_wide_tape() {
        let mut args = tape("36");
        assert_eq!(
            err(&args).to_string(),
            "a tape of 36 mm does not fit PT-P710BT, use --model"
        );
        args.model = Some("PT-P900".into());
        args.given.insert(OptionId::Model);
        assert!(resolve(&args, &ConfigValues::default()).is_ok());
        // a narrower print head prints less of an 18 mm tape, as with a printer
        let mut args = tape("18");
        args.model = Some("PT-2300".into());
        args.given.insert(OptionId::Model);
        assert!(resolve(&args, &ConfigValues::default()).is_ok());
    }

    #[test]
    fn q_199_margin_of_the_file_only_when_printing() {
        let config = ConfigValues {
            margin: Some(Ends::both(Length::mm(5))),
            ..ConfigValues::default()
        };
        let margin = |args: &Arguments| resolve(args, &config).unwrap().settings.margin;
        // the preview shows what would be printed
        assert_eq!(margin(&tape("12")), config.margin);
        let mut png = tape("12");
        png.write_png = Some("x.png".into());
        assert_eq!(margin(&png), None);
        assert_eq!(margin(&linux()), config.margin);
    }

    #[test]
    fn v11_force_tape_width_with_transport() {
        let mut args = given(&[OptionId::ForceTapeWidth, OptionId::WritePng, OptionId::Usb]);
        args.force_tape_width = Some(76);
        args.write_png = Some("x.png".into());
        args.transports = vec![TransportKind::Usb];
        assert_eq!(
            err(&args),
            ValidationError::TapeWidthWithTransport(OptionId::ForceTapeWidth, Platform::Linux)
        );
    }

    #[test]
    fn v11_force_tape_width_with_transport_from_config() {
        let mut args = given(&[OptionId::ForceTapeWidth, OptionId::WritePng]);
        args.force_tape_width = Some(76);
        args.write_png = Some("x.png".into());
        assert!(resolve(&args, &ConfigValues::default()).is_ok());
        let config = ConfigValues {
            transport: Some(TransportKind::Usb),
            ..ConfigValues::default()
        };
        // without effect since M13.3 (Q-190)
        assert!(resolve(&args, &config).is_ok());
    }

    #[test]
    fn v12_bluetooth_address() {
        assert!(is_valid_bluetooth_address("EC:79:49:12:34:56"));
        assert!(is_valid_bluetooth_address("ec:79:49:12:34:5f"));
        for bad in [
            "EC:79:49:12:34",
            "EC-79-49-12-34-56",
            "EC:79:49:12:34:5G",
            "EC:79:49:12:34:567",
        ] {
            assert!(!is_valid_bluetooth_address(bad), "{bad}");
        }
        let mut args = given(&[OptionId::BtAddress]);
        args.transports = vec![TransportKind::Bluetooth];
        args.bt_address = Some("nope".into());
        assert_eq!(err(&args).to_string(), "invalid bluetooth address 'nope'");
    }

    #[test]
    fn fr_ext_16_the_paired_printer() {
        let target = |address: Option<&str>, model: Option<&str>, config: &ConfigValues| {
            let mut args = given(&[OptionId::BtAddress]);
            args.transports = vec![TransportKind::Bluetooth];
            args.bt_address = address.map(Into::into);
            args.model = model.map(Into::into);
            match resolve(&args, config).unwrap().action {
                Action::Print(OutputTarget::Printer(PrinterTarget::Bluetooth {
                    address,
                    model,
                    ..
                })) => (address, model.map(|model| model.name)),
                other => panic!("expected bluetooth: {other:?}"),
            }
        };
        let none = ConfigValues::default();
        let file = ConfigValues {
            bt_address: Some("EC:79:49:12:34:56".into()),
            ..ConfigValues::default()
        };
        let fixed = |address: &str| BtAddress::Fixed(address.into());
        assert_eq!(target(Some("auto"), None, &none), (BtAddress::Auto, None));
        // `auto` replaces the address of the file, an address replaces `auto` of the file
        assert_eq!(target(Some("auto"), None, &file), (BtAddress::Auto, None));
        let auto = ConfigValues {
            bt_address: Some("auto".into()),
            model: Some("PT-P750W".into()),
            ..ConfigValues::default()
        };
        assert_eq!(
            target(Some("EC:79:49:00:00:01"), None, &auto),
            (fixed("EC:79:49:00:00:01"), Some("PT-P750W"))
        );
        // a model given, also in the file, takes precedence over the device name
        assert_eq!(
            target(None, None, &auto),
            (BtAddress::Auto, Some("PT-P750W"))
        );
        assert_eq!(
            target(Some("auto"), Some("PT-P900"), &auto),
            (BtAddress::Auto, Some("PT-P900"))
        );
        // without `auto` the model is as before (FR-BT-02)
        assert_eq!(
            target(None, None, &file),
            (fixed("EC:79:49:12:34:56"), Some("PT-P710BT"))
        );
    }

    #[test]
    fn v13_unknown_model() {
        let mut args = given(&[OptionId::BtAddress, OptionId::Model]);
        args.transports = vec![TransportKind::Bluetooth];
        args.bt_address = Some("EC:79:49:12:34:56".into());
        args.model = Some("PT-P700 (PLite Mode)".into());
        assert_eq!(
            err(&args).to_string(),
            "unknown printer model 'PT-P700 (PLite Mode)' (see --list-supported)"
        );
        args.model = Some("pt-p750w".into());
        assert!(resolve(&args, &ConfigValues::default()).is_ok());
    }

    #[test]
    fn v21_v22_margin() {
        for (margin, ok) in [
            (Length::mm(1), false),
            (Length::mm(2), true),
            (Length::CentiMm(199), false),
            (Length::CentiMm(12_700), true),
            (Length::CentiMm(12_701), false),
            (Length::mm(0), false),
            (Length::Px(13), false),
            (Length::Px(14), true),
            (Length::Px(900), true),
            (Length::Px(901), false),
        ] {
            let args = Arguments {
                margin: Some(Ends::both(margin)),
                ..given(&[OptionId::Margin])
            };
            assert_eq!(
                resolve(&args, &ConfigValues::default()).is_ok(),
                ok,
                "{margin}"
            );
        }
        let args = Arguments {
            margin: Some(Ends::both(Length::mm(5))),
            write_png: Some("x.png".into()),
            ..given(&[OptionId::Margin, OptionId::WritePng])
        };
        // columns of the PNG (Q-191 (4))
        assert_eq!(
            resolve(&args, &ConfigValues::default())
                .unwrap()
                .settings
                .margin,
            args.margin
        );
        let args = Arguments {
            margin: Some(Ends::both(Length::mm(5))),
            transports: vec![TransportKind::Lp],
            ..given(&[OptionId::Margin, OptionId::Lp])
        };
        assert_eq!(err(&args), ValidationError::MarginWithLp);
        let args = Arguments {
            margin: Some(Ends::both(Length::mm(5))),
            ..given(&[OptionId::Margin])
        };
        assert_eq!(
            resolve(&args, &ConfigValues::default())
                .unwrap()
                .settings
                .margin,
            Some(Ends::both(Length::mm(5)))
        );
        // Q-94: the margin of the configuration file applies when printing, else it is ignored.
        let config = ConfigValues {
            margin: Some(Ends::both(Length::Px(20))),
            ..ConfigValues::default()
        };
        let margin = |args: &Arguments| resolve(args, &config).unwrap().settings.margin;
        assert_eq!(margin(&linux()), Some(Ends::both(Length::Px(20))));
        let png = Arguments {
            write_png: Some("x.png".into()),
            ..linux()
        };
        assert_eq!(margin(&png), None);
        let args = Arguments {
            margin: Some(Ends::both(Length::mm(3))),
            ..given(&[OptionId::Margin])
        };
        assert_eq!(margin(&args), Some(Ends::both(Length::mm(3))));
        // Q-142: both values are checked
        for (first, second, ok) in [
            (Length::mm(3), Length::mm(10), true),
            (Length::mm(3), Length::mm(1), false),
            (Length::Px(13), Length::mm(3), false),
        ] {
            let args = Arguments {
                margin: Some(Ends { first, second }),
                ..given(&[OptionId::Margin])
            };
            assert_eq!(
                resolve(&args, &ConfigValues::default()).is_ok(),
                ok,
                "{first}:{second}"
            );
        }
    }

    #[test]
    fn v27_pad_range() {
        for (pad, ok) in [
            (Length::CentiMm(10), true),
            (Length::CentiMm(9), false),
            (Length::mm(100), true),
            (Length::CentiMm(10_001), false),
            (Length::Px(1), true),
            (Length::Px(0), false),
            (Length::Px(1000), true),
            (Length::Px(1001), false),
        ] {
            let args = Arguments {
                jobs: vec![Job::Pad(pad)],
                ..linux()
            };
            let result = resolve(&args, &ConfigValues::default());
            assert_eq!(result.is_ok(), ok, "{pad}");
            if !ok {
                assert_eq!(result.unwrap_err(), ValidationError::PadOutOfRange);
            }
        }
    }

    #[test]
    fn v35_vline_range() {
        for (line, ok) in [
            (Length::CentiMm(10), true),
            (Length::CentiMm(9), false),
            (Length::mm(100), true),
            (Length::CentiMm(10_001), false),
            (Length::Px(1), true),
            (Length::Px(0), false),
            (Length::Px(1000), true),
            (Length::Px(1001), false),
        ] {
            let args = Arguments {
                jobs: vec![Job::VLine(line)],
                ..linux()
            };
            let result = resolve(&args, &ConfigValues::default());
            assert_eq!(result.is_ok(), ok, "{line}");
            if !ok {
                assert_eq!(result.unwrap_err(), ValidationError::VLineOutOfRange);
            }
        }
    }

    #[test]
    fn fr_cli_11_config_and_no_config() {
        let args = Arguments {
            config_file: Some("x.toml".into()),
            no_config: true,
            ..linux()
        };
        assert_eq!(err(&args), ValidationError::ConfigAndNoConfig);
    }

    #[test]
    fn fr_cfg_03_command_line_wins() {
        let config = ConfigValues {
            font: Some("DejaVu Sans".into()),
            markdown: Some(true),
            copies: Some(3),
            ..ConfigValues::default()
        };
        let args = Arguments {
            markdown: Some(false),
            copies: Some(2),
            ..linux()
        };
        let settings = resolve(&args, &config).unwrap().settings;
        assert_eq!(settings.font, "DejaVu Sans");
        assert!(!settings.markdown);
        assert_eq!(settings.copies, 2);
    }

    #[test]
    fn fr_out_02_png_width_sources() {
        let args = Arguments {
            write_png: Some("x.png".into()),
            ..linux()
        };
        assert_eq!(
            resolve(&args, &ConfigValues::default()).unwrap().action,
            Action::WritePng {
                path: "x.png".into(),
                width: WidthSource::Printer(PrinterTarget::Usb)
            }
        );
        let args = Arguments {
            write_png: Some("x.png".into()),
            transports: vec![TransportKind::Lp],
            ..linux()
        };
        let Action::WritePng {
            width: WidthSource::Lp(lp),
            ..
        } = resolve(&args, &ConfigValues::default()).unwrap().action
        else {
            panic!("expected lp width");
        };
        assert_eq!((lp.dpi, lp.width_px), (203, 203));
    }

    #[test]
    fn v25_hidden_options_per_platform() {
        let mut args = given(&[OptionId::BtAddress]);
        args.transports = vec![TransportKind::Bluetooth];
        args.bt_address = Some("EC:79:49:12:34:56".into());
        assert!(resolve(&args, &ConfigValues::default()).is_ok());
        for platform in [Platform::Windows, Platform::MacOs] {
            args.platform = platform;
            let error = err(&args);
            assert_eq!(error.id(), "V25");
            assert_eq!(
                error.to_string(),
                "Option --bt-address is not supported on this platform"
            );
        }
        let mut args = given(&[OptionId::Lp]);
        args.transports = vec![TransportKind::Lp];
        args.platform = Platform::Windows;
        assert_eq!(err(&args), ValidationError::NotSupported(OptionId::Lp));
        args.platform = Platform::MacOs;
        assert!(resolve(&args, &ConfigValues::default()).is_ok());
        // V25 comes before every other rule (here V1)
        let mut args = given(&[OptionId::BtPort, OptionId::ForceTapeWidth]);
        args.force_tape_width = Some(76);
        assert_eq!(err(&args), ValidationError::NotSupported(OptionId::BtPort));
    }

    #[test]
    fn fr_plt_02_bluetooth_port() {
        let mut args = given(&[OptionId::BtPort, OptionId::Model]);
        args.platform = Platform::Windows;
        args.transports = vec![TransportKind::Bluetooth];
        args.bt_port = Some("COM5".into());
        args.model = Some("pt-p710bt".into());
        let request = resolve(&args, &ConfigValues::default()).unwrap();
        let Action::Print(OutputTarget::Printer(PrinterTarget::BluetoothPort { port, model })) =
            request.action
        else {
            panic!("expected a bluetooth port: {:?}", request.action);
        };
        assert_eq!((port.as_str(), model.name), ("COM5", "PT-P710BT"));
        // the port from the configuration file
        let mut args = given(&[]);
        args.platform = Platform::MacOs;
        let config = ConfigValues {
            transport: Some(TransportKind::Bluetooth),
            bt_port: Some("/dev/cu.PT-P710BT".into()),
            ..ConfigValues::default()
        };
        assert!(resolve(&args, &config).is_ok());
    }

    #[test]
    fn v7_v8_v11_messages_name_the_platform_options() {
        let mut args = given(&[OptionId::Usb, OptionId::BtPort, OptionId::Model]);
        args.transports = vec![TransportKind::Usb, TransportKind::Bluetooth];
        args.platform = Platform::Windows;
        assert_eq!(
            err(&args).to_string(),
            "Options --usb and --bt-port are mutually exclusive"
        );
        args.platform = Platform::MacOs;
        assert_eq!(
            err(&args).to_string(),
            "Options --usb, --bt-port and --lp are mutually exclusive"
        );
        let mut args = given(&[OptionId::Model]);
        args.platform = Platform::MacOs;
        assert_eq!(err(&args).to_string(), "Option --model requires --bt-port");
        let error =
            ValidationError::TapeWidthWithTransport(OptionId::ForceTapeWidth, Platform::Windows);
        assert_eq!(
            error.to_string(),
            "Option --force-tape-width can't be used with --usb or --bt-port"
        );
    }
}
