//! Message texts and exit codes (FA-CLI-06, FA-INF-02, chapter 10).

use std::fmt::Write as _;

use std::io::Write;

use pt_print_core::{
    PngWritten, RenderError, RenderEvent, TextEvent, UseCaseError, ValidationError,
};

use crate::args::PROGRAM;

/// Exit codes (chapter 10).
pub mod exit {
    /// Success, also: nothing to do, help, info.
    pub const SUCCESS: u8 = 0;
    /// Validation error, configuration, status, rendering, preview declined, `lp`.
    pub const FAILURE: u8 = 1;
    /// Finalizing, cutting or printing failed.
    pub const PRINT_FAILED: u8 = 2;
    /// Printer not found or not openable, Bluetooth connection failed.
    pub const NO_PRINTER: u8 = 5;
    /// Unknown option or syntax error (`EX_USAGE`).
    pub const USAGE: u8 = 64;
}

/// `strerror` text appended to validation messages like `argp_failure` does (FA-CLI-06).
fn strerror(error: &ValidationError) -> &'static str {
    match error {
        // ENOTSUP in the C version
        ValidationError::WritePngMissing | ValidationError::ForceTapeWidthWithInfo => {
            "Operation not supported"
        }
        // EINVAL
        _ => "Invalid argument",
    }
}

/// `pt-print: <text>: <strerror>` (FA-CLI-06).
pub fn validation_error(error: &ValidationError) -> String {
    format!("{PROGRAM}: {error}: {}", strerror(error))
}

/// Syntax error with the hint to `--help`/`--usage` (FA-CLI-01).
pub fn syntax_error(error: &clap::Error) -> String {
    let rendered = error.render().to_string();
    let first = rendered.lines().next().unwrap_or_default();
    let text = first.strip_prefix("error: ").unwrap_or(first);
    format!(
        "{PROGRAM}: {text}\nTry '{PROGRAM} --help' or '{PROGRAM} --usage' for more information.\n"
    )
}

/// Output of render events on stdout, like the C version (FA-TXT-03, FA-TXT-04); errors go to
/// stderr (Q-54).
///
/// # Errors
/// If stdout cannot be written.
pub fn write_events(
    out: &mut dyn Write,
    events: &[RenderEvent],
    debug: bool,
) -> std::io::Result<()> {
    for event in events {
        match event {
            RenderEvent::FontLookupUnavailable => {
                writeln!(out, "warning: font config not available")?;
            }
            RenderEvent::UsingFontFile(path) if debug => {
                writeln!(out, "using font file '{}'", path.display())?;
            }
            RenderEvent::UsingFontFile(_) => {}
            RenderEvent::Text(TextEvent::SettingFontSize(size)) => {
                writeln!(out, "setting font size={size}")?;
            }
            RenderEvent::Text(TextEvent::IgnoringFontMargin(margin)) => {
                writeln!(out, "ignoring setting font margin={margin}")?;
            }
            RenderEvent::Text(TextEvent::ChoosingFontSize(size)) => {
                writeln!(out, "choosing font size={size}")?;
            }
        }
    }
    Ok(())
}

/// `printing '<file>' requires X.X mm of tape` (FA-OUT-02).
pub fn png_written(written: &PngWritten) -> String {
    format!(
        "printing '{}' requires {:.1} mm of tape",
        written.path.display(),
        written.length_mm
    )
}

/// Error lines of a use case, each ending with a newline; a text error is followed by
/// `could not render text` like in the C version (FA-TXT-05).
pub fn use_case_error(error: &UseCaseError) -> String {
    match error {
        UseCaseError::Render(RenderError::Text(text)) => {
            format!("{text}\ncould not render text\n")
        }
        UseCaseError::NotImplemented(_) | UseCaseError::InvalidTapeWidth(_) => {
            format!("{PROGRAM}: {error}\n")
        }
        _ => format!("{error}\n"),
    }
}

/// Output of `--list-supported` (FA-INF-02): 5 tab-separated columns; names shorter than 8
/// characters get an extra tab; a final empty line.
pub fn list_supported<'a>(names: impl Iterator<Item = &'a str>) -> String {
    const COLUMNS: usize = 5;
    let mut text = String::from("Supported printers (some might have quirks)\n");
    for (index, name) in names.enumerate() {
        text.push_str(name);
        if name.len() < 8 {
            text.push('\t');
        }
        let _ = write!(
            text,
            "{}",
            if index % COLUMNS < COLUMNS - 1 {
                '\t'
            } else {
                '\n'
            }
        );
    }
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fa_inf_02_layout() {
        let text = list_supported(["PT-2300", "PT-P710BT", "a", "b", "c", "d"].into_iter());
        assert_eq!(
            text,
            "Supported printers (some might have quirks)\n\
             PT-2300\t\tPT-P710BT\ta\t\tb\t\tc\t\n\
             d\t\t\n"
        );
    }

    #[test]
    fn fa_cli_06_strerror() {
        assert_eq!(
            validation_error(&ValidationError::WritePngMissing),
            "pt-print: Option --writepng missing: Operation not supported"
        );
        assert_eq!(
            validation_error(&ValidationError::TransportsExclusive),
            "pt-print: Options --usb, --bluetooth-address and --lp are mutually exclusive: \
             Invalid argument"
        );
    }
}
