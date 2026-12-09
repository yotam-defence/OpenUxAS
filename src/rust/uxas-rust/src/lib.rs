//! The UxAS launcher (`src/ada/src/main/uxas_ada.adb`).
//!
//! The `uxas-rust` executable reads an XML configuration file given with
//! `-cfgPath <file>`, finds the TCP addresses of the
//! `LmcpObjectNetworkPublishPullBridge` bridge, then launches the configured
//! services in order, as the Ada launcher does. With `--dry-run` the services
//! are not started: the configuration is parsed and the services that would be
//! launched are printed.
//!
//! The program logic lives in this library ([`run`]) so that it can be tested;
//! `main.rs` only wires it to the process.
//!
//! # Output
//!
//! The messages of the Ada launcher are kept (`Found bridge addressPUB: ...`,
//! `Successfully launched <Type>`, `Initialization complete`, ...). In a dry
//! run `Successfully launched` is replaced by `Would launch` followed by the
//! attributes of the service, and a missing publish/pull bridge is tolerated.
//!
//! # Exit status
//!
//! * 0 on success, and also when no `-cfgPath` is given (the help is printed,
//!   as in the Ada version).
//! * 1 when the configuration cannot be loaded or a service cannot be launched
//!   (the Ada program prints the same messages but exits normally).
//! * 2 for command line errors, 0 for `--help` and `--version` (clap).
//!
//! # Limitations
//!
//! The UxAS services are not ported yet, so outside of a dry run launching a
//! configuration with at least one service fails with
//! `Could not Instantiate_Service for <Type>`.

pub mod cli;
pub mod ctrl_c_handler;
pub mod launch;

use std::io::{self, Write};

use clap::{CommandFactory, Parser};
use uxas_common::configuration_manager::ConfigurationManager;
use uxas_common::string_constant::lmcp_network_socket_address as socket_address;

pub use crate::cli::{Cli, normalize_args};
pub use crate::ctrl_c_handler::install_ctrl_c_handler;
pub use crate::launch::{DryRunFactory, LaunchError, Service, ServiceFactory};

/// Exit status for success.
pub const EXIT_SUCCESS: u8 = 0;

/// Exit status for failures.
pub const EXIT_FAILURE: u8 = 1;

/// Run the launcher with the command line `args` (the first one being the
/// program name), writing the progress messages to `out` and the error
/// details to `err`. Returns the exit status.
///
/// Command line parsing errors, `--help` and `--version` are printed by clap
/// to the process standard streams.
pub fn run<I, T>(args: I, out: &mut dyn Write, err: &mut dyn Write) -> u8
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString>,
{
    let cli = match Cli::try_parse_from(normalize_args(args)) {
        Ok(cli) => cli,
        Err(error) => {
            // clap reports --help and --version as "errors" with status 0
            let _ = error.print();
            return u8::try_from(error.exit_code()).unwrap_or(EXIT_FAILURE);
        }
    };
    run_with(&cli, out, err).unwrap_or(EXIT_FAILURE)
}

/// The body of the launcher; fails only if writing the output fails.
fn run_with(cli: &Cli, out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    let cfg_path = match cli.cfg_path.as_deref() {
        Some(path) => path,
        None => {
            write!(out, "{}", Cli::command().render_help())?;
            return Ok(EXIT_SUCCESS);
        }
    };

    let mut manager = ConfigurationManager::new();
    if let Err(error) = manager.load_base_xml_file(cfg_path) {
        let shown = cfg_path.display();
        writeln!(out, "Could not load base XML file '{shown}'")?;
        writeln!(err, "uxas-rust: {error}")?;
        return Ok(EXIT_FAILURE);
    }

    // First, search the bridges for the TCP addresses to use, rather than
    // hard-coding them. This MUST be done before launching the services since
    // they use the addresses.
    let bridges = match manager.enabled_bridges() {
        Ok(bridges) => bridges,
        Err(error) => {
            writeln!(out, "Could not Get_Enabled_Bridges via config manager")?;
            writeln!(err, "uxas-rust: {error}")?;
            return Ok(EXIT_FAILURE);
        }
    };
    let addresses = launch::get_lmcp_socket_addresses(&bridges, out)?;
    if addresses.is_complete() {
        if !cli.dry_run {
            socket_address::set_in_proc_from_message_hub(&addresses.pub_address);
            socket_address::set_in_proc_to_message_hub(&addresses.pull_address);
        }
    } else if cli.dry_run {
        writeln!(out, "No bridge addresses found in the XML file (dry run)")?;
    } else {
        writeln!(
            out,
            "Could not get bridge's two TCP addresses from XML file"
        )?;
        return Ok(EXIT_FAILURE);
    }

    // Now launch the services specified in the configuration
    let services = match manager.enabled_services() {
        Ok(services) => services,
        Err(error) => {
            writeln!(out, "Could not Get_Enabled_Services via config manager")?;
            writeln!(err, "uxas-rust: {error}")?;
            return Ok(EXIT_FAILURE);
        }
    };
    let factory: &dyn ServiceFactory = if cli.dry_run {
        &DryRunFactory
    } else {
        &launch::UnavailableServices
    };
    let work_dir = manager.root_data_work_directory();
    match launch::launch_services(&services, factory, work_dir, cli.dry_run, out) {
        Ok(launched) if cli.dry_run => {
            writeln!(out, "Dry run complete: {} service(s)", launched.len())?;
            Ok(EXIT_SUCCESS)
        }
        Ok(_) => {
            writeln!(out, "Initialization complete")?;
            Ok(EXIT_SUCCESS)
        }
        Err(LaunchError::Io(error)) => Err(error),
        Err(error) => {
            writeln!(out, "{error}")?;
            Ok(EXIT_FAILURE)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn example(relative: &str) -> String {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = manifest_dir.join("../../../examples").join(relative);
        path.display().to_string()
    }

    fn run_capture(args: &[&str]) -> (u8, String, String) {
        let mut out: Vec<u8> = Vec::new();
        let mut err: Vec<u8> = Vec::new();
        let code = run(args.iter().copied(), &mut out, &mut err);
        let out = String::from_utf8(out).unwrap();
        let err = String::from_utf8(err).unwrap();
        (code, out, err)
    }

    #[test]
    fn dry_run_lists_services() {
        let config = example("02c_Ada_ARV_RA_WaterwaySearch/cfg_ada.xml");
        let (code, out, err) = run_capture(&["uxas-rust", "-cfgPath", &config, "--dry-run"]);
        assert_eq!(code, EXIT_SUCCESS);
        assert!(err.is_empty());
        let expected = "Found bridge addressPUB:  \"tcp://127.0.0.1:5560\"\n\
                        Found bridge addressPULL: \"tcp://127.0.0.1:5561\"\n\
                        Would launch AutomationRequestValidatorService\n\
                        Would launch RouteAggregatorService\n\
                        Dry run complete: 2 service(s)\n";
        assert_eq!(out, expected);
    }

    #[test]
    fn dry_run_tolerates_a_missing_bridge() {
        let config = example("01_HelloWorld/cfg_HelloWorld.xml");
        let (code, out, _) = run_capture(&["uxas-rust", "--cfgPath", &config, "--dry-run"]);
        assert_eq!(code, EXIT_SUCCESS);
        let line = "Would launch HelloWorld (StringToSend=\"Hello from #1\"";
        assert!(out.contains(line));
        let done = "Dry run complete: 2 service(s)\n";
        assert!(out.ends_with(done));
    }

    #[test]
    fn real_run_needs_the_bridge_addresses() {
        let config = example("01_HelloWorld/cfg_HelloWorld.xml");
        let (code, out, _) = run_capture(&["uxas-rust", "-cfgPath", &config]);
        assert_eq!(code, EXIT_FAILURE);
        let message = "Could not get bridge's two TCP addresses from XML file";
        assert!(out.contains(message));
    }

    #[test]
    fn real_run_fails_without_services() {
        let config = example("02a_Ada_WaterwaySearch/cfg_ada.xml");
        let (code, out, _) = run_capture(&["uxas-rust", "-cfgPath", &config]);
        assert_eq!(code, EXIT_FAILURE);
        let expected = "Could not Instantiate_Service for AutomationRequestValidatorService\n";
        assert!(out.ends_with(expected));
    }

    #[test]
    fn missing_file_fails() {
        let (code, out, err) = run_capture(&["uxas-rust", "-cfgPath", "no-such-file.xml"]);
        assert_eq!(code, EXIT_FAILURE);
        let expected = "Could not load base XML file 'no-such-file.xml'\n";
        assert_eq!(out, expected);
        let prefix = "uxas-rust: could not read XML file 'no-such-file.xml'";
        assert!(err.starts_with(prefix));
    }

    #[test]
    fn no_config_prints_help_and_succeeds() {
        let (code, out, _) = run_capture(&["uxas-rust"]);
        assert_eq!(code, EXIT_SUCCESS);
        assert!(out.contains("--cfgPath"));
    }
}
