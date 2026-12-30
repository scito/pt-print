// SPDX-License-Identifier: GPL-3.0-only
//! Shell completion (FR-EXT-12, ADR 0025): the shell runs `pt-print` with the environment variable
//! `COMPLETE`, which prints the script for the shell or the suggestions for a command line.

use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use clap::builder::{Resettable, Str};
use clap::{Arg, Command};
use clap_complete::engine::{
    ArgValueCandidates, ArgValueCompleter, CompletionCandidate, PathCompleter, complete,
};
use clap_complete::env::{CompleteEnv, EnvCompleter, Fish, Shells, Zsh};
use pt_print_core::{
    Angle, BluetoothConnector, DeviceDiscovery, FontProvider, OptionId, Platform, SystemFonts,
    bluetooth_connector, list_connected, list_paired_within, supported_printers, tape_widths,
    usb_discovery,
};

use crate::args::{self, PROGRAM};
use crate::exit;

/// How long finding values may take; then there are none (Q-228 (6)).
const LIMIT: Duration = Duration::from_millis(500);

/// The limit of `bluetoothctl`: shorter, so that it is stopped before the program ends.
const PAIRED_LIMIT: Duration = Duration::from_millis(400);

/// Answers the shell if it set `COMPLETE`, and returns the exit code; `None` for a normal run.
pub fn answer(args: impl Iterator<Item = OsString>) -> Option<u8> {
    let args: Vec<OsString> = args.collect();
    if args.is_empty() {
        return None;
    }
    let current_dir = std::env::current_dir().ok();
    let answered = CompleteEnv::with_factory(|| command(Platform::current()))
        .shells(Shells(&[
            &Bash,
            &Unquoted(Fish),
            &PowerShell,
            &Unquoted(Zsh),
        ]))
        .try_complete(args, current_dir.as_deref());
    match answered {
        Ok(true) => Some(exit::SUCCESS),
        Ok(false) => None,
        Err(error) => {
            // Without stderr there is nothing left to report.
            let text = error.to_string();
            let text = text.trim_start_matches("error: ").trim_end();
            let _ = writeln!(io::stderr(), "{PROGRAM}: {text}");
            Some(exit::USAGE)
        }
    }
}

/// The options to suggest, as `--help` shows them: without aliases and hidden options, which
/// `clap_complete` would suggest if nothing else matches (Q-228 (3)).
fn command(platform: Platform) -> Command {
    let options = args::program_command(platform);
    let options = options
        .get_arguments()
        .filter(|arg| !arg.is_hide_set())
        .map(|arg| with_values(arg.clone().alias(Resettable::<Str>::Reset)));
    Command::new(PROGRAM)
        .version(env!("PT_PRINT_VERSION"))
        .disable_help_flag(true)
        .disable_version_flag(true)
        .args(options)
}

/// Adds the values to suggest to an option.
fn with_values(arg: Arg) -> Arg {
    let Some(option) = args::option_of(&arg) else {
        return arg;
    };
    let words = args::words(option);
    let find: fn() -> Vec<CompletionCandidate> = match option {
        OptionId::Font => return arg.add(ArgValueCompleter::new(font_or_file)),
        OptionId::TextFile | OptionId::Config | OptionId::Data => {
            return arg.add(ArgValueCompleter::new(PathCompleter::file()));
        }
        OptionId::Image | OptionId::ImageScaled | OptionId::WritePng => {
            return arg.add(files(&["png"]));
        }
        OptionId::Positional => return arg.add(files(&["png", "txt", "md"])),
        OptionId::CodeFont => || with_auto(system_fonts()),
        // a list, of which the last name is completed
        OptionId::SymbolFonts => {
            return arg
                .value_delimiter(',')
                .add(ArgValueCandidates::new(|| with_auto(system_fonts())));
        }
        OptionId::UsbSerial => || with_auto(within(|| serial_numbers(&mut usb_discovery()))),
        OptionId::BtAddress => {
            || with_auto(within(|| paired_printers(bluetooth_connector().as_mut())))
        }
        OptionId::BtPort => || within(|| serial_ports(bluetooth_connector().as_mut())),
        OptionId::TapeWidth | OptionId::RequireTape => {
            || tape_widths().map(CompletionCandidate::new).collect()
        }
        OptionId::Model => || supported_printers().map(CompletionCandidate::new).collect(),
        OptionId::Angle => || Angle::WORDS.iter().map(CompletionCandidate::new).collect(),
        _ if words.is_empty() => return arg,
        _ => {
            return arg.add(ArgValueCandidates::new(|| {
                words.iter().map(CompletionCandidate::new).collect()
            }));
        }
    };
    arg.add(ArgValueCandidates::new(find))
}

/// `auto` before the values found.
fn with_auto(mut found: Vec<CompletionCandidate>) -> Vec<CompletionCandidate> {
    found.insert(0, "auto".into());
    found
}

/// Folders and files with one of these endings.
fn files(endings: &'static [&'static str]) -> ArgValueCompleter {
    ArgValueCompleter::new(PathCompleter::file().filter(|path: &Path| {
        path.is_file()
            && path.extension().is_some_and(|ending| {
                endings
                    .iter()
                    .any(|wanted| ending.eq_ignore_ascii_case(wanted))
            })
    }))
}

/// The values of `--font`: names, or files once a path is typed.
fn font_or_file(current: &OsStr) -> Vec<CompletionCandidate> {
    let typed = current.to_string_lossy();
    if typed.contains(std::path::is_separator) || typed.starts_with(['.', '~']) {
        return files(&["ttf", "otf", "ttc"]).complete(current);
    }
    let mut found = with_auto(system_fonts());
    found.retain(|font| font.get_value().to_string_lossy().starts_with(&*typed));
    found
}

/// Runs `find` for at most [`LIMIT`]. Everything ends with the program, also a search that still
/// runs.
fn within(
    find: impl FnOnce() -> Vec<CompletionCandidate> + Send + 'static,
) -> Vec<CompletionCandidate> {
    let (sender, receiver) = mpsc::channel();
    let search = std::thread::Builder::new().spawn(move || {
        // Nobody listens after the limit.
        let _ = sender.send(find());
    });
    match search {
        Ok(_) => receiver.recv_timeout(LIMIT).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

fn system_fonts() -> Vec<CompletionCandidate> {
    within(|| fonts(&mut SystemFonts::system()))
}

/// The names of the fonts (FR-EXT-13).
fn fonts(fonts: &mut dyn FontProvider) -> Vec<CompletionCandidate> {
    let names = fonts.names().into_iter();
    names.map(CompletionCandidate::new).collect()
}

/// The addresses of the paired printers with their names (FR-EXT-14).
fn paired_printers(connector: &mut dyn BluetoothConnector) -> Vec<CompletionCandidate> {
    let printers = list_paired_within(connector, PAIRED_LIMIT).unwrap_or_default();
    let printers = printers.into_iter();
    printers
        .map(|printer| CompletionCandidate::new(printer.address).help(Some(printer.name.into())))
        .collect()
}

/// The serial numbers of the USB printers with their models (FR-EXT-02).
fn serial_numbers(discovery: &mut dyn DeviceDiscovery) -> Vec<CompletionCandidate> {
    let printers = list_connected(discovery).unwrap_or_default().into_iter();
    printers
        .filter_map(|printer| {
            let serial = CompletionCandidate::new(printer.serial?);
            Some(serial.help(Some(printer.name.into())))
        })
        .collect()
}

/// The serial ports (FR-PLT-02).
fn serial_ports(connector: &mut dyn BluetoothConnector) -> Vec<CompletionCandidate> {
    let ports = connector.ports().unwrap_or_default().into_iter();
    ports
        .map(|port| CompletionCandidate::new(port.name))
        .collect()
}

/// Options before the cursor whose value needs `=` take no next word: `--frame Cellar` prints
/// `Cellar`, but `clap_complete` would suggest the frames for it.
fn close_optional_values(command: &Command, words: &mut [OsString]) {
    for word in words {
        let is_optional = |arg: &Arg| {
            arg.is_require_equals_set()
                && arg
                    .get_long()
                    .is_some_and(|long| word.to_str() == Some(&format!("--{long}")))
        };
        if command.get_arguments().any(is_optional) {
            word.push("=");
        }
    }
}

/// A word as the shell passes it on: without quotes and backslashes, and the quote that is still
/// open at its end.
fn unquote(word: &str) -> (String, Option<char>) {
    let mut text = String::new();
    let mut open = None;
    let mut chars = word.chars().peekable();
    while let Some(c) = chars.next() {
        match (open, c) {
            (None, '\'' | '"') => open = Some(c),
            (Some(quote), c) if c == quote => open = None,
            (None, '\\') => text.extend(chars.next()),
            // Inside "…" a backslash only escapes these characters.
            (Some('"'), '\\') => match chars.next_if(|next| matches!(next, '"' | '\\' | '$' | '`'))
            {
                Some(escaped) => text.push(escaped),
                None => text.push('\\'),
            },
            _ => text.push(c),
        }
    }
    (text, open)
}

/// [`unquote`] for a word that may not be UTF-8; such a word stays as it is.
fn unquoted(word: OsString) -> OsString {
    match word.to_str() {
        Some(text) => unquote(text).0.into(),
        None => word,
    }
}

/// `text` for the command line of Bash, after the quote that is `open`.
fn quote(text: &str, open: Option<char>) -> String {
    let mut quoted = String::new();
    for c in text.chars() {
        match open {
            Some('\'') if c == '\'' => quoted.push_str(r"'\''"),
            Some('"') if matches!(c, '"' | '\\' | '$' | '`') => quoted.extend(['\\', c]),
            None if c.is_ascii() && !c.is_ascii_alphanumeric() && !"_-.,/:=@%+~".contains(c) => {
                quoted.extend(['\\', c]);
            }
            _ => quoted.push(c),
        }
    }
    quoted
}

/// Zsh or Fish of `clap_complete`, which pass the words as typed, with their quotes.
struct Unquoted<S>(S);

impl<S: EnvCompleter> EnvCompleter for Unquoted<S> {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn is(&self, name: &str) -> bool {
        self.0.is(name)
    }

    fn write_registration(
        &self,
        var: &str,
        name: &str,
        bin: &str,
        completer: &str,
        buf: &mut dyn Write,
    ) -> io::Result<()> {
        self.0.write_registration(var, name, bin, completer, buf)
    }

    fn write_complete(
        &self,
        cmd: &mut Command,
        args: Vec<OsString>,
        current_dir: Option<&Path>,
        buf: &mut dyn Write,
    ) -> io::Result<()> {
        let mut words: Vec<OsString> = args.into_iter().map(unquoted).collect();
        close_optional_values(cmd, &mut words);
        self.0.write_complete(cmd, words, current_dir, buf)
    }
}

/// Bash. Unlike the one of `clap_complete` it quotes the values, e.g. the spaces of a font name,
/// and completes words with `:` and `=`, where Bash starts a new word.
struct Bash;

/// The script for Bash; also for version 3.2 of macOS, which has neither `compopt` nor `nosort`.
const BASH_SCRIPT: &str = r#"_BIN_FUNCTION() {
    local reply
    COMPREPLY=()
    while IFS= read -r reply; do
        COMPREPLY+=("$reply")
    done < <(VAR=bash _PT_PRINT_INDEX="$COMP_CWORD" _PT_PRINT_WORD="$2" \
        _PT_PRINT_LINE="${COMP_LINE:0:COMP_POINT}" COMPLETER -- "${COMP_WORDS[@]}" 2>/dev/null)
    if [[ ${#COMPREPLY[@]} -eq 1 && ${COMPREPLY[0]} == *[=/:] ]]; then
        compopt -o nospace 2>/dev/null
    fi
}
complete -o bashdefault -o nosort -F _BIN_FUNCTION BIN 2>/dev/null ||
    complete -o bashdefault -F _BIN_FUNCTION BIN
"#;

impl EnvCompleter for Bash {
    fn name(&self) -> &'static str {
        "bash"
    }

    fn is(&self, name: &str) -> bool {
        name == "bash"
    }

    fn write_registration(
        &self,
        var: &str,
        name: &str,
        bin: &str,
        completer: &str,
        buf: &mut dyn Write,
    ) -> io::Result<()> {
        let script = BASH_SCRIPT
            .replace("BIN_FUNCTION", &name.replace('-', "_"))
            .replace("BIN", bin)
            .replace("VAR", var)
            .replace("COMPLETER", &quote(completer, None));
        buf.write_all(script.as_bytes())
    }

    fn write_complete(
        &self,
        cmd: &mut Command,
        args: Vec<OsString>,
        current_dir: Option<&Path>,
        buf: &mut dyn Write,
    ) -> io::Result<()> {
        let variable = |name| {
            let value = std::env::var_os(name).unwrap_or_default();
            value.to_string_lossy().into_owned()
        };
        let words: Vec<String> = args
            .iter()
            .map(|word| word.to_string_lossy().into_owned())
            .collect();
        let index = variable("_PT_PRINT_INDEX").parse().unwrap_or(0);
        let words = typed_words(&words, index, &variable("_PT_PRINT_LINE"));
        for reply in bash_replies(cmd, &words, &variable("_PT_PRINT_WORD"), current_dir)? {
            writeln!(buf, "{reply}")?;
        }
        Ok(())
    }
}

/// The words up to the cursor as typed, from those of Bash, which also ends a word at `:` and `=`.
/// `line` is the command line up to the cursor: words without a blank between them are one.
fn typed_words(words: &[String], index: usize, line: &str) -> Vec<String> {
    let Some(current) = words.get(index) else {
        return words.to_vec();
    };
    // The current word up to the cursor: its longest beginning at the end of the line.
    let mut ends = (0..=current.len()).rev();
    let end = ends.find(|&end| current.get(..end).is_some_and(|text| line.ends_with(text)));
    let mut typed = vec![current.get(..end.unwrap_or(0)).unwrap_or("").to_owned()];
    let mut line = line.strip_suffix(&typed[0]).unwrap_or(line);
    for word in words[..index].iter().rev() {
        let before = line.trim_end();
        match typed.last_mut() {
            Some(next) if before.len() == line.len() => next.insert_str(0, word),
            _ => typed.push(word.clone()),
        }
        // The rest of a line that does not match counts as separate words.
        line = before.strip_suffix(word.as_str()).unwrap_or(" ");
    }
    typed.reverse();
    typed
}

/// The suggestions for the last of `words`; Bash puts them in place of `replaced`, the part of
/// that word after the last `:`, `=` or opening quote.
fn bash_replies(
    command: &mut Command,
    words: &[String],
    replaced: &str,
    current_dir: Option<&Path>,
) -> io::Result<Vec<String>> {
    let (current, open) = words.last().map_or_default(|word| unquote(word));
    let kept = current
        .strip_suffix(&unquote(replaced).0)
        .unwrap_or("")
        .to_owned();
    let mut words: Vec<OsString> = words.iter().map(|word| unquote(word).0.into()).collect();
    let index = words.len().saturating_sub(1);
    if let Some(before) = words.get_mut(..index) {
        close_optional_values(command, before);
    }
    let found = complete(command, words, index, current_dir)?;
    Ok(found
        .iter()
        .filter_map(|candidate| {
            let value = candidate.get_value().to_string_lossy();
            Some(quote(value.strip_prefix(&kept)?, open))
        })
        .collect())
}

/// PowerShell 7 and Windows PowerShell 5.1 (Q-239). Unlike the one of `clap_complete` it runs
/// nothing of the command line and quotes the values.
struct PowerShell;

/// The variable with the words of PowerShell up to the cursor as typed: as arguments, Windows
/// PowerShell 5.1 would lose empty words and quotes.
const POWERSHELL_WORDS: &str = "_PT_PRINT_WORDS";

/// Between the words of [`POWERSHELL_WORDS`].
const POWERSHELL_SEPARATOR: char = '\u{1f}';

/// The script for PowerShell. It calls the program by its name, as a path may have characters that
/// the encoding of the console lacks. Without a console, the encoding cannot be set.
const POWERSHELL_SCRIPT: &str = r#"Register-ArgumentCompleter -Native -CommandName 'BIN', 'BIN.exe' -ScriptBlock {
    param($word, $ast, $cursor)
    Set-StrictMode -Off
    $end = 0
    $words = @(foreach ($element in $ast.CommandElements) {
        $extent = $element.Extent
        if ($extent.StartOffset -lt $cursor) {
            $end = $extent.EndOffset
            $extent.Text.Substring(0, [Math]::Min($extent.Text.Length, $cursor - $extent.StartOffset))
        }
    })
    if ($end -lt $cursor) { $words += '' }
    $complete = $env:VAR
    $exitCode = $global:LASTEXITCODE
    $encoding = [Console]::OutputEncoding
    try {
        $env:VAR = 'powershell'
        $env:WORDS = $words -join [char]0x1f
        try { [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false) } catch { }
        $replies = @(& 'BIN' -- 'BIN' 2>$null)
    } finally {
        try { [Console]::OutputEncoding = $encoding } catch { }
        $env:VAR = $complete
        $env:WORDS = $null
        $global:LASTEXITCODE = $exitCode
    }
    foreach ($reply in $replies) {
        $text, $value, $help = $reply -split "`t"
        [System.Management.Automation.CompletionResult]::new($text, $value, 'ParameterValue', $help)
    }
}
"#;

impl EnvCompleter for PowerShell {
    fn name(&self) -> &'static str {
        "powershell"
    }

    fn is(&self, name: &str) -> bool {
        matches!(name, "powershell" | "pwsh")
    }

    fn write_registration(
        &self,
        var: &str,
        _name: &str,
        _bin: &str,
        _completer: &str,
        buf: &mut dyn Write,
    ) -> io::Result<()> {
        let script = POWERSHELL_SCRIPT
            .replace("BIN", PROGRAM)
            .replace("VAR", var)
            .replace("WORDS", POWERSHELL_WORDS);
        buf.write_all(script.as_bytes())
    }

    fn write_complete(
        &self,
        cmd: &mut Command,
        _args: Vec<OsString>,
        current_dir: Option<&Path>,
        buf: &mut dyn Write,
    ) -> io::Result<()> {
        let words = std::env::var_os(POWERSHELL_WORDS).unwrap_or_default();
        let words = words.to_string_lossy();
        let words: Vec<&str> = words.split(POWERSHELL_SEPARATOR).collect();
        for reply in powershell_replies(cmd, &words, current_dir)? {
            writeln!(buf, "{reply}")?;
        }
        Ok(())
    }
}

/// The suggestions for the last of `words`: the text to insert, the value and its help, separated
/// by tabs.
fn powershell_replies(
    command: &mut Command,
    words: &[&str],
    current_dir: Option<&Path>,
) -> io::Result<Vec<String>> {
    let last = words.last().copied().unwrap_or_default();
    let quote = last.chars().next().and_then(powershell_quote);
    let current = powershell_unquote(last);
    // PowerShell only replaces the part after the last comma, unless the whole word is quoted.
    let kept = match current.rfind(',') {
        Some(comma) if quote.is_none() => &current[..=comma],
        _ => "",
    };
    let mut words: Vec<OsString> = words
        .iter()
        .map(|word| powershell_unquote(word).into())
        .collect();
    let index = words.len().saturating_sub(1);
    if let Some(before) = words.get_mut(..index) {
        close_optional_values(command, before);
    }
    let found = complete(command, words, index, current_dir)?;
    Ok(found
        .iter()
        .filter_map(|candidate| {
            let value = candidate.get_value().to_string_lossy();
            let value = value.strip_prefix(kept).filter(|value| !value.is_empty())?;
            let text = powershell_quoted(value, quote);
            // `a,'b c'` would reach the program as two arguments.
            if !kept.is_empty() && text != value {
                return None;
            }
            let help = candidate.get_help().map(ToString::to_string);
            let help = help.as_deref().and_then(|help| help.lines().next());
            let help = help.filter(|help| !help.is_empty()).unwrap_or(value);
            Some(format!("{text}\t{value}\t{help}"))
        })
        .collect())
}

/// `'` or `"`, for which PowerShell also takes the typographic quotes.
fn powershell_quote(c: char) -> Option<char> {
    match c {
        '\'' | '‘' | '’' | '‚' | '‛' => Some('\''),
        '"' | '“' | '”' | '„' => Some('"'),
        _ => None,
    }
}

/// A word of PowerShell without its quotes and backticks.
fn powershell_unquote(word: &str) -> String {
    let mut text = String::new();
    let mut open = None;
    let mut chars = word.chars().peekable();
    while let Some(c) = chars.next() {
        let quote = powershell_quote(c);
        if c == '`' && open != Some('\'') {
            text.extend(chars.next());
        } else if quote.is_none() || (open.is_some() && open != quote) {
            text.push(c);
        } else if open.is_none() {
            open = quote;
        } else if let Some(second) = chars.next_if(|&next| powershell_quote(next) == quote) {
            // a doubled quote stands for itself
            text.push(second);
        } else {
            open = None;
        }
    }
    text
}

/// `text` for the command line of PowerShell, in quotes if it needs them or if the word starts with
/// `quote`.
fn powershell_quoted(text: &str, quote: Option<char>) -> String {
    let is_plain = |c: char| c.is_alphanumeric() || r"_-./\:=+~%".contains(c);
    // PowerShell separates `-wlabel.png` at the point.
    let is_split = text.starts_with('-') && !text.starts_with("--") && text.contains('.');
    if quote.is_none() && !is_split && text.chars().all(is_plain) {
        return text.to_owned();
    }
    let quote = quote.unwrap_or('\'');
    let mut quoted = String::from(quote);
    for c in text.chars() {
        if powershell_quote(c) == Some(quote) {
            quoted.push(c);
        } else if quote == '"' && matches!(c, '$' | '`') {
            quoted.push('`');
        }
        quoted.push(c);
    }
    quoted.push(quote);
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    use pt_print_core::{PairedDevice, TransportError};
    use pt_print_transport::mock::{MockConnector, MockDiscovery, MockTransport};

    fn strings(words: &[&str]) -> Vec<String> {
        words.iter().map(|&word| word.to_owned()).collect()
    }

    /// The suggestions of the engine for the last word, on Linux.
    fn suggested(words: &[&str]) -> Vec<String> {
        let mut words: Vec<OsString> = words.iter().map(OsString::from).collect();
        words.insert(0, PROGRAM.into());
        let mut command = command(Platform::Linux);
        close_optional_values(&command, &mut words);
        let last = words.len() - 1;
        complete(&mut command, words, last, None)
            .unwrap()
            .iter()
            .map(|found| found.get_value().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn fr_ext_12_options_without_hidden_ones() {
        assert_eq!(suggested(&["--ali"]), ["--align"]);
        // aliases with C names, `--no-<short option>`, removed, of other platforms
        for hidden in ["--fontsi", "--no-W", "--font-m", "--bt-port", "--feed"] {
            assert_eq!(suggested(&[hidden]).len(), 0, "{hidden}");
        }
        assert_eq!(suggested(&["--no-wr"]), ["--no-wrap"]);
    }

    #[test]
    fn fr_ext_12_fixed_values() {
        assert_eq!(suggested(&["--align", ""]), ["left", "center", "right"]);
        assert_eq!(suggested(&["-a", "c"]), ["center"]);
        assert_eq!(suggested(&["--timeout", ""]), ["auto", "none"]);
        assert_eq!(
            suggested(&["--tape-width", ""]),
            ["3.5", "6", "9", "12", "18", "21", "24", "36"]
        );
        assert_eq!(suggested(&["--angle", "-"]), ["-90"]);
        assert_eq!(suggested(&["--model", "PT-P71"]), ["PT-P710BT"]);
        // free text
        assert_eq!(suggested(&["--text", "a"]).len(), 0);
    }

    /// Every value suggested is one the program accepts.
    #[test]
    fn fr_ext_12_fixed_values_are_valid() {
        for option in [
            "align",
            "valign",
            "vbox",
            "frame",
            "overlay",
            "dither",
            "qr-ecc",
            "angle",
            "tape-width",
            "require-tape",
            "line-distribution",
            "ligatures",
            "timeout",
        ] {
            let option = format!("--{option}=");
            let values = suggested(&[&option]);
            assert!(!values.is_empty(), "{option}");
            for value in values {
                let parsed = args::parse([PROGRAM, &value, "x"], Platform::Linux);
                assert!(parsed.is_ok(), "{value}: {parsed:?}");
            }
        }
    }

    #[test]
    fn fr_ext_12_optional_value_only_with_equals_sign() {
        assert_eq!(
            suggested(&["--overlay="]),
            ["--overlay=black", "--overlay=white"]
        );
        // the next word is a text
        assert!(!suggested(&["--overlay", ""]).contains(&"black".to_owned()));
    }

    #[test]
    fn fr_ext_12_values_at_run_time() {
        let shown = |found: Vec<CompletionCandidate>| -> Vec<(String, String)> {
            let text = |found: &CompletionCandidate| {
                let help = found.get_help().map(ToString::to_string);
                let value = found.get_value().to_string_lossy().into_owned();
                (value, help.unwrap_or_default())
            };
            found.iter().map(text).collect()
        };
        let device = |address: &str, name: &str| PairedDevice {
            address: address.into(),
            name: name.into(),
        };
        let mut bluetooth = MockConnector::new(MockTransport::new()).with_paired(Ok(vec![
            device("EC:79:49:00:11:22", "PT-P710BT1234"),
            device("00:11:22:33:44:55", "Phone"),
        ]));
        assert_eq!(
            shown(paired_printers(&mut bluetooth)),
            [("EC:79:49:00:11:22".into(), "PT-P710BT1234".into())]
        );
        let mut roboto = SystemFonts::from_paths([concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fonts/Roboto-Regular.ttf"
        )]);
        assert_eq!(
            shown(fonts(&mut roboto)),
            [("Roboto".into(), String::new())]
        );
        // no message, no suggestion
        let error = TransportError::Io("no D-Bus".into());
        let mut broken = MockConnector::new(MockTransport::new()).with_paired(Err(error));
        assert_eq!(paired_printers(&mut broken).len(), 0);
        let printer = |serial: Option<&str>| {
            let mut info = MockDiscovery::brother(0x20af, 7);
            info.serial = serial.map(Into::into);
            info
        };
        let mut usb = MockDiscovery::new()
            .with_device(printer(Some("000A1B234567")), MockTransport::new())
            .with_device(printer(None), MockTransport::new());
        assert_eq!(
            shown(serial_numbers(&mut usb)),
            [("000A1B234567".into(), "PT-P710BT".into())]
        );
        let error = TransportError::Io("no USB".into());
        let mut broken = MockDiscovery::new().failing(error);
        assert_eq!(serial_numbers(&mut broken).len(), 0);
    }

    #[test]
    fn fr_ext_12_values_that_take_too_long() {
        let start = std::time::Instant::now();
        let found = within(|| {
            std::thread::sleep(Duration::from_secs(20));
            vec!["late".into()]
        });
        assert_eq!(found.len(), 0);
        assert!(start.elapsed() < Duration::from_secs(10));
        assert_eq!(within(|| vec!["found".into()]).len(), 1);
    }

    #[test]
    fn fr_ext_12_unquote_and_quote() {
        for (typed, text, open) in [
            (r"DejaVu\ Sans", "DejaVu Sans", None),
            ("'DejaVu S", "DejaVu S", Some('\'')),
            (r#""a \" \n"#, r#"a " \n"#, Some('"')),
            ("a'b c'd", "ab cd", None),
            ("\\", "", None),
        ] {
            assert_eq!(unquote(typed), (text.to_owned(), open), "{typed}");
        }
        assert_eq!(quote("~/a b's (1)", None), r"~/a\ b\'s\ \(1\)");
        assert_eq!(quote("a b's", Some('\'')), r"a b'\''s");
        assert_eq!(quote("a $b", Some('"')), r"a \$b");
        assert_eq!(quote("Grün", None), "Grün");
    }

    /// Bash ends words at `:` and `=`.
    #[test]
    fn fr_ext_12_words_of_bash() {
        let typed = |words: &[&str], index, line| typed_words(&strings(words), index, line);
        assert_eq!(
            typed(
                &["pt-print", "-B", "EC", ":", "79", ":"],
                5,
                "ls; pt-print -B EC:79:"
            ),
            ["pt-print", "-B", "EC:79:"]
        );
        assert_eq!(
            typed(
                &["pt-print", "--frame", "=", "ro"],
                3,
                "pt-print --frame=ro"
            ),
            ["pt-print", "--frame=ro"]
        );
        // a blank after the colon, the cursor within a word, a new word
        assert_eq!(
            typed(&["pt-print", "a", ":", "b"], 3, "pt-print a: b"),
            ["pt-print", "a:", "b"]
        );
        assert_eq!(
            typed(&["pt-print", "--align", "x"], 1, "pt-print --al"),
            ["pt-print", "--al"]
        );
        assert_eq!(typed(&["pt-print", ""], 1, "pt-print  "), ["pt-print", ""]);
        // a line that does not match: the words as Bash gives them
        assert_eq!(typed(&["a", "b", "c"], 2, "? b c"), ["a", "b", "c"]);
    }

    #[test]
    fn fr_ext_12_replies_for_bash() {
        let mut command = Command::new(PROGRAM).args([
            Arg::new("font")
                .long("font")
                .add(ArgValueCandidates::new(|| {
                    vec!["DejaVu Sans".into(), "Roboto".into()]
                })),
            Arg::new("bt")
                .short('B')
                .add(ArgValueCandidates::new(|| vec!["EC:79:49:00:11:22".into()])),
        ]);
        let mut replies = |words: &[&str], replaced| {
            bash_replies(&mut command, &strings(words), replaced, None).unwrap()
        };
        assert_eq!(
            replies(&["pt-print", "--font", "D"], "D"),
            [r"DejaVu\ Sans"]
        );
        assert_eq!(replies(&["pt-print", "--font", "'D"], "D"), ["DejaVu Sans"]);
        assert_eq!(replies(&["pt-print", "--font=Ro"], "Ro"), ["Roboto"]);
        assert_eq!(
            replies(&["pt-print", "-B", "EC:79:4"], "4"),
            ["49:00:11:22"]
        );
    }

    #[test]
    fn fr_ext_12_quotes_of_powershell() {
        for (typed, text) in [
            ("--align", "--align"),
            ("'it''s", "it's"),
            ("\"a `\"b`\" \"\"c\"\" 'd'\"", "a \"b\" \"c\" 'd'"),
            ("my` label", "my label"),
            ("'a`b'", "a`b"),
            ("--font='Roboto M", "--font=Roboto M"),
            ("‘a b’", "a b"),
            (r"C:\labels\a.png", r"C:\labels\a.png"),
        ] {
            assert_eq!(powershell_unquote(typed), text, "{typed}");
        }
        for (text, quote, quoted) in [
            (r"C:\Grün\a.png", None, r"C:\Grün\a.png"),
            ("a b", None, "'a b'"),
            ("it's", None, "'it''s'"),
            ("it’s", None, "'it’’s'"),
            ("a,b", None, "'a,b'"),
            ("a", Some('\''), "'a'"),
            ("a $b `\"c\"", Some('"'), "\"a `$b ``\"\"c\"\"\""),
            ("-wlabel.png", None, "'-wlabel.png'"),
        ] {
            assert_eq!(powershell_quoted(text, quote), quoted, "{text}");
        }
    }

    #[test]
    fn fr_ext_12_replies_for_powershell() {
        let replies = |word: &str| {
            let fonts = || ["Roboto", "Roboto Mono"].map(Into::into).into();
            let list = Arg::new("list").long("list").value_delimiter(',');
            let mut command = Command::new(PROGRAM)
                .disable_help_flag(true)
                .arg(list.add(ArgValueCandidates::new(fonts)));
            powershell_replies(&mut command, &[PROGRAM, "--list", word], None).unwrap()
        };
        assert_eq!(
            replies("Rob"),
            [
                "Roboto\tRoboto\tRoboto",
                "'Roboto Mono'\tRoboto Mono\tRoboto Mono"
            ]
        );
        // PowerShell passes `Roboto,'Roboto Mono'` on as two arguments
        assert_eq!(replies("Roboto,Rob"), ["Roboto\tRoboto\tRoboto"]);
        assert_eq!(
            replies("\"Roboto,Roboto M"),
            ["\"Roboto,Roboto Mono\"\tRoboto,Roboto Mono\tRoboto,Roboto Mono"]
        );
        let mut command = command(Platform::Windows);
        let align = powershell_replies(&mut command, &[PROGRAM, "--ali"], None).unwrap();
        assert!(
            align[0].starts_with("--align\t--align\tAlign the lines"),
            "{align:?}"
        );
    }
}
