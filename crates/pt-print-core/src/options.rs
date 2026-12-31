// SPDX-License-Identifier: GPL-3.0-only
//! The options of the command line and the keys of the configuration file (FR-CLI, FR-CFG-02): one
//! table that names every option once. The CLI and `--show-config` derive their lists from it.

use std::fmt;

use pt_print_render::{
    Angle, DEFAULT_IMAGE_THRESHOLD, DEFAULT_ROW_GAP, Direction, JobSettings, Ligatures,
    LineDistribution, MIN_FONT_SIZE, QrEcc, VAlign, VBox,
};
use toml::Value;

use crate::arguments::TransportKind;
use crate::request::{
    DEFAULT_CODE_FONT, DEFAULT_COPIES, DEFAULT_CUT_EVERY, DEFAULT_FONT, DEFAULT_LP_DPI,
    DEFAULT_LP_WIDTH_PX, DEFAULT_MODEL,
};

/// What the position of an option on the command line means (FR-CLI-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Adds something to the label, or cuts it, at its position.
    Content,
    /// Applies from its position on.
    Setting,
    /// Counts for the whole call, wherever it is.
    Global,
}

/// The default of a key of the configuration file, `None` if it has none (FR-EXT-19).
type KeyDefault = fn() -> Option<Value>;

/// `Id "name" Scope;` is an option, `Id "name" Scope = default;` also a key of the configuration
/// file. The keys are in the order of the README (FR-CFG-02).
macro_rules! options {
    ($($(#[$doc:meta])* $id:ident $name:literal $scope:ident $(= $default:expr)?;)*) => {
        /// Every option of the command line (and the positional text) and every key of the
        /// configuration file.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        #[allow(missing_docs)]
        pub enum OptionId {
            $($(#[$doc])* $id,)*
        }

        impl OptionId {
            /// All options and keys.
            pub const ALL: &'static [Self] = &[$(Self::$id),*];

            /// The long option name without `--` as used in messages (positional: `text`), which
            /// is also the key.
            pub const fn long(self) -> &'static str {
                match self {
                    $(Self::$id => $name,)*
                }
            }

            /// What the position of the option means.
            pub const fn scope(self) -> Scope {
                match self {
                    $(Self::$id => Scope::$scope,)*
                }
            }

            /// The default of the key, `None` if the option is no key.
            fn key_default(self) -> Option<KeyDefault> {
                match self {
                    $(Self::$id => options!(@key $($default)?),)*
                }
            }
        }
    };
    (@key) => { None };
    (@key $default:expr) => { Some($default) };
}

/// A switch that is off.
const OFF: KeyDefault = || Some(Value::Boolean(false));
/// The program chooses.
const AUTO: KeyDefault = || Some("auto".into());
/// No limit.
const NONE: KeyDefault = || Some("none".into());
/// No value: the key has no word for its default.
const UNSET: KeyDefault = || None;

options! {
    // content
    Text "text" Content;
    /// A positional argument (text, image or text file, FR-CLI-01).
    Positional "text" Content;
    /// `--text-file` (FR-TXT-08).
    TextFile "text-file" Content;
    Newline "newline" Content;
    Image "image" Content;
    ImageScaled "image-scaled" Content;
    /// `-Q` (FR-QR-01).
    QrCode "qrcode" Content;
    Pad "pad" Content;
    VLine "vline" Content;
    /// `--draw-svg-path` (FR-EXT-06, M12.6).
    DrawSvgPath "draw-svg-path" Content;
    /// `--draw-viewbox` (FR-EXT-06, M12.6).
    DrawViewBox "draw-viewbox" Setting;
    /// `--draw-stroke` (FR-EXT-06, M12.6).
    DrawStroke "draw-stroke" Setting;
    /// `--draw-fill` (FR-EXT-06, M12.6).
    DrawFill "draw-fill" Setting;
    /// `--no-draw-fill` (FR-EXT-06, M12.6).
    NoDrawFill "no-draw-fill" Setting;
    /// `--overlay` (FR-OUT-10).
    Overlay "overlay" Content;
    /// `--below` (FR-OUT-11).
    Below "below" Content;
    Cutmark "cutmark" Content;
    Cut "cut" Content;
    /// `--sequence` (FR-EXT-08).
    Sequence "sequence" Global;
    /// `--data` (FR-EXT-09).
    Data "data" Global;

    // text and label
    Font "font" Setting = || Some(DEFAULT_FONT.into());
    CodeFont "code-font" Setting = || Some(DEFAULT_CODE_FONT.into());
    /// `--symbol-fonts` (FR-TXT-03, Q-218).
    SymbolFonts "symbol-fonts" Setting = AUTO;
    /// `--ligatures` (FR-TXT-06, M13.8).
    Ligatures "ligatures" Setting = || Some(Ligatures::default().name().into());
    /// `--direction` (FR-EXT-18).
    Direction "direction" Setting = || Some(Direction::default().name().into());
    FontSize "font-size" Setting = AUTO;
    FontMargin "font-margin" Global;
    /// `--text-threshold` (FR-TXT-06).
    TextThreshold "text-threshold" Global = AUTO;
    /// `--image-threshold` (FR-EXT-11).
    ImageThreshold "image-threshold" Setting = || number(DEFAULT_IMAGE_THRESHOLD);
    /// `--dither` (FR-EXT-11).
    Dither "dither" Setting = OFF;
    /// `--no-dither` (FR-EXT-11).
    NoDither "no-dither" Setting;
    /// `--vmargin` (FR-OUT-06, M11.5).
    VMargin "vmargin" Setting = UNSET;
    /// `--row-gap` (FR-OUT-11).
    RowGap "row-gap" Setting = || Some(DEFAULT_ROW_GAP.to_string().into());
    /// `--invert` (FR-OUT-07, M12.2).
    Invert "invert" Setting = OFF;
    /// `--no-invert` (FR-OUT-07, M12.2).
    NoInvert "no-invert" Setting;
    /// `--frame` (FR-OUT-09, M12.7).
    Frame "frame" Setting = UNSET;
    /// `--no-frame` (FR-OUT-09, M12.7).
    NoFrame "no-frame" Setting;
    /// `--frame-stroke` (FR-OUT-09, M12.7).
    FrameStroke "frame-stroke" Setting;
    Align "align" Setting = UNSET;
    /// `--valign` (FR-TXT-07).
    VAlign "valign" Setting = || Some(VAlign::default().name().into());
    /// `--line-distribution` (FR-TXT-07).
    LineDistribution "line-distribution" Setting =
        || Some(LineDistribution::default().name().into());
    /// `--line-spacing` (FR-TXT-07).
    LineSpacing "line-spacing" Setting = AUTO;
    /// `--line-gap` (FR-TXT-07).
    LineGap "line-gap" Setting = AUTO;
    /// `--vbox` (FR-TXT-07, M11.3).
    VBox "vbox" Setting = || Some(VBox::default().name().into());
    /// `--tight-lines` (FR-TXT-07, M11.6).
    TightLines "tight-lines" Setting = OFF;
    /// `--no-tight-lines` (FR-TXT-07, M11.6).
    NoTightLines "no-tight-lines" Setting;
    /// `--max-length` (FR-LAY-02, M11.7).
    MaxLen "max-length" Setting = NONE;
    /// `--fixed-length` (FR-LAY-04, M11.8).
    FixedLen "fixed-length" Setting = NONE;
    /// `-W` (FR-LAY-05, M11.9).
    Wrap "wrap" Setting = OFF;
    /// `--no-wrap` (FR-LAY-05, M11.9).
    NoWrap "no-wrap" Setting;
    /// `-r` (FR-LAY-06, M11.10).
    Rotate "rotate" Setting = OFF;
    /// `--no-rotate` (FR-LAY-06, M11.10).
    NoRotate "no-rotate" Setting;
    /// `--rotate-repeat` (FR-LAY-07, M11.10).
    RotateRepeat "rotate-repeat" Setting = OFF;
    /// `--no-rotate-repeat` (FR-LAY-07, M11.10).
    NoRotateRepeat "no-rotate-repeat" Setting;
    /// `--angle` (FR-LAY-06, M11.10).
    Angle "angle" Setting = || number(Angle::default().degrees());
    /// `--vertical` (FR-LAY-09, M12.4).
    Vertical "vertical" Setting = OFF;
    /// `--no-vertical` (FR-LAY-09, M12.4).
    NoVertical "no-vertical" Setting;
    /// `--column-gap` (FR-LAY-09, M12.4).
    ColumnGap "column-gap" Setting = AUTO;
    /// `-F` (FR-LAY-08, M11.11).
    Flag "flag" Setting = OFF;
    /// `--no-flag` (FR-LAY-08, M11.11).
    NoFlag "no-flag" Setting;
    /// `--cable-diameter` (FR-LAY-08, M11.11).
    CableDiameter "cable-diameter" Setting = NONE;
    /// `--fold-marks` (FR-LAY-08, M11.11).
    FoldMarks "fold-marks" Setting = || Some(JobSettings::default().fold_marks.into());
    /// `--no-fold-marks` (FR-LAY-08, M11.11).
    NoFoldMarks "no-fold-marks" Setting;
    /// `--max-font-size` (FR-LAY-03, M11.7).
    MaxFontSize "max-font-size" Setting = NONE;
    /// `--min-font-size` (FR-LAY-03, M11.7).
    MinFontSize "min-font-size" Setting = || number(MIN_FONT_SIZE);
    /// `--measure-extra` (Q-141).
    MeasureExtra "measure-extra" Global = || Some("".into());
    /// `--qr-ecc` (FR-QR-01).
    QrEcc "qr-ecc" Global = || Some(QrEcc::default().name().into());
    Copies "copies" Global = || number(DEFAULT_COPIES);
    Timeout "timeout" Global = AUTO;
    Markdown "markdown" Global = OFF;
    NoMarkdown "no-markdown" Global;
    /// `--latex` (FR-TEX, M12.5).
    Latex "latex" Global = OFF;
    /// `--no-latex` (FR-TEX, M12.5).
    NoLatex "no-latex" Global;
    Middlemark "middlemark" Global = OFF;
    NoMiddlemark "no-middlemark" Global;

    // printing and cutting
    Chain "chain" Global = OFF;
    NoChain "no-chain" Global;
    AutoCut "auto-cut" Global = OFF;
    NoAutoCut "no-auto-cut" Global;
    /// `--cut-every` (FR-OUT-05).
    CutEvery "cut-every" Global = || number(DEFAULT_CUT_EVERY);
    /// `--halfcut` (FR-PRN-09).
    Halfcut "halfcut" Global = OFF;
    NoHalfcut "no-halfcut" Global;
    /// `--high-resolution` (FR-PRN-07).
    HighResolution "high-resolution" Global = OFF;
    NoHighResolution "no-high-resolution" Global;
    /// `--compress` (FR-PRN-08).
    Compress "compress" Global = OFF;
    NoCompress "no-compress" Global;
    /// `--mirror` (FR-OUT-04).
    Mirror "mirror" Global = OFF;
    NoMirror "no-mirror" Global;
    /// `--full-width` (FR-OUT-08).
    FullWidth "full-width" Global = OFF;
    NoFullWidth "no-full-width" Global;
    /// `--compensate-cut` (FR-PRN-10).
    CompensateCut "compensate-cut" Global = OFF;
    NoCompensateCut "no-compensate-cut" Global;
    /// `--multi-label` (FR-CLI-03, Q-194).
    MultiLabel "multi-label" Global = OFF;
    NoMultiLabel "no-multi-label" Global;

    // output, preview and messages
    Preview "preview" Global = OFF;
    NoPreview "no-preview" Global;
    WritePng "write-png" Global;
    /// `--tape-width` (FR-OUT-02).
    TapeWidth "tape-width" Global;
    ForceTapeWidth "force-tape-width" Global;
    /// `--require-tape` (FR-EXT-10).
    RequireTape "require-tape" Global;
    /// `-f` (FR-CLI-14).
    Force "force" Global;
    Debug "debug" Global = OFF;
    NoDebug "no-debug" Global;
    /// `-q` (FR-CLI-12).
    Quiet "quiet" Global = OFF;
    NoQuiet "no-quiet" Global;
    /// `-v` (FR-EXT-19).
    Verbose "verbose" Global;

    // printer connection
    /// Only a key: `-U`, `-B` and `-L` in one, see [`OptionId::is_option`].
    Transport "transport" Global = || Some(TransportKind::Usb.name().into());
    Usb "usb" Global;
    BtAddress "bt-address" Global = UNSET;
    BtChannel "bt-channel" Global = AUTO;
    /// `--bt-port` (Windows, macOS; FR-PLT-02).
    BtPort "bt-port" Global = UNSET;
    /// `--usb-serial` (FR-EXT-02).
    UsbSerial "usb-serial" Global = AUTO;
    Margin "margin" Global = AUTO;
    /// `--feed <n>`: `--margin <n>px` (Q-107).
    Feed "feed" Global;
    Model "model" Global = || Some(DEFAULT_MODEL.into());
    Lp "lp" Global;
    LpDpi "lp-dpi" Global = || number(DEFAULT_LP_DPI);
    LpWidthPx "lp-width-px" Global = || number(DEFAULT_LP_WIDTH_PX);
    LpOptions "lp-options" Global = || Some("".into());

    // configuration and information
    Config "config" Global;
    NoConfig "no-config" Global;
    /// `--show-config` (FR-EXT-19).
    ShowConfig "show-config" Global;
    Info "info" Global;
    ListSupported "list-supported" Global;
    /// `--list-symbols` (FR-EXT-15).
    ListSymbols "list-symbols" Global;
    /// `--list-fonts` (FR-EXT-15).
    ListFonts "list-fonts" Global;
    ListConnectedUsb "list-connected-usb" Global;
    /// `--list-bluetooth` (Linux; FR-EXT-14).
    ListBluetooth "list-bluetooth" Global;
    /// `--list-ports` (Windows, macOS; FR-PLT-02, Q-90).
    ListPorts "list-ports" Global;
    Help "help" Global;
    Usage "usage" Global;
    Version "version" Global;
}

/// The default of a key with a number.
#[allow(clippy::unnecessary_wraps)]
fn number(value: impl Into<i64>) -> Option<Value> {
    Some(Value::Integer(value.into()))
}

/// `--<long name>`, as in messages.
impl fmt::Display for OptionId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "--{}", self.long())
    }
}

impl OptionId {
    /// Whether the command line has it; `transport` is only a key.
    pub fn is_option(self) -> bool {
        self != Self::Transport
    }

    /// The option that a `--no-…` switches off, else the option itself.
    #[must_use]
    pub fn switched_on(self) -> Self {
        let on = self.long().strip_prefix("no-");
        on.and_then(|name| Self::ALL.iter().find(|option| option.long() == name))
            .copied()
            .unwrap_or(self)
    }

    /// The `--no-…` of a switch, `None` for any other option.
    pub fn switched_off(self) -> Option<Self> {
        let is_off = |off: &&Self| **off != self && off.switched_on() == self;
        Self::ALL.iter().find(is_off).copied()
    }

    /// Whether it is a key of the configuration file.
    pub fn is_key(self) -> bool {
        self.key_default().is_some()
    }

    /// The keys of the configuration file in the order of the README (FR-CFG-02).
    pub fn keys() -> impl Iterator<Item = Self> {
        Self::ALL.iter().copied().filter(|option| option.is_key())
    }

    /// The option of a key of the configuration file.
    pub(crate) fn of_key(key: &str) -> Option<Self> {
        Self::keys().find(|option| option.long() == key)
    }

    /// The default that `--show-config` names for a key (FR-EXT-19).
    pub(crate) fn default_value(self) -> Option<Value> {
        self.key_default().and_then(|default| default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FR-CFG-02: every name once; a positional argument is named like `--text` (V25).
    #[test]
    fn fr_cfg_02_names_are_unique() {
        let mut names: Vec<_> = OptionId::ALL.iter().map(|option| option.long()).collect();
        names.sort_unstable();
        let twice: Vec<_> = names.windows(2).filter(|pair| pair[0] == pair[1]).collect();
        assert_eq!(twice, [["text", "text"]]);
    }

    /// FR-CLI-03: a switch and its `--no-…` count at the same positions, and only the first is a
    /// key.
    #[test]
    fn fr_cli_03_switches_off_have_the_scope_of_their_option() {
        for off in OptionId::ALL {
            if *off == OptionId::NoConfig {
                continue;
            }
            if let Some(name) = off.long().strip_prefix("no-") {
                let on = off.switched_on();
                assert_eq!(on.long(), name);
                assert_eq!(on.scope(), off.scope(), "{name}");
                assert_eq!(off.default_value(), None, "{name}");
            }
        }
    }
}
