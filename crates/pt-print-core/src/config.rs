// SPDX-License-Identifier: GPL-3.0-only
//! Values from the configuration file (FR-CFG-02, FR-CFG-04): parsing and checking (ADR 0009).
//!
//! The CLI finds and reads the file; [`parse_config`] turns its text into [`ConfigValues`]. The
//! keys are checked one by one (not with serde), so that each error names its key exactly as
//! FR-CFG-04 requires.

use std::path::{Path, PathBuf};

use pt_print_protocol::device;
use pt_print_render::{
    Dither, Ends, FontSetting, FrameStyle, JobSettings, Length, MAX_TEXT_THRESHOLD, QrEcc, Setting,
    SymbolFonts, measure_extra_valid,
};
use toml::{Table, Value};

use crate::arguments::TransportKind;
use crate::global::{Auto, GlobalOptions, Switch};
use crate::options::OptionId;
use crate::platform::Platform;
use crate::request::{BtChannel, MAX_CUT_EVERY, MAX_LP_DPI, MAX_LP_WIDTH_PX};
use crate::settings::{AUTO, NONE, setting};
use crate::validate::{is_bluetooth_value, margin_possible};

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
    #[error("config file '{}': key '{key}' was removed, use '{}'", .file.display(), .instead.long())]
    RemovedKey {
        /// The file.
        file: PathBuf,
        /// The key.
        key: String,
        /// The key to use instead.
        instead: OptionId,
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
    #[error("config file '{}': transport 'bluetooth' requires '{}'", .file.display(), .key.long())]
    BluetoothWithoutAddress {
        /// The file.
        file: PathBuf,
        /// The missing key of the platform.
        key: OptionId,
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
/// assert_eq!(values.job.fonts.font, "Roboto:bold");
/// assert_eq!(values.global.copies, Some(2));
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
        // V29: removed in M11.5 (Q-128)
        if key == OptionId::FontMargin.long() {
            return Err(ConfigError::RemovedKey {
                file: file.to_owned(),
                key: key.clone(),
                instead: OptionId::VMargin,
            });
        }
        let option = OptionId::of_key(key).ok_or_else(|| ConfigError::UnknownKey {
            file: file.to_owned(),
            key: key.clone(),
        })?;
        if platform.supports(option) && !set(&mut values, option, value) {
            return Err(ConfigError::InvalidValue {
                file: file.to_owned(),
                key: key.clone(),
            });
        }
    }
    // FR-CLI-12, Q-85
    if values.global.switches.is_on(Switch::Quiet) && values.global.switches.is_on(Switch::Debug) {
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
        && values.global.bt_port.is_none()
    {
        return Err(ConfigError::BluetoothWithoutAddress {
            file: file.to_owned(),
            key: platform.bluetooth_option(),
        });
    }
    Ok(values)
}

/// Sets one key; `false` for a wrong type or value.
pub(crate) fn set(values: &mut ConfigValues, option: OptionId, value: &Value) -> bool {
    let global = &mut values.global;
    if let Some(switch) = Switch::of(option) {
        let Some(on) = value.as_bool() else {
            return false;
        };
        global.switches.set(switch, on);
        return true;
    }
    match option {
        OptionId::TextThreshold => assign(
            &mut global.text_threshold,
            or_auto(value, |value| int(value, 1, MAX_TEXT_THRESHOLD)),
        ),
        // Q-141
        OptionId::MeasureExtra => assign(
            &mut global.measure_extra,
            string(value).filter(|extra| measure_extra_valid(extra)),
        ),
        OptionId::Copies => assign(&mut global.copies, int(value, 1, u32::MAX)),
        OptionId::Timeout => assign(
            &mut global.timeout,
            or_auto(value, |value| {
                or_none(value, |value| int(value, 0, u32::MAX))
            }),
        ),
        OptionId::QrEcc => assign(
            &mut global.qr_ecc,
            value.as_str().and_then(QrEcc::parse_level),
        ),
        OptionId::CutEvery => assign(
            &mut global.cut_every,
            or_none(value, |value| int(value, 0, MAX_CUT_EVERY)),
        ),
        OptionId::Transport => assign(
            &mut values.transport,
            value.as_str().and_then(TransportKind::parse),
        ),
        OptionId::BtAddress => assign(
            &mut global.bt_address,
            string(value).filter(|address| is_bluetooth_value(address)),
        ),
        // FR-BT-03: a number or "auto"
        OptionId::BtChannel => assign(
            &mut global.bt_channel,
            or_auto(value, |value| int(value, 1, u32::MAX))
                .map(|channel| channel.fixed().map_or(BtChannel::Auto, BtChannel::Fixed)),
        ),
        OptionId::BtPort => assign(&mut global.bt_port, not_empty(value)),
        OptionId::Margin => assign(
            &mut global.margin,
            or_auto(value, |value| {
                ends(value).filter(|margin| margin_possible(*margin))
            }),
        ),
        // Q-207
        OptionId::UsbSerial => assign(&mut global.usb_serial, or_auto(value, not_empty)),
        OptionId::Model => assign(
            &mut global.model,
            string(value).filter(|model| device::find_by_name(model).is_some()),
        ),
        OptionId::LpDpi => assign(&mut global.lp_dpi, int(value, 1, MAX_LP_DPI)),
        OptionId::LpWidthPx => assign(&mut global.lp_width_px, int(value, 1, MAX_LP_WIDTH_PX)),
        OptionId::LpOptions => assign(
            &mut global.lp_options,
            string(value).filter(|options| shlex::split(options).is_some()),
        ),
        // the settings of FR-CLI-03
        _ => {
            let Some(setting) = file_setting(option, value) else {
                return false;
            };
            values.job.apply(setting);
            true
        }
    }
}

/// The setting of a key of FR-CLI-03: a switch, a number or a string with the value of the option
/// (only whole words, Q-188 (1)).
fn file_setting(option: OptionId, value: &Value) -> Option<Setting> {
    let text = match (option, value) {
        // any text, a font that does not exist is an error later
        (OptionId::Font, _) => return string(value).map(FontSetting::Font).map(Setting::Font),
        (OptionId::CodeFont, _) => {
            return string(value).map(FontSetting::CodeFont).map(Setting::Font);
        }
        (OptionId::SymbolFonts, _) => {
            let fonts = symbol_fonts(value).map(FontSetting::SymbolFonts);
            return fonts.map(Setting::Font);
        }
        // M11.5, Q-142
        (OptionId::VMargin, _) => return ends(value).map(Setting::VMargin),
        // `true` is the option without a value (FR-OUT-09, FR-EXT-11)
        (OptionId::Frame, Value::Boolean(true)) => {
            return Some(Setting::Frame(Some(FrameStyle::default())));
        }
        (OptionId::Dither, Value::Boolean(true)) => {
            return Some(Setting::Dither(Dither::Pairs));
        }
        (_, Value::Boolean(on)) => {
            let off = option.switched_off()?;
            return setting(if *on { option } else { off }, "");
        }
        // an empty string is no switch
        (_, Value::String(text)) if text.is_empty() => return None,
        (OptionId::Angle | OptionId::ImageThreshold, Value::Integer(number)) => number.to_string(),
        (OptionId::Angle | OptionId::ImageThreshold, _) => return None,
        // numbers, besides `"auto"` and `"none"`
        (
            OptionId::LineSpacing
            | OptionId::FontSize
            | OptionId::MaxFontSize
            | OptionId::MinFontSize,
            Value::String(text),
        ) if ![AUTO, NONE].contains(&text.as_str()) => return None,
        (_, Value::String(text)) => text.clone(),
        (_, value) => number(value)?,
    };
    setting(option, &text)
}

/// `"auto"` (the program chooses, as without the key) or what `read` takes (Q-187, Q-188 (1)).
fn or_auto<T>(value: &Value, read: impl Fn(&Value) -> Option<T>) -> Option<Auto<T>> {
    if value.as_str() == Some(AUTO) {
        Some(Auto::Auto)
    } else {
        read(value).map(Auto::Fixed)
    }
}

/// `"none"` (off) as 0 or what `read` takes (Q-187, Q-188 (1)).
fn or_none(value: &Value, read: impl Fn(&Value) -> Option<u32>) -> Option<u32> {
    if value.as_str() == Some(NONE) {
        Some(0)
    } else {
        read(value)
    }
}

fn assign<T>(target: &mut Option<T>, value: Option<T>) -> bool {
    let ok = value.is_some();
    *target = value;
    ok
}

fn string(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

fn not_empty(value: &Value) -> Option<String> {
    string(value).filter(|text| !text.is_empty())
}

/// A number as text.
fn number(value: &Value) -> Option<String> {
    match value {
        Value::Integer(number) => Some(number.to_string()),
        Value::Float(number) => Some(number.to_string()),
        _ => None,
    }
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
    let text = number(value).or_else(|| string(value))?;
    Length::parse(&text)
}

/// An integer in `min..=max`, converted to the field type.
fn int<T: TryFrom<i64> + Into<i64>>(value: &Value, min: i64, max: T) -> Option<T> {
    value
        .as_integer()
        .filter(|number| (min..=max.into()).contains(number))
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

/// The defaults from the configuration file (FR-CFG-02).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigValues {
    /// The file the values come from (for messages).
    pub file: Option<PathBuf>,
    /// The options that count for the whole call.
    pub global: GlobalOptions,
    /// `transport`.
    pub transport: Option<TransportKind>,
    /// The settings before the first of their options (FR-CLI-03).
    pub job: JobSettings,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::global::Switches;
    use pt_print_render::{
        Align, Angle, Direction, FontSettings, FontSize, Ligatures, LineDistribution, LineSpacing,
        VAlign, VBox,
    };

    fn parse(text: &str) -> Result<ConfigValues, ConfigError> {
        parse_config(Path::new("c.toml"), text, Platform::Linux)
    }

    fn error(text: &str) -> String {
        parse(text).unwrap_err().to_string()
    }

    #[test]
    fn fr_cli_12_quiet_and_debug_in_the_file() {
        assert!(
            parse("quiet = true")
                .unwrap()
                .global
                .switches
                .is_on(Switch::Quiet)
        );
        assert_eq!(
            parse("quiet = true\ndebug = true").unwrap_err().to_string(),
            "config file 'c.toml': 'quiet' and 'debug' can't be used together"
        );
        assert!(parse("quiet = true\ndebug = false").is_ok());
    }

    #[test]
    fn fr_bt_03_config_auto() {
        assert_eq!(
            parse("bt-channel = \"auto\"").unwrap().global.bt_channel,
            Some(BtChannel::Auto)
        );
    }

    #[test]
    fn fr_cfg_02_symbol_fonts() {
        // Q-218
        let fonts = |value: &str| {
            parse(&format!("symbol-fonts = {value}")).map(|v| v.job.fonts.symbol_fonts)
        };
        assert_eq!(fonts("\"auto\"").unwrap(), SymbolFonts::default());
        assert_eq!(
            fonts("\"A:bold, auto\"").unwrap(),
            SymbolFonts::from_list(["A:bold", "auto"]).unwrap()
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
            row-gap = 0.5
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
                transport: Some(TransportKind::Bluetooth),
                global: GlobalOptions {
                    switches: Switches::from_iter([
                        (Switch::Markdown, true),
                        (Switch::Latex, true),
                        (Switch::Middlemark, false),
                        (Switch::Chain, true),
                        (Switch::AutoCut, true),
                        (Switch::HighResolution, true),
                        (Switch::Compress, true),
                        (Switch::Halfcut, true),
                        (Switch::FullWidth, true),
                        (Switch::CompensateCut, true),
                        (Switch::MultiLabel, true),
                        (Switch::Mirror, true),
                        (Switch::Preview, true),
                        (Switch::Debug, false),
                        (Switch::Quiet, false),
                    ]),
                    text_threshold: Some(Auto::Fixed(40)),
                    measure_extra: Some("ÄÖÜ".into()),
                    copies: Some(2),
                    timeout: Some(Auto::Fixed(0)),
                    qr_ecc: Some(QrEcc::Q),
                    usb_serial: Some(Auto::Fixed("000F1Z401370".into())),
                    cut_every: Some(0),
                    bt_address: Some("EC:79:49:12:34:56".into()),
                    bt_channel: Some(BtChannel::Fixed(2)),
                    margin: Some(Auto::Fixed(Ends::both(Length::mm(5)))),
                    model: Some("pt-p710bt".into()),
                    lp_dpi: Some(300),
                    lp_width_px: Some(100),
                    lp_options: Some("-d Label".into()),
                    bt_port: None
                },
                job: JobSettings {
                    fonts: FontSettings {
                        font: "Roboto:bold".into(),
                        code_font: "Noto Sans Mono".into(),
                        symbol_fonts: SymbolFonts::from_list(["a,b.ttf", "auto"]).unwrap(),
                        size: FontSize::AUTOMATIC,
                    },
                    align: Some(Align::Center),
                    image_threshold: Some(70),
                    dither: Dither::Pairs,
                    valign: VAlign::Top,
                    distribution: LineDistribution::Stack,
                    line_spacing: LineSpacing::parse("1.2"),
                    line_gap: Some(Length::Px(3)),
                    ligatures: Ligatures::All,
                    direction: Direction::Rtl,
                    vbox: VBox::Cap,
                    tight_lines: true,
                    max_len: Some(Length::mm(60)),
                    max_font_size: FontSize::parse("20.5"),
                    min_font_size: Some(FontSize::points(6)),
                    fixed_len: Some(Length::Px(300)),
                    wrap: true,
                    rotate: true,
                    rotate_repeat: false,
                    angle: Angle::ThreeQuarters,
                    flag: true,
                    fold_marks: false,
                    cable_diameter: Some(Length::mm(5)),
                    invert: true,
                    frame: Some(FrameStyle::Round),
                    upright: true,
                    column_gap: Some(Length::CentiMm(150)),
                    vmargin: Ends {
                        first: Length::mm(1),
                        second: Length::Px(2)
                    },
                    row_gap: Length::CentiMm(50),
                    ..JobSettings::default()
                }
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

    /// FR-CFG-03: the command line wins for every option; a field that `or` forgot would differ.
    #[test]
    fn fr_cfg_03_command_line_wins() {
        let read = |numbers: [&str; 9], on: bool| {
            let [
                threshold,
                extra,
                copies,
                ecc,
                cut,
                address,
                channel,
                serial,
                model,
            ] = numbers;
            let mut text = format!(
                "text-threshold = {threshold}\nmeasure-extra = \"{extra}\"\ncopies = {copies}\n\
                 timeout = {copies}\nqr-ecc = \"{ecc}\"\ncut-every = {cut}\n\
                 bt-address = \"EC:79:49:12:34:{address}\"\nbt-channel = {channel}\n\
                 usb-serial = \"{serial}\"\nmargin = {copies}\nmodel = \"{model}\"\n\
                 lp-dpi = {copies}\nlp-width-px = {copies}\nlp-options = \"-d {extra}\"\n"
            );
            for key in OptionId::keys() {
                if let Some(switch) = Switch::of(key) {
                    let on = on != (switch == Switch::Quiet);
                    text.extend([key.long(), " = ", &on.to_string(), "\n"]);
                }
            }
            let mut global = parse(&text).unwrap().global;
            global.bt_port = Some(extra.to_owned());
            global
        };
        let own = read(
            ["40", "A", "2", "low", "1", "01", "1", "X1", "PT-P710BT"],
            true,
        );
        let file = read(
            ["50", "B", "3", "high", "2", "02", "2", "X2", "PT-P750W"],
            false,
        );
        assert_eq!(own.clone().or(file.clone()), own);
        assert_eq!(GlobalOptions::default().or(file.clone()), file);
    }

    #[test]
    fn q_187_words_of_numeric_keys() {
        let values = parse(
            "font-size = \"auto\"\ntext-threshold = \"auto\"\nmargin = \"auto\"\n\
             timeout = \"none\"\ncut-every = \"none\"\nqr-ecc = \"high\"",
        )
        .unwrap();
        assert_eq!(values.job.fonts.size, FontSize::AUTOMATIC);
        assert_eq!(
            (values.global.text_threshold, values.global.margin),
            (Some(Auto::Auto), Some(Auto::Auto))
        );
        assert_eq!(
            (values.global.timeout, values.global.cut_every),
            (Some(Auto::Fixed(0)), Some(0))
        );
        assert_eq!(values.global.qr_ecc, Some(QrEcc::H));
        assert_eq!(
            parse("timeout = \"auto\"").unwrap().global.timeout,
            Some(Auto::Auto)
        );
        // Q-200
        assert_eq!(
            parse("margin = \"1.5cm\"").unwrap().global.margin,
            Some(Auto::Fixed(Ends::both(Length::mm(15))))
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
            assert_eq!(
                parse(text).unwrap().global.margin,
                Some(Auto::Fixed(two)),
                "{text}"
            );
        }
        for text in ["vmargin = \"3:20px\"", "vmargin = [3, \"20px\"]"] {
            assert_eq!(parse(text).unwrap().job.vmargin, two, "{text}");
        }
        assert_eq!(
            parse("vmargin = 1").unwrap().job.vmargin,
            Ends::both(Length::mm(1))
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
                parse(text).unwrap().global.margin,
                Some(Auto::Fixed(Ends::both(margin))),
                "{text}"
            );
        }
    }

    #[test]
    fn fr_cfg_02_font_size_with_decimals() {
        // M9.11, Q-129: TOML integer or float with up to two decimal places
        for (text, size) in [
            ("font-size = 0.0", FontSize::AUTOMATIC),
            ("font-size = 0.1", FontSize::centi_points(10)),
            ("font-size = 8", FontSize::points(8)),
            ("font-size = 8.0", FontSize::points(8)),
            ("font-size = 8.5", FontSize::centi_points(850)),
            ("font-size = 8.25", FontSize::centi_points(825)),
            ("font-size = 144", FontSize::MAX),
        ] {
            assert_eq!(parse(text).unwrap().job.fonts.size, size, "{text}");
        }
    }

    #[test]
    fn fr_txt_07_config_keys() {
        // M11.2: numbers and lengths as `font-size` and `margin`
        let values = parse("line-spacing = 2\nline-gap = 1.5").unwrap();
        // Q-138, Q-187: "auto" is the same as not set
        let auto = parse("line-spacing = \"auto\"\nline-gap = \"auto\"").unwrap();
        assert_eq!((auto.job.line_spacing, auto.job.line_gap), (None, None));
        assert_eq!(values.job.line_spacing, LineSpacing::parse("2"));
        assert_eq!(values.job.line_gap, Some(Length::CentiMm(150)));
        let decimal = parse("line-spacing = 1.5").unwrap();
        assert_eq!(decimal.job.line_spacing, LineSpacing::parse("1.5"));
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
            parse("measure-extra = \"\"").unwrap().global.measure_extra,
            Some(String::new())
        );
        let long = format!("measure-extra = \"{}\"", "Ä".repeat(100));
        assert_eq!(
            parse(&long).unwrap().global.measure_extra,
            Some("Ä".repeat(100))
        );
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
            ("font-size = 144.01", "font-size"),
            ("font-size = 145", "font-size"),
            ("font-size = nan", "font-size"),
            ("font-size = inf", "font-size"),
            ("line-spacing = 0.4", "line-spacing"),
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
        assert_eq!(values.global.bt_address, None);
        for address in ["auto", "EC:79:49:12:34:56"] {
            let values = parse(&format!("bt-address = \"{address}\"")).unwrap();
            assert_eq!(values.global.bt_address.as_deref(), Some(address));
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
        assert_eq!(linux.global.bt_port, None);
        assert_eq!(linux.global.bt_channel, Some(BtChannel::Fixed(2)));
        let windows = parse_config(Path::new("c.toml"), text, Platform::Windows).unwrap();
        assert_eq!(
            (
                windows.global.bt_address,
                windows.global.bt_channel,
                windows.global.lp_options
            ),
            (None, None, None)
        );
        assert_eq!(windows.global.bt_port.as_deref(), Some("COM5"));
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
