//! What the user gave on the command line (or in the GUI), before the rules are applied.

use std::collections::BTreeSet;
use std::path::PathBuf;

use pt_print_render::Job;

/// Every option (and the positional text) that can be given; used for the combination rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[allow(missing_docs)]
pub enum OptionId {
    Debug,
    NoDebug,
    Font,
    CodeFont,
    FontSize,
    FontMargin,
    WritePng,
    ForceTapeWidth,
    Copies,
    Timeout,
    Text,
    /// A positional argument (text, FA-CLI-01).
    Positional,
    Newline,
    Image,
    ImageScaled,
    Cutmark,
    Pad,
    Markdown,
    NoMarkdown,
    Middlemark,
    NoMiddlemark,
    Cut,
    Chain,
    NoChain,
    Precut,
    NoPrecut,
    Margin,
    Align,
    Info,
    Usb,
    BluetoothAddress,
    BtChannel,
    Model,
    Lp,
    LpDpi,
    LpWidthPx,
    LpOptions,
    Preview,
    NoPreview,
    Config,
    NoConfig,
}

impl OptionId {
    /// The long option name without `--` as used in messages (positional: `text`).
    pub fn long(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::NoDebug => "no-debug",
            Self::Font => "font",
            Self::CodeFont => "code-font",
            Self::FontSize => "font-size",
            Self::FontMargin => "font-margin",
            Self::WritePng => "write-png",
            Self::ForceTapeWidth => "force-tape-width",
            Self::Copies => "copies",
            Self::Timeout => "timeout",
            Self::Text | Self::Positional => "text",
            Self::Newline => "newline",
            Self::Image => "image",
            Self::ImageScaled => "image-scaled",
            Self::Cutmark => "cutmark",
            Self::Pad => "pad",
            Self::Markdown => "markdown",
            Self::NoMarkdown => "no-markdown",
            Self::Middlemark => "middlemark",
            Self::NoMiddlemark => "no-middlemark",
            Self::Cut => "cut",
            Self::Chain => "chain",
            Self::NoChain => "no-chain",
            Self::Precut => "precut",
            Self::NoPrecut => "no-precut",
            Self::Margin => "margin",
            Self::Align => "align",
            Self::Info => "info",
            Self::Usb => "usb",
            Self::BluetoothAddress => "bluetooth-address",
            Self::BtChannel => "bt-channel",
            Self::Model => "model",
            Self::Lp => "lp",
            Self::LpDpi => "lp-dpi",
            Self::LpWidthPx => "lp-width-px",
            Self::LpOptions => "lp-options",
            Self::Preview => "preview",
            Self::NoPreview => "no-preview",
            Self::Config => "config",
            Self::NoConfig => "no-config",
        }
    }
}

/// Output transport (FA-CLI-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    /// USB (`-U`, default).
    Usb,
    /// Bluetooth RFCOMM (`-B`).
    Bluetooth,
    /// CUPS via `lp` (`-L`).
    Lp,
}

/// Alignment of multi-line text (FA-TXT-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    /// Left (default).
    #[default]
    Left,
    /// Centered.
    Center,
    /// Right.
    Right,
}

impl Align {
    /// Parses `l`/`left`, `c`/`center`, `r`/`right` (case-sensitive like the C version).
    ///
    /// `None` for anything else; the caller reports `unknown alignment, defaulting to left`.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "l" | "left" => Some(Self::Left),
            "c" | "center" => Some(Self::Center),
            "r" | "right" => Some(Self::Right),
            _ => None,
        }
    }
}

/// Everything given on the command line, syntactically valid, before the rules are applied.
///
/// `None` means "not given"; the value then comes from the configuration file or the default.
/// Switches are `Some(true)` for e.g. `-m` and `Some(false)` for `--no-markdown` (last one wins).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Arguments {
    /// Every option that was given at least once (for V3 and messages).
    pub given: BTreeSet<OptionId>,
    /// The print commands in order (FA-CLI-03), see [`crate::JobListBuilder`].
    pub jobs: Vec<Job>,
    /// `--font`.
    pub font: Option<String>,
    /// `--code-font`.
    pub code_font: Option<String>,
    /// `--font-size` (`strtol`).
    pub font_size: Option<i64>,
    /// `--font-margin` (`strtol`).
    pub font_margin: Option<i64>,
    /// `-w`.
    pub write_png: Option<PathBuf>,
    /// `--force-tape-width` (`strtol`); 0 counts as not set, like the C version.
    pub force_tape_width: i64,
    /// `--copies` (`strtol`).
    pub copies: Option<i64>,
    /// `--timeout` (`strtol`).
    pub timeout: Option<i64>,
    /// `-m` / `--no-markdown`.
    pub markdown: Option<bool>,
    /// `-M` / `--no-middlemark`.
    pub middlemark: Option<bool>,
    /// `--chain` / `--no-chain`.
    pub chain: Option<bool>,
    /// `--precut` / `--no-precut`.
    pub precut: Option<bool>,
    /// `-P` / `--no-preview`.
    pub preview: Option<bool>,
    /// `--debug` / `--no-debug`.
    pub debug: Option<bool>,
    /// `-C`.
    pub cut: bool,
    /// `--info`.
    pub info: bool,
    /// `--margin` in mm (strict integer; range check V21).
    pub margin: Option<i64>,
    /// `-a`.
    pub align: Option<Align>,
    /// Every transport option given (`-U`, `-B`, `-L`), for V7; the last one is used.
    pub transports: Vec<TransportKind>,
    /// Address of `-B`.
    pub bluetooth_address: Option<String>,
    /// `-N`.
    pub bt_channel: Option<u32>,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fa_cli_04_align_values() {
        assert_eq!(Align::parse("c"), Some(Align::Center));
        assert_eq!(Align::parse("center"), Some(Align::Center));
        assert_eq!(Align::parse("r"), Some(Align::Right));
        assert_eq!(Align::parse("left"), Some(Align::Left));
        assert_eq!(Align::parse("Center"), None);
        assert_eq!(Align::parse("x"), None);
    }
}
