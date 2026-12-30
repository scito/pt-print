// SPDX-License-Identifier: GPL-3.0-only
//! The options that count for the whole call and are also keys of the configuration file
//! (FR-CFG-02, FR-CFG-03).

use pt_print_render::{Ends, QrEcc};

use crate::options::OptionId;
use crate::request::BtChannel;

/// A value or the word `auto`, with which the program chooses as without the option (Q-187). On
/// the command line it replaces a value of the configuration file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auto<T> {
    /// `auto`.
    Auto,
    /// A value.
    Fixed(T),
}

impl<T> Auto<T> {
    /// The value, `None` for `auto`.
    pub fn fixed(self) -> Option<T> {
        match self {
            Self::Auto => None,
            Self::Fixed(value) => Some(value),
        }
    }
}

/// Fields that the command line and the configuration file can give, with one function that merges
/// all of them.
macro_rules! merged {
    ($(#[$doc:meta])* pub struct $name:ident {
        $($(#[$field_doc:meta])* pub $field:ident: Option<$type:ty>,)*
    }) => {
        $(#[$doc])*
        pub struct $name {
            $($(#[$field_doc])* pub $field: Option<$type>,)*
        }

        impl $name {
            /// These options, those not given from `other`: the command line before the
            /// configuration file (FR-CFG-03).
            #[must_use]
            pub fn or(self, other: Self) -> Self {
                Self {
                    $($field: self.$field.or(other.$field),)*
                }
            }
        }
    };
}

merged! {
    /// The options for the whole call that the command line and the configuration file have;
    /// `None`: not given.
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct GlobalOptions {
        /// `--measure-extra` (Q-141).
        pub measure_extra: Option<String>,
        /// `--text-threshold`, 1–100 (FR-TXT-06).
        pub text_threshold: Option<Auto<u8>>,
        /// `--copies`, ≥ 1 (Q-96).
        pub copies: Option<u32>,
        /// `--timeout` in seconds, 0 for no limit (Q-96).
        pub timeout: Option<Auto<u32>>,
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
        /// `-q` / `--no-quiet` (FR-CLI-12).
        pub quiet: Option<bool>,
        /// `--margin` in mm or px (Q-94; range check V21).
        pub margin: Option<Auto<Ends>>,
        /// Address of `-B`.
        pub bt_address: Option<String>,
        /// `-N`: a number or `auto` (FR-BT-03).
        pub bt_channel: Option<BtChannel>,
        /// `--bt-port` (Windows, macOS; FR-PLT-02).
        pub bt_port: Option<String>,
        /// `--usb-serial` (FR-EXT-02, Q-207).
        pub usb_serial: Option<Auto<String>>,
        /// `--model`.
        pub model: Option<String>,
        /// `--lp-dpi`.
        pub lp_dpi: Option<u32>,
        /// `--lp-width-px`.
        pub lp_width_px: Option<u32>,
        /// `--lp-options`.
        pub lp_options: Option<String>,
    }
}

impl GlobalOptions {
    /// The field of a switch, `None` for any other option.
    pub fn switch_mut(&mut self, option: OptionId) -> Option<&mut Option<bool>> {
        Some(match option {
            OptionId::Markdown => &mut self.markdown,
            OptionId::Latex => &mut self.latex,
            OptionId::Middlemark => &mut self.middlemark,
            OptionId::Chain => &mut self.chain,
            OptionId::AutoCut => &mut self.auto_cut,
            OptionId::MultiLabel => &mut self.multi_label,
            OptionId::Mirror => &mut self.mirror,
            OptionId::HighResolution => &mut self.high_resolution,
            OptionId::Compress => &mut self.compress,
            OptionId::Halfcut => &mut self.halfcut,
            OptionId::FullWidth => &mut self.full_width,
            OptionId::CompensateCut => &mut self.compensate_cut,
            OptionId::Preview => &mut self.preview,
            OptionId::Debug => &mut self.debug,
            OptionId::Quiet => &mut self.quiet,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::Scope;

    /// FR-CFG-03: every switch of the table that counts for the whole call has a field.
    #[test]
    fn fr_cfg_03_every_switch_has_a_field() {
        for option in OptionId::keys().filter(|option| option.scope() == Scope::Global) {
            let has_field = GlobalOptions::default().switch_mut(option).is_some();
            assert_eq!(has_field, option.switched_off().is_some(), "{option}");
        }
    }
}
