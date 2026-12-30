// SPDX-License-Identifier: GPL-3.0-only
//! The effective configuration of `--show-config` (FR-EXT-19, Q-241 (9)): every key of the
//! configuration file with its value and where it comes from, as TOML that can be copied into the
//! file.

use std::fmt::Write as _;
use std::path::Path;

use toml::{Table, Value};

use crate::config::{ConfigValues, hidden_key, set};
use crate::platform::Platform;

/// The keys of the configuration file in the order of the README (FR-CFG-02), each with its
/// default as TOML, or `None` if it has none.
pub const CONFIG_KEYS: &[(&str, Option<&str>)] = &[
    ("font", Some("\"auto\"")),
    ("code-font", Some("\"auto\"")),
    ("symbol-fonts", Some("\"auto\"")),
    ("ligatures", Some("\"standard\"")),
    ("direction", Some("\"auto\"")),
    ("font-size", Some("\"auto\"")),
    ("text-threshold", Some("\"auto\"")),
    ("image-threshold", Some("50")),
    ("dither", Some("false")),
    ("vmargin", None),
    ("invert", Some("false")),
    ("frame", None),
    ("align", None),
    ("valign", Some("\"center\"")),
    ("line-distribution", Some("\"around\"")),
    ("line-spacing", Some("\"auto\"")),
    ("line-gap", Some("\"auto\"")),
    ("vbox", Some("\"ink\"")),
    ("tight-lines", Some("false")),
    ("max-length", Some("\"none\"")),
    ("fixed-length", Some("\"none\"")),
    ("wrap", Some("false")),
    ("rotate", Some("false")),
    ("rotate-repeat", Some("false")),
    ("angle", Some("90")),
    ("vertical", Some("false")),
    ("column-gap", Some("\"auto\"")),
    ("flag", Some("false")),
    ("cable-diameter", Some("\"none\"")),
    ("fold-marks", Some("true")),
    ("max-font-size", Some("\"none\"")),
    ("min-font-size", Some("4")),
    ("measure-extra", Some("\"\"")),
    ("qr-ecc", Some("\"medium\"")),
    ("copies", Some("1")),
    ("timeout", Some("\"auto\"")),
    ("markdown", Some("false")),
    ("latex", Some("false")),
    ("middlemark", Some("false")),
    ("chain", Some("false")),
    ("auto-cut", Some("false")),
    ("cut-every", Some("1")),
    ("halfcut", Some("false")),
    ("high-resolution", Some("false")),
    ("compress", Some("false")),
    ("mirror", Some("false")),
    ("full-width", Some("false")),
    ("compensate-cut", Some("false")),
    ("multi-label", Some("false")),
    ("preview", Some("false")),
    ("debug", Some("false")),
    ("quiet", Some("false")),
    ("transport", Some("\"usb\"")),
    ("bt-address", None),
    ("bt-channel", Some("\"auto\"")),
    ("bt-port", None),
    ("usb-serial", Some("\"auto\"")),
    ("margin", Some("\"auto\"")),
    ("model", Some("\"PT-P710BT\"")),
    ("lp-dpi", Some("203")),
    ("lp-width-px", Some("203")),
    ("lp-options", Some("\"\"")),
];

/// A value of the command line for a key: a switch, or the text given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GivenValue {
    /// `-m` (`true`) or `--no-markdown` (`false`).
    Switch(bool),
    /// The value as given, words in full.
    Text(String),
}

/// The output of `--show-config`: a comment naming the file, then one line per key with a value
/// from the file or the command line; with `all` (`-v`) also the defaults and, as comments, the
/// keys without a value. Keys of options that `platform` hides are left out.
///
/// `file`: the file and its text, already checked by [`crate::parse_config`]; `given`: the values
/// of the command line by key.
pub fn show_config(
    file: Option<(&Path, &str)>,
    given: &[(String, GivenValue)],
    platform: Platform,
    all: bool,
) -> String {
    let table: Table = file
        .and_then(|(_, text)| text.parse().ok())
        .unwrap_or_default();
    let mut text = match file {
        Some((path, _)) => format!("# config file '{}'\n", path.display()),
        None => "# no config file\n".to_owned(),
    };
    for &(key, default) in CONFIG_KEYS {
        if hidden_key(key).is_some_and(|option| !platform.supports(option)) {
            continue;
        }
        let from_command_line = given
            .iter()
            .rev()
            .filter(|(given_key, _)| given_key == key)
            .find_map(|(_, value)| to_toml(key, value));
        let line = if let Some(value) = from_command_line {
            Some((value, "command line"))
        } else if let Some(value) = table.get(key) {
            Some((value.clone(), "config file"))
        } else if all {
            default
                .and_then(default_value)
                .map(|value| (value, "default"))
        } else {
            None
        };
        match line {
            Some((value, source)) => {
                let _ = writeln!(text, "{key} = {}  # {source}", toml_text(&value));
            }
            None if all => {
                let _ = writeln!(text, "# {key}: not set");
            }
            None => {}
        }
    }
    text
}

/// The value of a default of [`CONFIG_KEYS`].
fn default_value(default: &str) -> Option<Value> {
    let mut table: Table = format!("value = {default}").parse().ok()?;
    table.remove("value")
}

/// The TOML value of a command-line value: a switch as boolean if the key takes one (not
/// `--no-frame`); a text as the first of integer, number and string that the configuration file
/// accepts for `key`, else as string.
fn to_toml(key: &str, value: &GivenValue) -> Option<Value> {
    let text = match value {
        GivenValue::Switch(on) => {
            let value = Value::Boolean(*on);
            return (set(&mut ConfigValues::default(), key, &value) == Some(true)).then_some(value);
        }
        GivenValue::Text(text) => text,
    };
    let candidates = [
        text.parse::<i64>().ok().map(Value::Integer),
        text.replace(',', ".").parse::<f64>().ok().map(Value::Float),
        Some(Value::String(text.clone())),
    ];
    let accepted = candidates
        .iter()
        .flatten()
        .find(|candidate| set(&mut ConfigValues::default(), key, candidate) == Some(true));
    Some(
        accepted
            .cloned()
            .unwrap_or_else(|| Value::String(text.clone())),
    )
}

/// A value in TOML notation; the `toml` crate is used without its writer (NFR-15).
fn toml_text(value: &Value) -> String {
    match value {
        Value::String(text) => {
            let mut quoted = String::from("\"");
            for character in text.chars() {
                match character {
                    '"' => quoted.push_str("\\\""),
                    '\\' => quoted.push_str("\\\\"),
                    '\n' => quoted.push_str("\\n"),
                    '\t' => quoted.push_str("\\t"),
                    control if control.is_control() => {
                        let _ = write!(quoted, "\\u{:04X}", u32::from(control));
                    }
                    other => quoted.push(other),
                }
            }
            quoted.push('"');
            quoted
        }
        Value::Integer(number) => number.to_string(),
        Value::Float(number) => {
            let text = number.to_string();
            if text.contains(['.', 'e', 'E']) || !number.is_finite() {
                text
            } else {
                format!("{text}.0")
            }
        }
        Value::Boolean(on) => on.to_string(),
        Value::Array(values) => {
            let values: Vec<String> = values.iter().map(toml_text).collect();
            format!("[{}]", values.join(", "))
        }
        Value::Datetime(datetime) => datetime.to_string(),
        Value::Table(table) => {
            let entries: Vec<String> = table
                .iter()
                .map(|(key, value)| format!("{key} = {}", toml_text(value)))
                .collect();
            format!("{{ {} }}", entries.join(", "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arguments, parse_config, resolve};

    /// FR-EXT-19: a file with every default gives the same request as no file.
    #[test]
    fn fr_ext_19_defaults_are_the_defaults() {
        let text: String = CONFIG_KEYS
            .iter()
            .filter_map(|(key, default)| default.map(|default| format!("{key} = {default}\n")))
            .collect();
        let file = Path::new("defaults.toml");
        let values = parse_config(file, &text, Platform::Linux).unwrap();
        let args = Arguments {
            platform: Platform::Linux,
            ..Arguments::default()
        };
        let with_defaults = resolve(&args, &values);
        let without = resolve(&args, &ConfigValues::default());
        // not set: the same defaults, applied later (FR-LAY-03, FR-EXT-11)
        let with_defaults = format!("{with_defaults:?}")
            .replace("min_font_size: Some(FontSize(400))", "min_font_size: None")
            .replace("image_threshold: Some(50)", "image_threshold: None");
        assert_eq!(with_defaults, format!("{without:?}"));
    }

    #[test]
    fn fr_ext_19_command_line_file_default() {
        let given = [
            ("font-size".to_owned(), GivenValue::Text("8,5".to_owned())),
            ("align".to_owned(), GivenValue::Text("right".to_owned())),
            ("markdown".to_owned(), GivenValue::Switch(false)),
            ("copies".to_owned(), GivenValue::Text("2".to_owned())),
            ("copies".to_owned(), GivenValue::Text("3".to_owned())),
            ("margin".to_owned(), GivenValue::Text("20px".to_owned())),
        ];
        let file = "font = \"Roboto:bold\"\nmarkdown = true\nvmargin = [1, 2]\n";
        let text = show_config(
            Some((Path::new("c.toml"), file)),
            &given,
            Platform::Linux,
            false,
        );
        assert_eq!(
            text,
            "# config file 'c.toml'\n\
             font = \"Roboto:bold\"  # config file\n\
             font-size = 8.5  # command line\n\
             vmargin = [1, 2]  # config file\n\
             align = \"right\"  # command line\n\
             copies = 3  # command line\n\
             markdown = false  # command line\n\
             margin = \"20px\"  # command line\n"
        );
        // -v: every key, the defaults and those without one
        let all = show_config(None, &[], Platform::Linux, true);
        assert!(
            all.starts_with("# no config file\nfont = \"auto\"  # default\n"),
            "{all}"
        );
        assert!(all.contains("\n# vmargin: not set\n"), "{all}");
        assert!(all.contains("\nangle = 90  # default\n"), "{all}");
        // keys of other platforms are left out
        assert!(
            all.contains("bt-address") && !all.contains("bt-port"),
            "{all}"
        );
        let windows = show_config(None, &[], Platform::Windows, true);
        assert!(!windows.contains("bt-address") && windows.contains("bt-port"));
    }

    #[test]
    fn fr_ext_19_toml_text() {
        let text = |value: Value| toml_text(&value);
        assert_eq!(text(Value::String("a\"b\\c\n".into())), r#""a\"b\\c\n""#);
        assert_eq!(text(Value::Float(2.0)), "2.0");
        assert_eq!(text(Value::Float(1.5)), "1.5");
        assert_eq!(
            text(Value::Array(vec![Value::Integer(1), "x".into()])),
            "[1, \"x\"]"
        );
    }
}
