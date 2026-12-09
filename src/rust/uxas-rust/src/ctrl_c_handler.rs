//! Ctrl-C handling (`src/ada/src/main/ctrl_c_handler*.adb`).
//!
//! The Ada `Ctrl_C_Handler` has two variants: a dummy that does nothing, and
//! a coverage variant that flushes the gcov counters and exits with status 1
//! on `SIGINT`. A Rust binary needs no flushing, so this port keeps the
//! observable behaviour of the second variant: exit with status 1.

/// Exit status used when the process is interrupted.
pub const INTERRUPTED_EXIT_STATUS: i32 = 1;

/// Install a handler that terminates the process with
/// [`INTERRUPTED_EXIT_STATUS`] when Ctrl-C (`SIGINT`) is received.
///
/// Fails if a handler is already installed or the signal handler cannot be
/// registered.
pub fn install_ctrl_c_handler() -> Result<(), ctrlc::Error> {
    ctrlc::set_handler(|| std::process::exit(INTERRUPTED_EXIT_STATUS))
}
