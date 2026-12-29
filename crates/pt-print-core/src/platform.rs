// SPDX-License-Identifier: GPL-3.0-only
//! Platforms and their option sets (chapter 18, Q-78).
//!
//! The platform is a value, not only a `cfg`: help, man page and the rules for hidden options
//! (V25) are built from the same definition for every platform and tested on Linux.

use crate::arguments::OptionId;

/// An operating system `pt-print` runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    /// Linux (version 1).
    Linux,
    /// Windows 11 (M7).
    Windows,
    /// macOS on Apple Silicon (M7).
    MacOs,
}

impl Default for Platform {
    fn default() -> Self {
        Self::current()
    }
}

impl Platform {
    /// All platforms, e.g. for tests and generated documentation.
    pub const ALL: [Self; 3] = [Self::Linux, Self::Windows, Self::MacOs];

    /// The platform this program is built for (other Unix systems count as Linux).
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }

    /// Whether `option` exists on this platform; hidden options fail with V25 (chapter 18).
    pub const fn supports(self, option: OptionId) -> bool {
        match option {
            // Linux: RFCOMM with address and channel (FR-BT-01); elsewhere the OS manages them
            // and a serial port is used (FR-PLT-02).
            OptionId::BtAddress | OptionId::BtChannel | OptionId::ListBluetooth => {
                matches!(self, Self::Linux)
            }
            OptionId::BtPort | OptionId::ListPorts => !matches!(self, Self::Linux),
            // No `lp` on Windows (FR-PLT-04, Q-33).
            OptionId::Lp | OptionId::LpDpi | OptionId::LpWidthPx | OptionId::LpOptions => {
                !matches!(self, Self::Windows)
            }
            _ => true,
        }
    }

    /// The option that selects the Bluetooth printer: `--bt-address` or `--bt-port`.
    pub const fn bluetooth_option(self) -> &'static str {
        match self {
            Self::Linux => "--bt-address",
            Self::Windows | Self::MacOs => "--bt-port",
        }
    }

    /// The configuration key that selects the Bluetooth printer.
    pub const fn bluetooth_key(self) -> &'static str {
        match self {
            Self::Linux => "bt-address",
            Self::Windows | Self::MacOs => "bt-port",
        }
    }

    /// The transport options joined with `last` before the last one, e.g.
    /// `--usb, --bt-address and --lp` (V7, V11).
    pub fn transport_options(self, last: &str) -> String {
        let bluetooth = self.bluetooth_option();
        if self.supports(OptionId::Lp) {
            format!("--usb, {bluetooth} {last} --lp")
        } else {
            format!("--usb {last} {bluetooth}")
        }
    }

    /// Whether `--preview` checks `DISPLAY`/`WAYLAND_DISPLAY` (FR-PRV-01, FR-PLT-05).
    pub const fn checks_graphical_environment(self) -> bool {
        matches!(self, Self::Linux)
    }

    /// Where the configuration file is, for the help epilog (FR-CFG-01, FR-PLT-05).
    pub const fn config_file_hint(self) -> &'static str {
        match self {
            Self::Linux => {
                "$XDG_CONFIG_HOME/pt-print/config.toml (default ~/.config/pt-print/config.toml)"
            }
            Self::Windows => "%APPDATA%\\pt-print\\config.toml",
            Self::MacOs => "~/Library/Application Support/pt-print/config.toml",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_plt_02_hidden_options() {
        assert!(Platform::Linux.supports(OptionId::BtAddress));
        assert!(!Platform::Linux.supports(OptionId::BtPort));
        for platform in [Platform::Windows, Platform::MacOs] {
            assert!(!platform.supports(OptionId::BtAddress));
            assert!(!platform.supports(OptionId::BtChannel));
            assert!(platform.supports(OptionId::BtPort));
        }
        assert!(!Platform::Windows.supports(OptionId::LpOptions));
        assert!(Platform::MacOs.supports(OptionId::Lp));
        assert!(Platform::Windows.supports(OptionId::Model));
    }

    #[test]
    fn v7_transport_options_per_platform() {
        assert_eq!(
            Platform::Linux.transport_options("and"),
            "--usb, --bt-address and --lp"
        );
        assert_eq!(
            Platform::MacOs.transport_options("or"),
            "--usb, --bt-port or --lp"
        );
        assert_eq!(
            Platform::Windows.transport_options("and"),
            "--usb and --bt-port"
        );
    }
}
