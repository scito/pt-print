// SPDX-License-Identifier: GPL-3.0-only
//! What the user gave on the command line (or in the GUI), before the rules are applied.

use std::collections::BTreeSet;
use std::path::PathBuf;

use pt_print_protocol::{TAPES, TapeInfo};
use pt_print_render::{Ends, Job, Length, QrEcc};

use crate::platform::Platform;
use crate::records::Sequence;
use crate::request::BtChannel;
use crate::table::DataFile;
use crate::text_file::TextFile;

/// The tape of `--tape-width`: its width in mm or cm as a length of FR-CLI-13 (FR-OUT-02, Q-190).
/// The 3.5 mm tape is the one the status calls 4 mm.
pub fn tape_of_width(value: &str) -> Option<&'static TapeInfo> {
    let Some(Length::CentiMm(width)) = Length::parse(value) else {
        return None;
    };
    TAPES.iter().find(|tape| match tape.status_mm {
        4 => width == 350,
        mm => width == u32::from(mm) * 100,
    })
}

/// The values of `--tape-width` and `--require-tape` in mm (FR-OUT-02, FR-EXT-12).
pub fn tape_widths() -> impl Iterator<Item = String> {
    TAPES.iter().map(|tape| match tape.status_mm {
        4 => "3.5".to_owned(),
        mm => mm.to_string(),
    })
}

/// Every option (and the positional text) that can be given; used for the combination rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[allow(missing_docs)]
pub enum OptionId {
    Debug,
    NoDebug,
    /// `-q` (FR-CLI-12).
    Quiet,
    NoQuiet,
    /// `-f` (FR-CLI-14).
    Force,
    Font,
    CodeFont,
    SymbolFonts,
    FontSize,
    FontMargin,
    /// `--text-threshold` (FR-TXT-06).
    TextThreshold,
    WritePng,
    ForceTapeWidth,
    /// `--tape-width`.
    TapeWidth,
    /// `--require-tape` (FR-EXT-10).
    RequireTape,
    Copies,
    /// `--sequence` (FR-EXT-08).
    Sequence,
    /// `--data` (FR-EXT-09).
    Data,
    Timeout,
    Text,
    /// A positional argument (text, image or text file, FR-CLI-01).
    Positional,
    /// `--text-file` (FR-TXT-08).
    TextFile,
    Newline,
    Image,
    ImageScaled,
    Cutmark,
    Pad,
    VLine,
    /// `--overlay`
    Overlay,
    /// `-Q` (FR-QR-01).
    QrCode,
    /// `--draw-svg-path` (FR-EXT-06, M12.6).
    DrawSvgPath,
    /// `--draw-viewbox` (FR-EXT-06, M12.6).
    DrawViewBox,
    /// `--draw-stroke` (FR-EXT-06, M12.6).
    DrawStroke,
    /// `--image-threshold` (FR-EXT-11).
    ImageThreshold,
    /// `--dither` (FR-EXT-11).
    Dither,
    /// `--no-dither` (FR-EXT-11).
    NoDither,
    /// `--draw-fill` (FR-EXT-06, M12.6).
    DrawFill,
    /// `--no-draw-fill` (FR-EXT-06, M12.6).
    NoDrawFill,
    /// `--qr-ecc` (FR-QR-01).
    QrEcc,
    Markdown,
    NoMarkdown,
    Middlemark,
    NoMiddlemark,
    Cut,
    Chain,
    NoChain,
    AutoCut,
    NoAutoCut,
    Margin,
    /// `--cut-every` (FR-OUT-05).
    CutEvery,
    /// `--multi-label` (FR-CLI-03, Q-194).
    MultiLabel,
    NoMultiLabel,
    /// `--mirror` (FR-OUT-04).
    Mirror,
    NoMirror,
    /// `--high-resolution` (FR-PRN-07).
    HighResolution,
    NoHighResolution,
    /// `--compress` (FR-PRN-08).
    Compress,
    NoCompress,
    /// `--usb-serial` (FR-EXT-02).
    UsbSerial,
    /// `--halfcut` (FR-PRN-09).
    Halfcut,
    NoHalfcut,
    /// `--full-width` (FR-OUT-08).
    FullWidth,
    NoFullWidth,
    /// `--latex` (FR-TEX, M12.5).
    Latex,
    /// `--no-latex` (FR-TEX, M12.5).
    NoLatex,
    /// `--compensate-cut` (FR-PRN-10).
    CompensateCut,
    NoCompensateCut,
    Align,
    /// `--valign` (FR-TXT-07).
    VAlign,
    /// `--line-distribution` (FR-TXT-07).
    LineDistribution,
    /// `--line-spacing` (FR-TXT-07).
    LineSpacing,
    /// `--line-gap` (FR-TXT-07).
    LineGap,
    /// `--ligatures` (FR-TXT-06, M13.8).
    Ligatures,
    /// `--direction` (FR-EXT-18).
    Direction,
    /// `--vbox` (FR-TXT-07, M11.3).
    VBox,
    /// `--tight-lines` (FR-TXT-07, M11.6).
    TightLines,
    /// `--no-tight-lines` (FR-TXT-07, M11.6).
    NoTightLines,
    /// `--max-length` (FR-LAY-02, M11.7).
    MaxLen,
    /// `--max-font-size` (FR-LAY-03, M11.7).
    MaxFontSize,
    /// `--min-font-size` (FR-LAY-03, M11.7).
    MinFontSize,
    /// `--fixed-length` (FR-LAY-04, M11.8).
    FixedLen,
    /// `-W` (FR-LAY-05, M11.9).
    Wrap,
    /// `--no-wrap` (FR-LAY-05, M11.9).
    NoWrap,
    /// `-r` (FR-LAY-06, M11.10).
    Rotate,
    /// `--no-rotate` (FR-LAY-06, M11.10).
    NoRotate,
    /// `--rotate-repeat` (FR-LAY-07, M11.10).
    RotateRepeat,
    /// `--no-rotate-repeat` (FR-LAY-07, M11.10).
    NoRotateRepeat,
    /// `--angle` (FR-LAY-06, M11.10).
    Angle,
    /// `-F` (FR-LAY-08, M11.11).
    Flag,
    /// `--no-flag` (FR-LAY-08, M11.11).
    NoFlag,
    /// `--fold-marks` (FR-LAY-08, M11.11).
    FoldMarks,
    /// `--no-fold-marks` (FR-LAY-08, M11.11).
    NoFoldMarks,
    /// `--cable-diameter` (FR-LAY-08, M11.11).
    CableDiameter,
    /// `--invert` (FR-OUT-07, M12.2).
    Invert,
    /// `--no-invert` (FR-OUT-07, M12.2).
    NoInvert,
    /// `--frame` (FR-OUT-09, M12.7).
    Frame,
    /// `--no-frame` (FR-OUT-09, M12.7).
    NoFrame,
    /// `--frame-stroke` (FR-OUT-09, M12.7).
    FrameStroke,
    /// `--vertical` (FR-LAY-09, M12.4).
    Vertical,
    /// `--no-vertical` (FR-LAY-09, M12.4).
    NoVertical,
    /// `--column-gap` (FR-LAY-09, M12.4).
    ColumnGap,
    /// `--vmargin` (FR-OUT-06, M11.5).
    VMargin,
    /// `--measure-extra` (Q-141).
    MeasureExtra,
    Info,
    Usb,
    BtAddress,
    BtChannel,
    /// `--bt-port` (Windows, macOS; FR-PLT-02).
    BtPort,
    Model,
    Lp,
    LpDpi,
    LpWidthPx,
    LpOptions,
    Preview,
    NoPreview,
    Config,
    NoConfig,
    /// `--list-ports` (Windows, macOS; FR-PLT-02, Q-90).
    ListPorts,
    /// `--list-bluetooth` (Linux; FR-EXT-14).
    ListBluetooth,
}

impl OptionId {
    /// The long option name without `--` as used in messages (positional: `text`).
    #[allow(clippy::too_many_lines)]
    pub fn long(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::NoDebug => "no-debug",
            Self::Quiet => "quiet",
            Self::NoQuiet => "no-quiet",
            Self::Force => "force",
            Self::Font => "font",
            Self::CodeFont => "code-font",
            Self::SymbolFonts => "symbol-fonts",
            Self::FontSize => "font-size",
            Self::FontMargin => "font-margin",
            Self::TextThreshold => "text-threshold",
            Self::WritePng => "write-png",
            Self::ForceTapeWidth => "force-tape-width",
            Self::TapeWidth => "tape-width",
            Self::RequireTape => "require-tape",
            Self::Copies => "copies",
            Self::Sequence => "sequence",
            Self::Data => "data",
            Self::Timeout => "timeout",
            Self::Text | Self::Positional => "text",
            Self::TextFile => "text-file",
            Self::Newline => "newline",
            Self::Image => "image",
            Self::ImageScaled => "image-scaled",
            Self::Cutmark => "cutmark",
            Self::Pad => "pad",
            Self::VLine => "vline",
            Self::Overlay => "overlay",
            Self::QrCode => "qrcode",
            Self::DrawSvgPath => "draw-svg-path",
            Self::DrawViewBox => "draw-viewbox",
            Self::DrawStroke => "draw-stroke",
            Self::ImageThreshold => "image-threshold",
            Self::Dither => "dither",
            Self::NoDither => "no-dither",
            Self::DrawFill => "draw-fill",
            Self::NoDrawFill => "no-draw-fill",
            Self::QrEcc => "qr-ecc",
            Self::Markdown => "markdown",
            Self::NoMarkdown => "no-markdown",
            Self::Latex => "latex",
            Self::NoLatex => "no-latex",
            Self::Middlemark => "middlemark",
            Self::NoMiddlemark => "no-middlemark",
            Self::Cut => "cut",
            Self::Chain => "chain",
            Self::NoChain => "no-chain",
            Self::AutoCut => "auto-cut",
            Self::NoAutoCut => "no-auto-cut",
            Self::Margin => "margin",
            Self::CutEvery => "cut-every",
            Self::MultiLabel => "multi-label",
            Self::NoMultiLabel => "no-multi-label",
            Self::Mirror => "mirror",
            Self::NoMirror => "no-mirror",
            Self::HighResolution => "high-resolution",
            Self::NoHighResolution => "no-high-resolution",
            Self::Compress => "compress",
            Self::NoCompress => "no-compress",
            Self::UsbSerial => "usb-serial",
            Self::Halfcut => "halfcut",
            Self::NoHalfcut => "no-halfcut",
            Self::FullWidth => "full-width",
            Self::NoFullWidth => "no-full-width",
            Self::CompensateCut => "compensate-cut",
            Self::NoCompensateCut => "no-compensate-cut",
            Self::Align => "align",
            Self::VAlign => "valign",
            Self::LineDistribution => "line-distribution",
            Self::LineSpacing => "line-spacing",
            Self::LineGap => "line-gap",
            Self::Ligatures => "ligatures",
            Self::Direction => "direction",
            Self::VBox => "vbox",
            Self::TightLines => "tight-lines",
            Self::NoTightLines => "no-tight-lines",
            Self::MaxLen => "max-length",
            Self::MaxFontSize => "max-font-size",
            Self::MinFontSize => "min-font-size",
            Self::FixedLen => "fixed-length",
            Self::Wrap => "wrap",
            Self::NoWrap => "no-wrap",
            Self::Rotate => "rotate",
            Self::NoRotate => "no-rotate",
            Self::RotateRepeat => "rotate-repeat",
            Self::NoRotateRepeat => "no-rotate-repeat",
            Self::Angle => "angle",
            Self::Flag => "flag",
            Self::NoFlag => "no-flag",
            Self::FoldMarks => "fold-marks",
            Self::NoFoldMarks => "no-fold-marks",
            Self::CableDiameter => "cable-diameter",
            Self::Invert => "invert",
            Self::NoInvert => "no-invert",
            Self::Frame => "frame",
            Self::NoFrame => "no-frame",
            Self::FrameStroke => "frame-stroke",
            Self::Vertical => "vertical",
            Self::NoVertical => "no-vertical",
            Self::ColumnGap => "column-gap",
            Self::VMargin => "vmargin",
            Self::MeasureExtra => "measure-extra",
            Self::Info => "info",
            Self::Usb => "usb",
            Self::BtAddress => "bt-address",
            Self::BtChannel => "bt-channel",
            Self::BtPort => "bt-port",
            Self::Model => "model",
            Self::Lp => "lp",
            Self::LpDpi => "lp-dpi",
            Self::LpWidthPx => "lp-width-px",
            Self::LpOptions => "lp-options",
            Self::Preview => "preview",
            Self::NoPreview => "no-preview",
            Self::Config => "config",
            Self::NoConfig => "no-config",
            Self::ListPorts => "list-ports",
            Self::ListBluetooth => "list-bluetooth",
        }
    }
}

/// Output transport (FR-CLI-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    /// USB (`-U`, default).
    Usb,
    /// Bluetooth: RFCOMM (`-B`, Linux) or serial port (`--bt-port`, Windows, macOS).
    Bluetooth,
    /// CUPS via `lp` (`-L`).
    Lp,
}

/// Everything given on the command line, syntactically valid, before the rules are applied.
///
/// `None` means "not given"; the value then comes from the configuration file or the default.
/// Switches are `Some(true)` for e.g. `-m` and `Some(false)` for `--no-markdown` (last one wins).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Arguments {
    /// Every option that was given at least once (for V25 and messages).
    pub given: BTreeSet<OptionId>,
    /// The print commands in order (FR-CLI-03), see [`crate::JobListBuilder`].
    pub jobs: Vec<Job>,
    /// The text blocks from files and stdin in order (FR-TXT-08, FR-CLI-01); read by
    /// [`crate::prepare`].
    pub text_files: Vec<TextFile>,
    /// Whether stdin is a terminal (V41).
    pub stdin_is_terminal: bool,
    /// `--measure-extra` (Q-141).
    pub measure_extra: Option<String>,
    /// `--text-threshold`, 1–100 (FR-TXT-06).
    pub text_threshold: Option<u8>,
    /// `-w`.
    pub write_png: Option<PathBuf>,
    /// `--force-tape-width`, ≥ 1 (Q-53, Q-96).
    pub force_tape_width: Option<u32>,
    /// `--tape-width` (FR-OUT-02, Q-190).
    pub tape_width: Option<&'static TapeInfo>,
    /// `--require-tape`.
    pub require_tape: Option<&'static TapeInfo>,
    /// `--copies`, ≥ 1 (Q-96).
    pub copies: Option<u32>,
    /// `--sequence` (FR-EXT-08).
    pub sequence: Option<Sequence>,
    /// `--data` (FR-EXT-09); read by [`crate::prepare`].
    pub data: Option<DataFile>,
    /// `--timeout`, ≥ 0 (Q-96).
    pub timeout: Option<u32>,
    /// `-m` / `--no-markdown`.
    pub markdown: Option<bool>,
    /// `--latex` / `--no-latex` (FR-TEX).
    pub latex: Option<bool>,
    /// `-M` / `--no-middlemark`.
    pub middlemark: Option<bool>,
    /// `--qr-ecc` (FR-QR-01).
    pub qr_ecc: Option<QrEcc>,
    /// `--chain` / `--no-chain`.
    pub chain: Option<bool>,
    /// `--auto-cut` / `--no-auto-cut` (alias `--precut`).
    pub auto_cut: Option<bool>,
    /// `--cut-every`, 0–99 (FR-OUT-05).
    pub cut_every: Option<u32>,
    /// `--multi-label` / `--no-multi-label` (FR-CLI-03, Q-194).
    pub multi_label: Option<bool>,
    /// The first setting between a text block and its `-n`, see
    /// [`crate::JobListBuilder::setting_inside_block`] (V26).
    pub setting_inside_block: Option<&'static str>,
    /// `--mirror` / `--no-mirror` (FR-OUT-04).
    pub mirror: Option<bool>,
    /// `--high-resolution` / `--no-high-resolution` (FR-PRN-07).
    pub high_resolution: Option<bool>,
    /// `--compress` / `--no-compress` (FR-PRN-08).
    pub compress: Option<bool>,
    /// `--halfcut` / `--no-halfcut` (FR-PRN-09).
    pub halfcut: Option<bool>,
    /// `--full-width` / `--no-full-width` (FR-OUT-08).
    pub full_width: Option<bool>,
    /// `--compensate-cut` / `--no-compensate-cut` (FR-PRN-10).
    pub compensate_cut: Option<bool>,
    /// `-P` / `--no-preview`.
    pub preview: Option<bool>,
    /// `--debug` / `--no-debug`.
    pub debug: Option<bool>,
    /// `-q`/`--no-quiet` (FR-CLI-12).
    pub quiet: Option<bool>,
    /// `-v` (FR-EXT-19, no configuration key).
    pub verbose: bool,
    /// `-f` (FR-CLI-14, no configuration key).
    pub force: bool,
    /// `-C`.
    pub cut: bool,
    /// Positions of `-C` between print commands: the number of jobs before each (Q-92).
    pub cuts: Vec<usize>,
    /// `--info`.
    pub info: bool,
    /// `--margin` in mm or px (Q-94; range check V21).
    pub margin: Option<Ends>,
    /// Every transport option given (`-U`, `-B`, `-L`), for V7; the last one is used.
    pub transports: Vec<TransportKind>,
    /// Address of `-B`.
    pub bt_address: Option<String>,
    /// `-N`: a number or `auto` (FR-BT-03).
    pub bt_channel: Option<BtChannel>,
    /// `--bt-port` (Windows, macOS; FR-PLT-02).
    pub bt_port: Option<String>,
    /// `--usb-serial` (FR-EXT-02); `None` also for `auto` (Q-207).
    pub usb_serial: Option<String>,
    /// `--model`.
    pub model: Option<String>,
    /// `--lp-dpi`.
    pub lp_dpi: Option<u32>,
    /// `--lp-width-px`.
    pub lp_width_px: Option<u32>,
    /// `--lp-options`.
    pub lp_options: Option<String>,
    /// `--config`.
    pub config_file: Option<PathBuf>,
    /// `--no-config`.
    pub no_config: bool,
    /// `--show-config` (FR-EXT-19).
    pub show_config: bool,
    /// The values of the command line for the keys of the configuration file, in command-line
    /// order, for `--show-config` (FR-EXT-19).
    pub config_given: Vec<(String, crate::GivenValue)>,
    /// The platform whose option set applies (chapter 18, V25).
    pub platform: Platform,
}

impl Arguments {
    /// Whether the option was given.
    pub fn has(&self, option: OptionId) -> bool {
        self.given.contains(&option)
    }

    /// The transport given on the command line (the last of `-U`, `-B`, `-L`).
    pub fn transport(&self) -> Option<TransportKind> {
        self.transports.last().copied()
    }
}
