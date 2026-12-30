// SPDX-License-Identifier: GPL-3.0-only
//! What the user gave on the command line (or in the GUI), before the rules are applied.

use std::collections::BTreeSet;
use std::path::PathBuf;

use pt_print_protocol::{TAPES, TapeInfo};
use pt_print_render::{Job, Length};

use crate::global::GlobalOptions;
use crate::options::OptionId;
use crate::platform::Platform;
use crate::records::Sequence;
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

impl TransportKind {
    /// All transports.
    const ALL: [Self; 3] = [Self::Usb, Self::Bluetooth, Self::Lp];

    /// The value of the key `transport` (FR-CFG-02).
    pub fn name(self) -> &'static str {
        match self {
            Self::Usb => "usb",
            Self::Bluetooth => "bluetooth",
            Self::Lp => "lp",
        }
    }

    /// The transport of a value of the key `transport`.
    pub(crate) fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == value)
    }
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
    /// The options that the configuration file has too.
    pub global: GlobalOptions,
    /// The print commands in order (FR-CLI-03), see [`crate::JobListBuilder`].
    pub jobs: Vec<Job>,
    /// The text blocks from files and stdin in order (FR-TXT-08, FR-CLI-01); read by
    /// [`crate::prepare`].
    pub text_files: Vec<TextFile>,
    /// Whether stdin is a terminal (V41).
    pub stdin_is_terminal: bool,
    /// `-w`.
    pub write_png: Option<PathBuf>,
    /// `--force-tape-width`, ≥ 1 (Q-53, Q-96).
    pub force_tape_width: Option<u32>,
    /// `--tape-width` (FR-OUT-02, Q-190).
    pub tape_width: Option<&'static TapeInfo>,
    /// `--require-tape`.
    pub require_tape: Option<&'static TapeInfo>,
    /// `--sequence` (FR-EXT-08).
    pub sequence: Option<Sequence>,
    /// `--data` (FR-EXT-09); read by [`crate::prepare`].
    pub data: Option<DataFile>,
    /// The first setting between a text block and its `-n`, see
    /// [`crate::JobListBuilder::setting_inside_block`] (V26).
    pub setting_inside_block: Option<OptionId>,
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
    /// Every transport option given (`-U`, `-B`, `-L`), for V7; the last one is used.
    pub transports: Vec<TransportKind>,
    /// `--config`.
    pub config_file: Option<PathBuf>,
    /// `--no-config`.
    pub no_config: bool,
    /// `--show-config` (FR-EXT-19).
    pub show_config: bool,
    /// The values of the command line for the keys of the configuration file, in command-line
    /// order, for `--show-config` (FR-EXT-19).
    pub config_given: Vec<(OptionId, crate::GivenValue)>,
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
