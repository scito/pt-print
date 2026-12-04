//! Entry point: runs the CLI with the real environment.

use std::process::ExitCode;

fn main() -> ExitCode {
    let mut stdout = std::io::stdout().lock();
    let mut stderr = std::io::stderr().lock();
    let mut env = pt_print::Env {
        stdout: &mut stdout,
        stderr: &mut stderr,
    };
    ExitCode::from(pt_print::run(std::env::args_os(), &mut env))
}
