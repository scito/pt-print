//! Values from the configuration file (FA-CFG). Parsing and checking the file follow in M6; in M1
//! the CLI passes empty values.

use std::path::PathBuf;

use pt_print_render::Align;

use crate::arguments::TransportKind;

/// Defaults for global options from the configuration file (FA-CFG-02). `None` = not set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct ConfigValues {
    /// The file the values come from (for messages).
    pub file: Option<PathBuf>,
    pub font: Option<String>,
    pub code_font: Option<String>,
    pub font_size: Option<i64>,
    pub font_margin: Option<i64>,
    pub align: Option<Align>,
    pub copies: Option<i64>,
    pub timeout: Option<i64>,
    pub markdown: Option<bool>,
    pub middlemark: Option<bool>,
    pub chain: Option<bool>,
    pub precut: Option<bool>,
    pub preview: Option<bool>,
    pub debug: Option<bool>,
    pub transport: Option<TransportKind>,
    pub bluetooth_address: Option<String>,
    pub bt_channel: Option<u32>,
    pub margin: Option<u8>,
    pub model: Option<String>,
    pub lp_dpi: Option<u32>,
    pub lp_width_px: Option<u32>,
    pub lp_options: Option<String>,
}
