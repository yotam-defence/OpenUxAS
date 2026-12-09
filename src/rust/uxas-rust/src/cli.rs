//! Command line interface of `uxas-rust` (`Get_Config_File_Name` in
//! `uxas_ada.adb`).

use std::ffi::OsString;
use std::path::PathBuf;

use clap::Parser;

/// Rust port of the UxAS Ada services launcher.
#[derive(Debug, Parser)]
#[command(name = "uxas-rust", version)]
pub struct Cli {
    /// XML configuration file specifying the services to launch and the TCP
    /// addresses used to communicate with the rest of UxAS. Also accepted as
    /// the single dash option `-cfgPath FILE`, as in the Ada version.
    #[arg(long = "cfgPath", value_name = "FILE")]
    pub cfg_path: Option<PathBuf>,

    /// Parse the configuration and print the services that would be started,
    /// without starting them.
    #[arg(long)]
    pub dry_run: bool,
}

/// Rewrite the Ada style single dash option `-cfgPath` to `--cfgPath`, which
/// is what clap understands. `-cfgPath FILE`, `-cfgPath=FILE` and the GNAT
/// style attached form `-cfgPathFILE` are all accepted. The first argument
/// (the program name) is left alone.
pub fn normalize_args<I, T>(args: I) -> Vec<OsString>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString>,
{
    let mut normalized = Vec::new();
    for (index, arg) in args.into_iter().enumerate() {
        let arg: OsString = arg.into();
        let replacement = if index == 0 {
            None
        } else {
            arg.to_str().and_then(normalize_one)
        };
        normalized.push(replacement.map_or(arg, OsString::from));
    }
    normalized
}

fn normalize_one(arg: &str) -> Option<String> {
    let rest = arg.strip_prefix("-cfgPath")?;
    if rest.is_empty() || rest.starts_with('=') {
        Some(format!("--cfgPath{rest}"))
    } else {
        Some(format!("--cfgPath={rest}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normalized(args: &[&str]) -> Vec<String> {
        let result = normalize_args(args.iter().copied());
        result
            .into_iter()
            .map(|arg| arg.into_string().unwrap())
            .collect()
    }

    #[test]
    fn single_dash_cfg_path_becomes_long_option() {
        let result = normalized(&["uxas-rust", "-cfgPath", "a.xml"]);
        assert_eq!(result, ["uxas-rust", "--cfgPath", "a.xml"]);
    }

    #[test]
    fn attached_and_equals_forms() {
        let attached = normalized(&["p", "-cfgPatha.xml"]);
        assert_eq!(attached, ["p", "--cfgPath=a.xml"]);
        let equals = normalized(&["p", "-cfgPath=a.xml"]);
        assert_eq!(equals, ["p", "--cfgPath=a.xml"]);
    }

    #[test]
    fn other_arguments_are_untouched() {
        let args = ["-cfgPath", "--cfgPath", "x.xml", "--dry-run", "-h"];
        let result = normalized(&args);
        assert_eq!(result[0], "-cfgPath");
        assert_eq!(result[1..], args[1..]);
    }

    #[test]
    fn parses_options() {
        let args = normalize_args(["uxas-rust", "-cfgPath", "a.xml", "--dry-run"]);
        let cli = Cli::try_parse_from(args).unwrap();
        assert_eq!(cli.cfg_path, Some(PathBuf::from("a.xml")));
        assert!(cli.dry_run);
    }

    #[test]
    fn no_arguments_means_no_config() {
        let cli = Cli::try_parse_from(normalize_args(["uxas-rust"])).unwrap();
        assert_eq!(cli.cfg_path, None);
        assert!(!cli.dry_run);
    }

    #[test]
    fn unknown_option_is_rejected() {
        let args = normalize_args(["uxas-rust", "--bogus"]);
        assert!(Cli::try_parse_from(args).is_err());
    }
}
