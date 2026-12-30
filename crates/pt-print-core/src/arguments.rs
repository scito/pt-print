// SPDX-License-Identifier: GPL-3.0-only
//! What the user gave on the command line (or in the GUI), before the rules are applied.

use std::collections::BTreeSet;
use std::path::PathBuf;

use pt_print_protocol::{TAPES, TapeInfo};
use pt_print_render::{Ends, Job, Length, QrEcc};

use crate::options::OptionId;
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
    pub setting_inside_block: Option<OptionId>,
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
