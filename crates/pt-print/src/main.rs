//! Entry point: runs the CLI with the real environment.

use std::process::ExitCode;

fn main() -> ExitCode {
    let mut stdout = std::io::stdout().lock();
    let mut stderr = std::io::stderr().lock();
    let mut stdin = std::io::stdin().lock();
    let mut fonts = pt_print_core::SystemFonts::system();
    let mut discovery = pt_print_core::UsbDiscovery::new();
    let mut bluetooth = pt_print_core::bluetooth_connector();
    let clock = pt_print_core::SystemClock::new();
    let mut env = pt_print::Env {
        stdout: &mut stdout,
        stderr: &mut stderr,
        stdin: &mut stdin,
        fonts: &mut fonts,
        discovery: &mut discovery,
        bluetooth: bluetooth.as_mut(),
        clock: &clock,
    };
    ExitCode::from(pt_print::run(std::env::args_os(), &mut env))
}
