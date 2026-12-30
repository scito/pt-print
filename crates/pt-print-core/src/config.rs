// SPDX-License-Identifier: GPL-3.0-only
//! Values from the configuration file (FR-CFG-02, FR-CFG-04): parsing and checking (ADR 0009).
//!
//! The CLI finds and reads the file; [`parse_config`] turns its text into [`ConfigValues`]. The
//! keys are checked one by one (not with serde), so that each error names its key exactly as
//! FR-CFG-04 requires.

use std::path::{Path, PathBuf};

use pt_print_protocol::device;
use pt_print_render::{
    Align, Angle, Direction, Dither, Ends, FontSize, FrameStyle, Length, Ligatures,
    LineDistribution, LineSpacing, MAX_IMAGE_THRESHOLD, MAX_TEXT_THRESHOLD, QrEcc, SymbolFonts,
    VAlign, VBox, cable_diameter_in_range, column_gap_in_range, line_gap_in_range,
    max_len_in_range, measure_extra_valid,
};
use toml::{Table, Value};

use crate::arguments::{OptionId, TransportKind};
use crate::platform::Platform;
use crate::request::{BtChannel, MAX_CUT_EVERY};
use crate::validate::is_bluetooth_value;

/// Errors of a configuration file (FR-CFG-01, FR-CFG-04); the `Display` text is the message.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfigError {
    /// `--config <file>` missing or unreadable (or an unreadable default file).
    #[error("could not read config file '{}': {reason}", .file.display())]
    Read {
        /// The file.
        file: PathBuf,
        /// The I/O error.
        reason: String,
    },
    /// Not valid TOML.
    #[error("config file '{}': {message}", .file.display())]
    Syntax {
        /// The file.
        file: PathBuf,
        /// Parser message with line and column.
        message: String,
    },
    /// A key that is not in the table of FR-CFG-02.
    #[error("config file '{}': unknown key '{key}'", .file.display())]
    UnknownKey {
        /// The file.
        file: PathBuf,
        /// The key.
        key: String,
    },
    /// A key that was removed (V29).
    #[error("config file '{}': key '{key}' was removed, use '{instead}'", .file.display())]
    RemovedKey {
        /// The file.
        file: PathBuf,
        /// The key.
        key: String,
        /// The key to use instead.
        instead: &'static str,
    },
    /// Wrong type or invalid value.
    #[error("config file '{}': invalid value for '{key}'", .file.display())]
    InvalidValue {
        /// The file.
        file: PathBuf,
        /// The key.
        key: String,
    },
    /// `quiet = true` and `debug = true` (FR-CLI-12, Q-85).
    #[error("config file '{}': 'quiet' and 'debug' can't be used together", .file.display())]
    QuietAndDebug {
        /// The file.
        file: PathBuf,
    },
    /// Windows, macOS: `transport = "bluetooth"` without `bt-port`.
    #[error("config file '{}': transport 'bluetooth' requires '{key}'", .file.display())]
    BluetoothWithoutAddress {
        /// The file.
        file: PathBuf,
        /// The missing key of the platform.
        key: &'static str,
    },
}

/// Parses and checks the text of a configuration file (FR-CFG-02, FR-CFG-04).
///
/// ```
/// use pt_print_core::parse_config;
/// use std::path::Path;
///
/// use pt_print_core::Platform;
///
/// let values = parse_config(
///     Path::new("c.toml"),
///     "font = \"Roboto:bold\"\ncopies = 2\n",
///     Platform::Linux,
/// )
/// .unwrap();
/// assert_eq!(values.font.as_deref(), Some("Roboto:bold"));
/// assert_eq!(values.copies, Some(2));
/// assert_eq!(
///     parse_config(Path::new("c.toml"), "colour = 1", Platform::Linux)
///         .unwrap_err()
///         .to_string(),
///     "config file 'c.toml': unknown key 'colour'"
/// );
/// ```
///
/// Keys of options that `platform` hides are ignored without error, so one file works on
/// several platforms (chapter 18); so is `transport = "lp"` on Windows.
///
/// # Errors
/// [`ConfigError`] for syntax errors, unknown keys and invalid values.
pub fn parse_config(
    file: &Path,
    text: &str,
    platform: Platform,
) -> Result<ConfigValues, ConfigError> {
    let table: Table = text
        .parse()
        .map_err(|error: toml::de::Error| ConfigError::Syntax {
            file: file.to_owned(),
            message: syntax_message(text, &error),
        })?;
    let mut values = ConfigValues {
        file: Some(file.to_owned()),
        ..ConfigValues::default()
    };
    for (key, value) in &table {
        if hidden_key(key).is_some_and(|option| !platform.supports(option)) {
            continue;
        }
        let invalid = || ConfigError::InvalidValue {
            file: file.to_owned(),
            key: key.clone(),
        };
        // V29: removed in M11.5 (Q-128)
        if key == "font-margin" {
            return Err(ConfigError::RemovedKey {
                file: file.to_owned(),
                key: key.clone(),
                instead: "vmargin",
            });
        }
        let ok = set(&mut values, key, value).ok_or_else(|| ConfigError::UnknownKey {
            file: file.to_owned(),
            key: key.clone(),
        })?;
        if !ok {
            return Err(invalid());
        }
    }
    // FR-CLI-12, Q-85
    if values.quiet == Some(true) && values.debug == Some(true) {
        return Err(ConfigError::QuietAndDebug {
            file: file.to_owned(),
        });
    }
    if values.transport == Some(TransportKind::Lp) && !platform.supports(OptionId::Lp) {
        values.transport = None;
    }
    // On Linux the paired printer is used (FR-EXT-16).
    if values.transport == Some(TransportKind::Bluetooth)
        && platform != Platform::Linux
        && values.bt_port.is_none()
    {
        return Err(ConfigError::BluetoothWithoutAddress {
            file: file.to_owned(),
            key: platform.bluetooth_key(),
        });
    }
    Ok(values)
}

/// The option of a key that some platform hides.
pub(crate) fn hidden_key(key: &str) -> Option<OptionId> {
    Some(match key {
        "bt-address" => OptionId::BtAddress,
        "bt-channel" => OptionId::BtChannel,
        "bt-port" => OptionId::BtPort,
        "lp-dpi" => OptionId::LpDpi,
        "lp-width-px" => OptionId::LpWidthPx,
        "lp-options" => OptionId::LpOptions,
        _ => return None,
    })
}

/// The keys of the vertical placement (FR-TXT-07, M11.2, M11.3, Q-141); `false` for a wrong type
/// or value.
fn set_vertical(values: &mut ConfigValues, key: &str, value: &Value) -> bool {
    match key {
        // FR-TXT-07 (M11.2)
        "valign" => assign(&mut values.valign, value.as_str().and_then(VAlign::parse)),
        "vbox" => assign(&mut values.vbox, value.as_str().and_then(VBox::parse)),
        // M13.8, Q-202
        "ligatures" => assign(
            &mut values.ligatures,
            value.as_str().and_then(Ligatures::parse),
        ),
        // FR-EXT-18
        "direction" => assign(
            &mut values.direction,
            value.as_str().and_then(Direction::parse),
        ),
        // M11.6, Q-143
        "tight-lines" => assign(&mut values.tight_lines, value.as_bool()),
        // M11.9, Q-146
        "wrap" => assign(&mut values.wrap, value.as_bool()),
        // M11.10, Q-147 (1)
        "rotate" => assign(&mut values.rotate, value.as_bool()),
        "rotate-repeat" => assign(&mut values.rotate_repeat, value.as_bool()),
        // M11.11, Q-148 (1)
        "flag" => assign(&mut values.flag, value.as_bool()),
        "fold-marks" => assign(&mut values.fold_marks, value.as_bool()),
        "cable-diameter" if value.as_str() == Some("none") => {
            values.cable_diameter = None;
            true
        }
        "cable-diameter" => assign(
            &mut values.cable_diameter,
            length(value).filter(|diameter| cable_diameter_in_range(*diameter)),
        ),
        "angle" => assign(
            &mut values.angle,
            value
                .as_integer()
                .and_then(|angle| Angle::parse(&angle.to_string())),
        ),
        // M12.2, Q-153
        "invert" => assign(&mut values.invert, value.as_bool()),
        // M12.7, Q-179; `true` is `--frame`, `false` `--no-frame` (FR-OUT-09, FR-CFG-05)
        "frame" if value.as_bool() == Some(false) => {
            values.frame = None;
            true
        }
        "frame" => assign(
            &mut values.frame,
            match value.as_bool() {
                Some(_) => Some(FrameStyle::Square),
                None => value.as_str().and_then(FrameStyle::parse),
            },
        ),
        // M12.4, Q-155: `"auto"` is half the font size
        "vertical" => assign(&mut values.vertical, value.as_bool()),
        "column-gap" if value.as_str() == Some("auto") => {
            values.column_gap = None;
            true
        }
        "column-gap" => assign(
            &mut values.column_gap,
            length(value).filter(|gap| column_gap_in_range(*gap)),
        ),
        // M11.5, Q-142
        "vmargin" => assign(&mut values.vmargin, ends(value)),
        // Q-141
        "measure-extra" => assign(
            &mut values.measure_extra,
            string(value).filter(|extra| measure_extra_valid(extra)),
        ),
        "line-distribution" => assign(
            &mut values.line_distribution,
            value.as_str().and_then(LineDistribution::parse),
        ),
        // M11.7: `"none"` is no limit (Q-144 (1))
        "max-length" | "max-font-size" | "fixed-length" if value.as_str() == Some("none") => {
            match key {
                "max-length" => values.max_len = None,
                "fixed-length" => values.fixed_len = None,
                _ => values.max_font_size = None,
            }
            true
        }
        "max-length" => assign(
            &mut values.max_len,
            length(value).filter(|length| max_len_in_range(*length)),
        ),
        // M11.8, Q-145
        "fixed-length" => assign(
            &mut values.fixed_len,
            length(value).filter(|length| max_len_in_range(*length)),
        ),
        "max-font-size" => assign(&mut values.max_font_size, size_limit(value)),
        "min-font-size" => assign(&mut values.min_font_size, size_limit(value)),
        // `"auto"`: not set (Q-138, Q-187)
        "line-spacing" | "line-gap" if value.as_str() == Some("auto") => {
            if key == "line-spacing" {
                values.line_spacing = None;
            } else {
                values.line_gap = None;
            }
            true
        }
        "line-spacing" => assign(&mut values.line_spacing, line_spacing(value)),
        "line-gap" => assign(
            &mut values.line_gap,
            length(value).filter(|gap| line_gap_in_range(*gap)),
        ),
        _ => false,
    }
}

/// The words `"auto"` (the program chooses, as without the key) and `"none"` (off) of the keys with
/// numbers and lengths (Q-187, Q-188 (1)); `false` for any other key or word.
fn set_word(values: &mut ConfigValues, key: &str, word: &str) -> bool {
    match (key, word) {
        ("font-size", "auto") => values.font_size = Some(FontSize::AUTOMATIC),
        ("text-threshold", "auto") => values.text_threshold = None,
        ("margin", "auto") => values.margin = None,
        ("timeout", "auto") => values.timeout = None,
        // Q-207
        ("usb-serial", "auto") => values.usb_serial = None,
        ("timeout", "none") => values.timeout = Some(0),
        ("cut-every", "none") => values.cut_every = Some(0),
        _ => return false,
    }
    true
}

/// `dither`: a switch or the pattern (FR-EXT-11, Q-234).
fn dither(value: &Value) -> Option<Dither> {
    match value.as_bool() {
        Some(true) => Some(Dither::Pairs),
        Some(false) => Some(Dither::Off),
        None => value.as_str().and_then(Dither::parse),
    }
}

/// Sets one key; `None` for an unknown key, `Some(false)` for a wrong type or value.
pub(crate) fn set(values: &mut ConfigValues, key: &str, value: &Value) -> Option<bool> {
    if let Some(word) = value.as_str()
        && set_word(values, key, word)
    {
        return Some(true);
    }
    let ok = match key {
        "font" => assign(&mut values.font, string(value)),
        "code-font" => assign(&mut values.code_font, string(value)),
        "symbol-fonts" => assign(&mut values.symbol_fonts, symbol_fonts(value)),
        "font-size" => assign(&mut values.font_size, font_size(value)),
        "text-threshold" => assign(
            &mut values.text_threshold,
            int(value, 1, i64::from(MAX_TEXT_THRESHOLD)),
        ),
        "image-threshold" => assign(
            &mut values.image_threshold,
            int(value, 1, i64::from(MAX_IMAGE_THRESHOLD)),
        ),
        "dither" => assign(&mut values.dither, dither(value)),
        "align" => assign(&mut values.align, value.as_str().and_then(Align::parse)),
        "valign" | "vbox" | "tight-lines" | "vmargin" | "measure-extra" | "line-distribution"
        | "line-spacing" | "line-gap" | "max-length" | "max-font-size" | "min-font-size"
        | "fixed-length" | "wrap" | "rotate" | "rotate-repeat" | "angle" | "flag"
        | "fold-marks" | "cable-diameter" | "invert" | "frame" | "vertical" | "column-gap"
        | "ligatures" | "direction" => set_vertical(values, key, value),
        "copies" => assign(&mut values.copies, int(value, 1, i64::from(u32::MAX))),
        "timeout" => assign(&mut values.timeout, int(value, 0, i64::from(u32::MAX))),
        "markdown" => assign(&mut values.markdown, value.as_bool()),
        "latex" => assign(&mut values.latex, value.as_bool()),
        "middlemark" => assign(&mut values.middlemark, value.as_bool()),
        "qr-ecc" => assign(&mut values.qr_ecc, value.as_str().and_then(QrEcc::parse)),
        "chain" => assign(&mut values.chain, value.as_bool()),
        "auto-cut" => assign(&mut values.auto_cut, value.as_bool()),
        "high-resolution" => assign(&mut values.high_resolution, value.as_bool()),
        "compress" => assign(&mut values.compress, value.as_bool()),
        "halfcut" => assign(&mut values.halfcut, value.as_bool()),
        "full-width" => assign(&mut values.full_width, value.as_bool()),
        "compensate-cut" => assign(&mut values.compensate_cut, value.as_bool()),
        "multi-label" => assign(&mut values.multi_label, value.as_bool()),
        "mirror" => assign(&mut values.mirror, value.as_bool()),
        "cut-every" => assign(
            &mut values.cut_every,
            int(value, 0, i64::from(MAX_CUT_EVERY)),
        ),
        "preview" => assign(&mut values.preview, value.as_bool()),
        "debug" => assign(&mut values.debug, value.as_bool()),
        "quiet" => assign(&mut values.quiet, value.as_bool()),
        "transport" => assign(
            &mut values.transport,
            value.as_str().and_then(|transport| match transport {
                "usb" => Some(TransportKind::Usb),
                "bluetooth" => Some(TransportKind::Bluetooth),
                "lp" => Some(TransportKind::Lp),
                _ => None,
            }),
        ),
        "bt-address" => assign(
            &mut values.bt_address,
            string(value).filter(|address| is_bluetooth_value(address)),
        ),
        // FR-BT-03: a number or "auto"
        "bt-channel" => assign(
            &mut values.bt_channel,
            match value.as_str() {
                Some("auto") => Some(BtChannel::Auto),
                _ => int(value, 1, i64::MAX).map(BtChannel::Fixed),
            },
        ),
        "bt-port" => assign(
            &mut values.bt_port,
            string(value).filter(|port| !port.is_empty()),
        ),
        "margin" => assign(
            &mut values.margin,
            ends(value).filter(|margin| crate::validate::margin_possible(*margin)),
        ),
        "usb-serial" => assign(
            &mut values.usb_serial,
            string(value).filter(|serial| !serial.is_empty()),
        ),
        "model" => assign(
            &mut values.model,
            string(value).filter(|model| device::find_by_name(model).is_some()),
        ),
        "lp-dpi" => assign(&mut values.lp_dpi, int(value, 1, i64::MAX)),
        "lp-width-px" => assign(&mut values.lp_width_px, int(value, 1, i64::MAX)),
        "lp-options" => assign(
            &mut values.lp_options,
            string(value).filter(|options| shlex::split(options).is_some()),
        ),
        _ => return None,
    };
    Some(ok)
}

fn assign<T>(target: &mut Option<T>, value: Option<T>) -> bool {
    let ok = value.is_some();
    *target = value;
    ok
}

fn string(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

/// `symbol-fonts` (Q-218): a string as on the command line or an array of strings.
fn symbol_fonts(value: &Value) -> Option<SymbolFonts> {
    match value {
        Value::String(text) => SymbolFonts::parse(text),
        Value::Array(items) => {
            let fonts: Option<Vec<&str>> = items.iter().map(Value::as_str).collect();
            SymbolFonts::from_list(fonts?)
        }
        _ => None,
    }
}

/// A length (Q-94): a number in mm (`2`, `2.5`) or a string like `"2.5mm"` or `"20px"`.
/// One or two lengths (Q-142): a length, a string `"<length>:<length>"` or an array of two.
fn ends(value: &Value) -> Option<Ends> {
    match value {
        Value::String(text) => Ends::parse(text),
        Value::Array(items) => match items.as_slice() {
            [first, second] => Some(Ends {
                first: length(first)?,
                second: length(second)?,
            }),
            _ => None,
        },
        _ => length(value).map(Ends::both),
    }
}

fn length(value: &Value) -> Option<Length> {
    let text = match value {
        Value::Integer(number) => number.to_string(),
        Value::Float(number) => number.to_string(),
        Value::String(text) => text.clone(),
        _ => return None,
    };
    Length::parse(&text)
}

/// A font size (Q-129): a TOML integer or float, 0 or 0.01–144 with up to two decimal places.
#[allow(clippy::cast_precision_loss)]
fn font_size(value: &Value) -> Option<FontSize> {
    match value {
        Value::Integer(number) => FontSize::from_number(*number as f64),
        Value::Float(number) => FontSize::from_number(*number),
        _ => None,
    }
}

/// A limit of the automatic font size (FR-LAY-03): as `font-size`, but not 0.
fn size_limit(value: &Value) -> Option<FontSize> {
    font_size(value).filter(|size| !size.is_automatic())
}

/// A line spacing factor (FR-TXT-07): a TOML integer or float, 0.5–5 with up to two decimal
/// places.
#[allow(clippy::cast_precision_loss)]
fn line_spacing(value: &Value) -> Option<LineSpacing> {
    match value {
        Value::Integer(number) => LineSpacing::from_number(*number as f64),
        Value::Float(number) => LineSpacing::from_number(*number),
        _ => None,
    }
}

/// An integer in `min..=max`, converted to the field type.
fn int<T: TryFrom<i64>>(value: &Value, min: i64, max: i64) -> Option<T> {
    value
        .as_integer()
        .filter(|number| (min..=max).contains(number))
        .and_then(|number| T::try_from(number).ok())
}

/// The parser's message with line and column of the error (1-based).
fn syntax_message(text: &str, error: &toml::de::Error) -> String {
    let message = error.message().trim_end();
    match error.span() {
        Some(span) => {
            let before = &text[..span.start.min(text.len())];
            let line = before.matches('\n').count() + 1;
            let column = before.chars().rev().take_while(|&c| c != '\n').count() + 1;
            format!("{message} at line {line}, column {column}")
        }
        None => message.to_owned(),
    }
}

/// Defaults for global options from the configuration file (FR-CFG-02). `None` = not set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct ConfigValues {
    /// The file the values come from (for messages).
    pub file: Option<PathBuf>,
    pub font: Option<String>,
    pub code_font: Option<String>,
    /// `symbol-fonts` (FR-TXT-03, Q-218).
    pub symbol_fonts: Option<SymbolFonts>,
    pub font_size: Option<FontSize>,
    /// `text-threshold` (FR-TXT-06).
    pub text_threshold: Option<u8>,
    /// `image-threshold` (FR-EXT-11).
    pub image_threshold: Option<u8>,
    /// `dither` (FR-EXT-11).
    pub dither: Option<Dither>,
    pub align: Option<Align>,
    /// `valign` (FR-TXT-07).
    pub valign: Option<VAlign>,
    /// `line-distribution` (FR-TXT-07).
    pub line_distribution: Option<LineDistribution>,
    /// `line-spacing` (FR-TXT-07).
    pub line_spacing: Option<LineSpacing>,
    /// `line-gap` (FR-TXT-07).
    pub line_gap: Option<Length>,
    /// `ligatures` (FR-TXT-06, M13.8).
    pub ligatures: Option<Ligatures>,
    /// `direction` (FR-EXT-18).
    pub direction: Option<Direction>,
    /// `vbox` (FR-TXT-07, M11.3).
    pub vbox: Option<VBox>,
    /// `tight-lines` (FR-TXT-07, M11.6).
    pub tight_lines: Option<bool>,
    /// `max-length` (FR-LAY-02, M11.7).
    pub max_len: Option<Length>,
    /// `max-font-size` (FR-LAY-03, M11.7).
    pub max_font_size: Option<FontSize>,
    /// `min-font-size` (FR-LAY-03, M11.7).
    pub min_font_size: Option<FontSize>,
    /// `fixed-length` (FR-LAY-04, M11.8).
    pub fixed_len: Option<Length>,
    /// `wrap` (FR-LAY-05, M11.9).
    pub wrap: Option<bool>,
    /// `rotate` (FR-LAY-06, M11.10).
    pub rotate: Option<bool>,
    /// `rotate-repeat` (FR-LAY-07, M11.10).
    pub rotate_repeat: Option<bool>,
    /// `angle` (FR-LAY-06, M11.10).
    pub angle: Option<Angle>,
    /// `flag` (FR-LAY-08, M11.11).
    pub flag: Option<bool>,
    /// `fold-marks` (FR-LAY-08, M11.11).
    pub fold_marks: Option<bool>,
    /// `cable-diameter` (FR-LAY-08, M11.11).
    pub cable_diameter: Option<Length>,
    /// `invert` (FR-OUT-07, M12.2).
    pub invert: Option<bool>,
    /// `frame` (FR-OUT-09, M12.7).
    pub frame: Option<FrameStyle>,
    /// `vertical` (FR-LAY-09, M12.4).
    pub vertical: Option<bool>,
    /// `column-gap` (FR-LAY-09, M12.4).
    pub column_gap: Option<Length>,
    /// `vmargin` (FR-OUT-06, M11.5).
    pub vmargin: Option<Ends>,
    /// `measure-extra` (Q-141).
    pub measure_extra: Option<String>,
    pub copies: Option<u32>,
    pub timeout: Option<u32>,
    pub markdown: Option<bool>,
    /// `latex` (FR-TEX).
    pub latex: Option<bool>,
    pub middlemark: Option<bool>,
    pub qr_ecc: Option<QrEcc>,
    pub chain: Option<bool>,
    pub auto_cut: Option<bool>,
    /// `cut-every` (FR-OUT-05).
    pub cut_every: Option<u32>,
    /// `multi-label` (FR-CLI-03, Q-195).
    pub multi_label: Option<bool>,
    /// `mirror` (FR-OUT-04).
    pub mirror: Option<bool>,
    /// `high-resolution` (FR-PRN-07).
    pub high_resolution: Option<bool>,
    /// `compress` (FR-PRN-08).
    pub compress: Option<bool>,
    /// `halfcut` (FR-PRN-09).
    pub halfcut: Option<bool>,
    /// `full-width` (FR-OUT-08).
    pub full_width: Option<bool>,
    /// `compensate-cut` (FR-PRN-10).
    pub compensate_cut: Option<bool>,
    /// `usb-serial` (FR-EXT-02).
    pub usb_serial: Option<String>,
    pub preview: Option<bool>,
    pub debug: Option<bool>,
    pub quiet: Option<bool>,
    pub transport: Option<TransportKind>,
    pub bt_address: Option<String>,
    pub bt_channel: Option<BtChannel>,
    pub bt_port: Option<String>,
    pub margin: Option<Ends>,
    pub model: Option<String>,
    pub lp_dpi: Option<u32>,
    pub lp_width_px: Option<u32>,
    pub lp_options: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<ConfigValues, ConfigError> {
        parse_config(Path::new("c.toml"), text, Platform::Linux)
    }

    fn error(text: &str) -> String {
        parse(text).unwrap_err().to_string()
    }

    #[test]
    fn fr_cli_12_quiet_and_debug_in_the_file() {
        assert_eq!(parse("quiet = true").unwrap().quiet, Some(true));
        assert_eq!(
            parse("quiet = true\ndebug = true").unwrap_err().to_string(),
            "config file 'c.toml': 'quiet' and 'debug' can't be used together"
        );
        assert!(parse("quiet = true\ndebug = false").is_ok());
    }

    #[test]
    fn fr_bt_03_config_auto() {
        assert_eq!(
            parse("bt-channel = \"auto\"").unwrap().bt_channel,
            Some(BtChannel::Auto)
        );
    }

    #[test]
    fn fr_cfg_02_symbol_fonts() {
        // Q-218
        let fonts = |value: &str| parse(&format!("symbol-fonts = {value}")).map(|v| v.symbol_fonts);
        assert_eq!(fonts("\"auto\"").unwrap(), Some(SymbolFonts::default()));
        assert_eq!(
            fonts("\"A:bold, auto\"").unwrap(),
            SymbolFonts::from_list(["A:bold", "auto"])
        );
        for invalid in ["\"\"", "\"A,,B\"", "[]", "[\"\"]", "[1]", "true"] {
            assert!(fonts(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn fr_cfg_02_all_keys() {
        let values = parse(
            r#"
            font = "Roboto:bold"
            code-font = "Noto Sans Mono"
            symbol-fonts = ["a,b.ttf", "auto"]
            font-size = 0
            text-threshold = 40
            image-threshold = 70
            dither = true
            align = "center"
            valign = "top"
            line-distribution = "stack"
            line-spacing = 1.2
            line-gap = "3px"
            ligatures = "all"
            direction = "rtl"
            vbox = "cap"
            tight-lines = true
            max-length = "60mm"
            max-font-size = 20.5
            min-font-size = 6
            fixed-length = "300px"
            wrap = true
            rotate = true
            rotate-repeat = false
            angle = -90
            flag = true
            fold-marks = false
            cable-diameter = "5mm"
            invert = true
            frame = "round"
            vertical = true
            column-gap = 1.5
            vmargin = "1:2px"
            measure-extra = "ÄÖÜ"
            copies = 2
            timeout = 0
            markdown = true
            latex = true
            middlemark = false
            qr-ecc = "Q"
            chain = true
            auto-cut = true
            high-resolution = true
            compress = true
            halfcut = true
            full-width = true
            compensate-cut = true
            usb-serial = "000F1Z401370"
            multi-label = true
            mirror = true
            cut-every = 0
            preview = true
            debug = false
            quiet = false
            transport = "bluetooth"
            bt-address = "EC:79:49:12:34:56"
            bt-channel = 2
            margin = 5
            model = "pt-p710bt"
            lp-dpi = 300
            lp-width-px = 100
            lp-options = "-d Label"
            "#,
        )
        .unwrap();
        assert_eq!(
            values,
            ConfigValues {
                file: Some("c.toml".into()),
                font: Some("Roboto:bold".into()),
                code_font: Some("Noto Sans Mono".into()),
                symbol_fonts: SymbolFonts::from_list(["a,b.ttf", "auto"]),
                font_size: Some(FontSize::AUTOMATIC),
                text_threshold: Some(40),
                image_threshold: Some(70),
                dither: Some(Dither::Pairs),
                align: Some(Align::Center),
                valign: Some(VAlign::Top),
                line_distribution: Some(LineDistribution::Stack),
                line_spacing: LineSpacing::parse("1.2"),
                line_gap: Some(Length::Px(3)),
                ligatures: Some(Ligatures::All),
                direction: Some(Direction::Rtl),
                vbox: Some(VBox::Cap),
                tight_lines: Some(true),
                max_len: Some(Length::mm(60)),
                max_font_size: FontSize::parse("20.5"),
                min_font_size: Some(FontSize::points(6)),
                fixed_len: Some(Length::Px(300)),
                wrap: Some(true),
                rotate: Some(true),
                rotate_repeat: Some(false),
                angle: Some(Angle::ThreeQuarters),
                flag: Some(true),
                fold_marks: Some(false),
                cable_diameter: Some(Length::mm(5)),
                invert: Some(true),
                frame: Some(FrameStyle::Round),
                vertical: Some(true),
                column_gap: Some(Length::CentiMm(150)),
                vmargin: Some(Ends {
                    first: Length::mm(1),
                    second: Length::Px(2)
                }),
                measure_extra: Some("ÄÖÜ".into()),
                copies: Some(2),
                timeout: Some(0),
                markdown: Some(true),
                latex: Some(true),
                middlemark: Some(false),
                qr_ecc: Some(QrEcc::Q),
                chain: Some(true),
                auto_cut: Some(true),
                high_resolution: Some(true),
                compress: Some(true),
                halfcut: Some(true),
                full_width: Some(true),
                compensate_cut: Some(true),
                usb_serial: Some("000F1Z401370".into()),
                multi_label: Some(true),
                mirror: Some(true),
                cut_every: Some(0),
                preview: Some(true),
                debug: Some(false),
                quiet: Some(false),
                transport: Some(TransportKind::Bluetooth),
                bt_address: Some("EC:79:49:12:34:56".into()),
                bt_channel: Some(BtChannel::Fixed(2)),
                margin: Some(Ends::both(Length::mm(5))),
                model: Some("pt-p710bt".into()),
                lp_dpi: Some(300),
                lp_width_px: Some(100),
                lp_options: Some("-d Label".into()),
                bt_port: None,
            }
        );
        assert_eq!(
            parse("").unwrap(),
            ConfigValues {
                file: Some("c.toml".into()),
                ..ConfigValues::default()
            }
        );
    }

    #[test]
    fn q_187_words_of_numeric_keys() {
        let values = parse(
            "font-size = \"auto\"\ntext-threshold = \"auto\"\nmargin = \"auto\"\n\
             timeout = \"none\"\ncut-every = \"none\"\nqr-ecc = \"high\"",
        )
        .unwrap();
        assert_eq!(values.font_size, Some(FontSize::AUTOMATIC));
        assert_eq!((values.text_threshold, values.margin), (None, None));
        assert_eq!((values.timeout, values.cut_every), (Some(0), Some(0)));
        assert_eq!(values.qr_ecc, Some(QrEcc::H));
        assert_eq!(parse("timeout = \"auto\"").unwrap().timeout, None);
        // Q-200
        assert_eq!(
            parse("margin = \"1.5cm\"").unwrap().margin,
            Some(Ends::both(Length::mm(15)))
        );
        // only whole words (Q-188 (1)), `normal` is gone (Q-188 (5))
        for text in [
            "font-size = \"a\"",
            "font-size = \"none\"",
            "cut-every = \"auto\"",
            "margin = \"auto:5\"",
            "valign = \"t\"",
            "line-gap = \"normal\"",
        ] {
            assert!(error(text).contains("invalid value for"), "{text}");
        }
    }

    #[test]
    fn q_186_old_names_of_the_lengths_are_unknown() {
        for key in ["max-len", "fixed-len"] {
            assert_eq!(
                error(&format!("{key} = 60")),
                format!("config file 'c.toml': unknown key '{key}'")
            );
        }
    }

    #[test]
    fn q_142_two_values() {
        let two = Ends {
            first: Length::mm(3),
            second: Length::Px(20),
        };
        for text in ["margin = \"3:20px\"", "margin = [3, \"20px\"]"] {
            assert_eq!(parse(text).unwrap().margin, Some(two), "{text}");
        }
        for text in ["vmargin = \"3:20px\"", "vmargin = [3, \"20px\"]"] {
            assert_eq!(parse(text).unwrap().vmargin, Some(two), "{text}");
        }
        assert_eq!(
            parse("vmargin = 1").unwrap().vmargin,
            Some(Ends::both(Length::mm(1)))
        );
        for text in [
            "margin = [3]",
            "margin = [3, 1]",
            "margin = \"3:20px:4\"",
            "vmargin = [1, 2, 3]",
            "vmargin = true",
        ] {
            assert!(error(text).contains("invalid value"), "{text}");
        }
        // V29
        assert_eq!(
            error("font-margin = 3"),
            "config file 'c.toml': key 'font-margin' was removed, use 'vmargin'"
        );
    }

    #[test]
    fn fr_cli_13_margin_values() {
        for (text, margin) in [
            ("margin = 3", Length::mm(3)),
            ("margin = 2.5", Length::CentiMm(250)),
            ("margin = \"2,25mm\"", Length::CentiMm(225)),
            ("margin = \"20px\"", Length::Px(20)),
        ] {
            assert_eq!(
                parse(text).unwrap().margin,
                Some(Ends::both(margin)),
                "{text}"
            );
        }
    }

    #[test]
    fn fr_cfg_02_font_size_with_decimals() {
        // M9.11, Q-129: TOML integer or float with up to two decimal places
        for (text, size) in [
            ("font-size = 8", FontSize::points(8)),
            ("font-size = 8.5", FontSize::centi_points(850)),
            ("font-size = 8.25", FontSize::centi_points(825)),
            ("font-size = 144", FontSize::MAX),
        ] {
            assert_eq!(parse(text).unwrap().font_size, Some(size), "{text}");
        }
    }

    #[test]
    fn fr_txt_07_config_keys() {
        // M11.2: numbers and lengths as `font-size` and `margin`
        let values = parse("line-spacing = 2\nline-gap = 1.5").unwrap();
        // Q-138, Q-187: "auto" is the same as not set
        let auto = parse("line-spacing = \"auto\"\nline-gap = \"auto\"").unwrap();
        assert_eq!((auto.line_spacing, auto.line_gap), (None, None));
        assert_eq!(values.line_spacing, LineSpacing::parse("2"));
        assert_eq!(values.line_gap, Some(Length::CentiMm(150)));
        for text in [
            "valign = \"middle\"",
            "vbox = \"x-height\"",
            "ligatures = \"none\"",
            "ligatures = true",
            "direction = \"right\"",
            "valign = \"Top\"",
            "line-distribution = \"spread\"",
            "line-spacing = 0.4",
            "line-spacing = 5.5",
            "line-spacing = 1.234",
            "line-spacing = \"1.2\"",
            "line-gap = 21",
            "line-gap = \"301px\"",
            "line-gap = true",
        ] {
            assert!(
                error(text).starts_with("config file 'c.toml': invalid value for '"),
                "{text}"
            );
        }
    }

    #[test]
    fn q_141_measure_extra_key() {
        assert_eq!(
            parse("measure-extra = \"\"").unwrap().measure_extra,
            Some(String::new())
        );
        let long = format!("measure-extra = \"{}\"", "Ä".repeat(100));
        assert_eq!(parse(&long).unwrap().measure_extra, Some("Ä".repeat(100)));
        for text in [
            format!("measure-extra = \"{}\"", "Ä".repeat(101)),
            "measure-extra = \"Ä\\nÖ\"".to_owned(),
            "measure-extra = 1".to_owned(),
        ] {
            assert!(
                error(&text).starts_with("config file 'c.toml': invalid value for 'measure-extra'"),
                "{text}"
            );
        }
    }

    #[test]
    fn fr_cfg_04_invalid_values() {
        for (text, key) in [
            ("font = 1", "font"),
            ("font-size = -1", "font-size"),
            ("font-size = \"5\"", "font-size"),
            ("font-size = 8.125", "font-size"),
            ("font-size = 145", "font-size"),
            ("align = \"c\"", "align"),
            ("copies = 0", "copies"),
            ("copies = 4294967296", "copies"),
            ("timeout = -1", "timeout"),
            ("timeout = 4294967296", "timeout"),
            ("markdown = \"yes\"", "markdown"),
            ("latex = 1", "latex"),
            ("transport = \"serial\"", "transport"),
            ("bt-address = \"EC:79:49\"", "bt-address"),
            ("bt-channel = 0", "bt-channel"),
            ("bt-channel = \"Auto\"", "bt-channel"),
            ("bt-channel = \"2\"", "bt-channel"),
            ("bt-channel = 5000000000", "bt-channel"),
            ("margin = 1", "margin"),
            ("margin = 128", "margin"),
            ("margin = 2.555", "margin"),
            ("margin = \"13px\"", "margin"),
            ("margin = \"1801px\"", "margin"),
            ("high-resolution = 1", "high-resolution"),
            ("compress = \"on\"", "compress"),
            ("halfcut = 0", "halfcut"),
            ("full-width = 1", "full-width"),
            ("compensate-cut = 1", "compensate-cut"),
            ("usb-serial = \"\"", "usb-serial"),
            ("usb-serial = 1234", "usb-serial"),
            ("mirror = \"yes\"", "mirror"),
            ("cut-every = 100", "cut-every"),
            ("cut-every = -1", "cut-every"),
            ("margin = true", "margin"),
            ("model = \"PT-0000\"", "model"),
            ("model = \"PT-P700 (PLite Mode)\"", "model"),
            ("qr-ecc = \"x\"", "qr-ecc"),
            ("qr-ecc = 1", "qr-ecc"),
            ("lp-dpi = 0", "lp-dpi"),
            ("lp-width-px = 1.5", "lp-width-px"),
            ("lp-options = []", "lp-options"),
            ("lp-options = \"-d 'Label\"", "lp-options"),
        ] {
            assert_eq!(
                error(text),
                format!("config file 'c.toml': invalid value for '{key}'"),
                "{text}"
            );
        }
    }

    #[test]
    fn fr_cfg_04_unknown_key_and_print_commands() {
        for key in [
            "text",
            "writepng",
            "force-tape-width",
            "tape-width",
            "info",
            "colour",
            // renamed without alias (Q-124)
            "bluetooth-address",
            "precut",
        ] {
            assert_eq!(
                error(&format!("{key} = 1")),
                format!("config file 'c.toml': unknown key '{key}'")
            );
        }
        // tables are unknown keys too
        assert_eq!(
            error("[printer]\nmodel = \"PT-P710BT\""),
            "config file 'c.toml': unknown key 'printer'"
        );
    }

    #[test]
    fn fr_cfg_04_syntax_error_with_position() {
        assert!(error("font = \"Roboto\"\ncopies 2\n").starts_with("config file 'c.toml': "),);
        assert!(error("font = \"Roboto\"\ncopies 2\n").ends_with("at line 2, column 8"));
    }

    #[test]
    fn fr_ext_16_bluetooth_without_address() {
        let values = parse("transport = \"bluetooth\"").unwrap();
        assert_eq!(values.transport, Some(TransportKind::Bluetooth));
        assert_eq!(values.bt_address, None);
        for address in ["auto", "EC:79:49:12:34:56"] {
            let values = parse(&format!("bt-address = \"{address}\"")).unwrap();
            assert_eq!(values.bt_address.as_deref(), Some(address));
        }
        // only the whole word (FR-CLI-10)
        assert_eq!(
            error("bt-address = \"a\""),
            "config file 'c.toml': invalid value for 'bt-address'"
        );
    }

    #[test]
    fn fr_plt_02_keys_of_hidden_options_are_ignored() {
        let text = "bt-address = \"EC:79:49:12:34:56\"\nbt-channel = 2\nbt-port = \"COM5\"\n\
                    lp-options = \"-d x\"\ntransport = \"lp\"\n";
        let linux = parse(text).unwrap();
        assert_eq!(linux.bt_port, None);
        assert_eq!(linux.bt_channel, Some(BtChannel::Fixed(2)));
        let windows = parse_config(Path::new("c.toml"), text, Platform::Windows).unwrap();
        assert_eq!(
            (windows.bt_address, windows.bt_channel, windows.lp_options),
            (None, None, None)
        );
        assert_eq!(windows.bt_port.as_deref(), Some("COM5"));
        // no lp on Windows: the transport falls back to USB
        assert_eq!(windows.transport, None);
        let macos = parse_config(Path::new("c.toml"), text, Platform::MacOs).unwrap();
        assert_eq!(macos.transport, Some(TransportKind::Lp));
        // hidden keys are not even checked
        let invalid = "bt-port = 5\n";
        assert!(parse(invalid).is_ok());
        assert_eq!(
            parse_config(Path::new("c.toml"), invalid, Platform::MacOs)
                .unwrap_err()
                .to_string(),
            "config file 'c.toml': invalid value for 'bt-port'"
        );
    }

    #[test]
    fn fr_plt_02_bluetooth_requires_bt_port() {
        assert_eq!(
            parse_config(
                Path::new("c.toml"),
                "transport = \"bluetooth\"\nbt-address = \"EC:79:49:12:34:56\"",
                Platform::Windows
            )
            .unwrap_err()
            .to_string(),
            "config file 'c.toml': transport 'bluetooth' requires 'bt-port'"
        );
    }
}
