//! Entry point: runs the CLI with the real environment.

use std::io::IsTerminal as _;
use std::path::PathBuf;
use std::process::ExitCode;

use etcetera::BaseStrategy as _;

/// `$XDG_CONFIG_HOME/pt-print/config.toml`, else `~/.config/pt-print/config.toml` (FA-CFG-01).
fn default_config_path() -> Option<PathBuf> {
    let strategy = etcetera::choose_base_strategy().ok()?;
    Some(strategy.config_dir().join("pt-print").join("config.toml"))
}

fn main() -> ExitCode {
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
        config_path: default_config_path(),
        stdin_is_terminal,
        vars: &|name| std::env::var_os(name),
        viewer: &mut viewer,
        spooler: &mut spooler,
    };
    ExitCode::from(pt_print::run(std::env::args_os(), &mut env))
}
