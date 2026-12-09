//! The `uxas-rust` executable: a thin wrapper around [`uxas_rust::run`].

use std::process::ExitCode;

fn main() -> ExitCode {
    if let Err(error) = uxas_rust::install_ctrl_c_handler() {
        eprintln!("uxas-rust: could not install the Ctrl-C handler: {error}");
    }
    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();
    let code = uxas_rust::run(std::env::args_os(), &mut out, &mut err);
    ExitCode::from(code)
}
