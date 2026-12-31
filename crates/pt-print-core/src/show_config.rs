// SPDX-License-Identifier: GPL-3.0-only
//! The effective configuration of `--show-config` (FR-EXT-19, Q-241 (9)): every key of the
//! configuration file with its value and where it comes from, as TOML that can be copied into the
//! file.

use std::fmt::Write as _;
use std::path::Path;

use toml::{Table, Value};

use crate::config::{ConfigValues, set};
use crate::options::OptionId;
use crate::platform::Platform;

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
/// of the command line by key; `debug_and_quiet`: both as they are in effect
/// ([`crate::debug_and_quiet`]), as an option of the command line can switch off the other one of
/// the file.
pub fn show_config(
    file: Option<(&Path, &str)>,
    given: &[(OptionId, GivenValue)],
    (debug, quiet): (bool, bool),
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
    for option in OptionId::keys().filter(|key| platform.supports(*key)) {
        let key = option.long();
        let from_command_line = given
            .iter()
            .rev()
            .filter(|(given_key, _)| *given_key == option)
            .find_map(|(_, value)| to_toml(option, value));
        let switched_off = match option {
            OptionId::Debug => !debug,
            OptionId::Quiet => !quiet,
            _ => false,
        };
        let line = if let Some(value) = from_command_line {
            Some((value, "command line"))
        } else if switched_off && table.get(key) == Some(&Value::Boolean(true)) {
            Some((Value::Boolean(false), "command line"))
        } else if let Some(value) = table.get(key) {
            Some((value.clone(), "config file"))
        } else if all {
            option.default_value().map(|value| (value, "default"))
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

/// The TOML value of a command-line value: a switch as boolean if the key takes one; a text as the
/// first of integer, number and string that the configuration file accepts for `key`, else as
/// string.
fn to_toml(key: OptionId, value: &GivenValue) -> Option<Value> {
    let text = match value {
        GivenValue::Switch(on) => {
            let value = Value::Boolean(*on);
            return set(&mut ConfigValues::default(), key, &value).then_some(value);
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
        .find(|candidate| set(&mut ConfigValues::default(), key, candidate));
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
        let mut text = String::new();
        for key in OptionId::keys() {
            if let Some(default) = key.default_value() {
                let _ = writeln!(text, "{} = {}", key.long(), toml_text(&default));
            }
        }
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
            (OptionId::FontSize, GivenValue::Text("8,5".to_owned())),
            (OptionId::Align, GivenValue::Text("right".to_owned())),
            (OptionId::Markdown, GivenValue::Switch(false)),
            (OptionId::Copies, GivenValue::Text("2".to_owned())),
            (OptionId::Copies, GivenValue::Text("3".to_owned())),
            (OptionId::Margin, GivenValue::Text("20px".to_owned())),
        ];
        let file = "font = \"Roboto:bold\"\nmarkdown = true\nvmargin = [1, 2]\n";
        let text = show_config(
            Some((Path::new("c.toml"), file)),
            &given,
            (false, false),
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
        let all = show_config(None, &[], (false, false), Platform::Linux, true);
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
        let windows = show_config(None, &[], (false, false), Platform::Windows, true);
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
