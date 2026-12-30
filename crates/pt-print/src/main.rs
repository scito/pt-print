// SPDX-License-Identifier: GPL-3.0-only
//! Entry point: runs the CLI with the real environment.

use std::io::IsTerminal as _;
use std::path::PathBuf;
use std::process::ExitCode;

use etcetera::BaseStrategy as _;

/// The configuration file of the platform (FR-CFG-01, FR-PLT-05): Linux
/// `$XDG_CONFIG_HOME/pt-print/config.toml` (else `~/.config/…`), Windows
/// `%APPDATA%\pt-print\config.toml`, macOS `~/Library/Application Support/pt-print/config.toml`.
fn default_config_path() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let dir = etcetera::base_strategy::Apple::new().ok()?.data_dir();
    #[cfg(not(target_os = "macos"))]
    let dir = etcetera::choose_base_strategy().ok()?.config_dir();
    Some(dir.join("pt-print").join("config.toml"))
}

fn main() -> ExitCode {
    // FR-EXT-12: the shell asks for completions, before anything else runs.
    if let Some(code) = pt_print::completion::answer(std::env::args_os()) {
        return ExitCode::from(code);
    }
    let mut stdout = std::io::stdout().lock();
    let mut stderr = std::io::stderr().lock();
    let stdin_is_terminal = std::io::stdin().is_terminal();
    let mut stdin = std::io::stdin().lock();
    let mut fonts = pt_print_core::SystemFonts::system();
    let mut discovery = pt_print_core::UsbDiscovery::new();
    let mut bluetooth = pt_print_core::bluetooth_connector();
    let clock = pt_print_core::SystemClock::new();
    let mut viewer = pt_print::preview::SystemViewer;
    let mut spooler = pt_print::lp::LpCommand::new();
    let mut env = pt_print::Env {
        stdout: &mut stdout,
        stderr: &mut stderr,
        stdin: &mut stdin,
        fonts: &mut fonts,
        discovery: &mut discovery,
        bluetooth: bluetooth.as_mut(),
        clock: &clock,
        platform: pt_print_core::Platform::current(),
        config_path: default_config_path(),
        stdin_is_terminal,
        vars: &|name| std::env::var_os(name),
        viewer: &mut viewer,
        temp_dir: std::env::temp_dir(),
        spooler: &mut spooler,
    };
    ExitCode::from(pt_print::run(std::env::args_os(), &mut env))
}
