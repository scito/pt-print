// SPDX-License-Identifier: GPL-3.0-only
//! The options that count for the whole call and are also keys of the configuration file
//! (FR-CFG-02, FR-CFG-03).

use std::collections::BTreeMap;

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

/// The switches, each named as its [`OptionId`].
macro_rules! switches {
    ($($(#[$doc:meta])* $id:ident,)*) => {
        /// A switch for the whole call that is also a key of the configuration file, with a
        /// `--no-…` that switches it off (FR-CFG-03). It is off by default.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Switch {
            $($(#[$doc])* $id,)*
        }

        impl Switch {
            /// All switches.
            pub const ALL: &'static [Self] = &[$(Self::$id),*];

            /// The option that switches it on.
            pub const fn option(self) -> OptionId {
                match self {
                    $(Self::$id => OptionId::$id,)*
                }
            }
        }
    };
}

switches! {
    /// `-m`.
    Markdown,
    /// `--latex` (FR-TEX).
    Latex,
    /// `-M`.
    Middlemark,
    /// `--chain`.
    Chain,
    /// `--auto-cut` (alias `--precut`).
    AutoCut,
    /// `--multi-label` (FR-CLI-03, Q-194).
    MultiLabel,
    /// `--mirror` (FR-OUT-04).
    Mirror,
    /// `--high-resolution` (FR-PRN-07); the printer decides whether it applies.
    HighResolution,
    /// `--compress` (FR-PRN-08); only reference models compress.
    Compress,
    /// `--halfcut` (FR-PRN-09); only models with a half cutter.
    Halfcut,
    /// `--full-width`: up to the edges of the tape (FR-OUT-08); not with `lp`.
    FullWidth,
    /// `--compensate-cut` (FR-PRN-10); only models that lose a raster line at the cut.
    CompensateCut,
    /// `-P`.
    Preview,
    /// `--debug`.
    Debug,
    /// `-q`: no notes and warnings (FR-CLI-12).
    Quiet,
}

impl Switch {
    /// The switch of an option, `None` for any other option.
    pub(crate) fn of(option: OptionId) -> Option<Self> {
        let mut all = Self::ALL.iter().copied();
        all.find(|switch| switch.option() == option)
    }
}

/// The switches that are given, on or off.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Switches(BTreeMap<Switch, bool>);

impl Switches {
    /// Whether the switch is on; one that is not given is off.
    pub fn is_on(&self, switch: Switch) -> bool {
        self.given(switch).unwrap_or(false)
    }

    /// On or off, `None` if the switch is not given.
    pub fn given(&self, switch: Switch) -> Option<bool> {
        self.0.get(&switch).copied()
    }

    /// Switches it on or off.
    pub fn set(&mut self, switch: Switch, on: bool) {
        self.0.insert(switch, on);
    }

    /// All switches, those not given with their default: off.
    #[must_use]
    pub(crate) fn with_defaults(&self) -> Self {
        let all = Switch::ALL.iter();
        all.map(|switch| (*switch, self.is_on(*switch))).collect()
    }

    /// These switches, those not given from `other`.
    #[must_use]
    fn or(self, mut other: Self) -> Self {
        other.0.extend(self.0);
        other
    }
}

impl FromIterator<(Switch, bool)> for Switches {
    fn from_iter<I: IntoIterator<Item = (Switch, bool)>>(switches: I) -> Self {
        Self(switches.into_iter().collect())
    }
}

/// Fields that the command line and the configuration file can give, with one function that merges
/// all of them.
macro_rules! merged {
    ($(#[$doc:meta])* pub struct $name:ident {
        $($(#[$field_doc:meta])* pub $field:ident: $type:ty,)*
    }) => {
        $(#[$doc])*
        pub struct $name {
            $($(#[$field_doc])* pub $field: $type,)*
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
        /// The switches.
        pub switches: Switches,
        /// `--measure-extra` (Q-141).
        pub measure_extra: Option<String>,
        /// `--text-threshold`, 1–100 (FR-TXT-06).
        pub text_threshold: Option<Auto<u8>>,
        /// `--copies`, ≥ 1 (Q-96).
        pub copies: Option<u32>,
        /// `--timeout` in seconds, 0 for no limit (Q-96).
        pub timeout: Option<Auto<u32>>,
        /// `--qr-ecc` (FR-QR-01).
        pub qr_ecc: Option<QrEcc>,
        /// `--cut-every`, 0–99 (FR-OUT-05).
        pub cut_every: Option<u32>,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::Scope;
    use toml::Value;

    /// FR-CFG-03: the switches are the keys for the whole call that have a `--no-…`; all are off
    /// by default.
    #[test]
    fn fr_cfg_03_every_switch_of_the_table() {
        for option in OptionId::ALL.iter().copied() {
            let global_key = option.is_key() && option.scope() == Scope::Global;
            let switch = global_key && option.switched_off().is_some();
            assert_eq!(Switch::of(option).is_some(), switch, "{option}");
            if switch {
                assert_eq!(option.default_value(), Some(Value::Boolean(false)));
            }
        }
    }
}
