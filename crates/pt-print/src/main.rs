//! Entry point: runs the CLI with the real environment.

use std::process::ExitCode;

fn main() -> ExitCode {
    let mut stdout = std::io::stdout().lock();
    let mut stderr = std::io::stderr().lock();
    let mut stdin = std::io::stdin().lock();
    let mut fonts = pt_print_core::SystemFonts::system();
    let mut env = pt_print::Env {
        stdout: &mut stdout,
        stderr: &mut stderr,
        stdin: &mut stdin,
        fonts: &mut fonts,
    };
    ExitCode::from(pt_print::run(std::env::args_os(), &mut env))
}
