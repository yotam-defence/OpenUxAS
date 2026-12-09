//! End to end tests of the `uxas-rust` executable.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn example(relative: &str) -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.join("../../../examples").join(relative)
}

fn uxas_rust(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_uxas-rust"))
        .args(args)
        .output()
        .expect("failed to run uxas-rust")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn version() {
    for flag in ["--version", "-V"] {
        let output = uxas_rust(&[flag]);
        assert!(output.status.success());
        let expected = format!("uxas-rust {}\n", env!("CARGO_PKG_VERSION"));
        assert_eq!(stdout(&output), expected);
    }
}

#[test]
fn help_describes_the_options() {
    for flag in ["--help", "-h"] {
        let output = uxas_rust(&[flag]);
        assert!(output.status.success());
        let text = stdout(&output);
        assert!(text.contains("Usage: uxas-rust"), "{text}");
        assert!(text.contains("--cfgPath <FILE>"), "{text}");
        assert!(text.contains("--dry-run"), "{text}");
    }
}

#[test]
fn no_arguments_prints_help_like_the_ada_launcher() {
    let output = uxas_rust(&[]);
    assert!(output.status.success());
    assert!(stdout(&output).contains("--cfgPath <FILE>"));
}

#[test]
fn unknown_option_is_a_usage_error() {
    let output = uxas_rust(&["--no-such-option"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("--no-such-option"));
}

#[test]
fn dry_run_lists_the_services() {
    let config = example("02d_Ada_WPM_WaterwaySearch/cfg_ada.xml");
    let config = config.to_str().unwrap();
    // the single dash spelling of the Ada launcher
    let output = uxas_rust(&["-cfgPath", config, "--dry-run"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let expected = "Found bridge addressPUB:  \"tcp://127.0.0.1:5560\"\n\
                    Found bridge addressPULL: \"tcp://127.0.0.1:5561\"\n\
                    Would launch AutomationRequestValidatorService\n\
                    Would launch WaypointPlanManagerService (";
    let text = stdout(&output);
    assert!(text.starts_with(expected), "{text}");
    let needle = "Would launch WaypointPlanManagerService";
    assert_eq!(text.matches(needle).count(), 2);
    let done = "Dry run complete: 3 service(s)\n";
    assert!(text.ends_with(done), "{text}");
}

#[test]
fn dry_run_accepts_the_double_dash_spelling() {
    let config = example("02a_Ada_WaterwaySearch/cfg_ada.xml");
    let config = config.to_str().unwrap();
    let output = uxas_rust(&["--cfgPath", config, "--dry-run"]);
    assert!(output.status.success());
    let text = stdout(&output);
    let line = "Would launch AutomationRequestValidatorService\n";
    assert!(text.contains(line));
    let done = "Dry run complete: 1 service(s)\n";
    assert!(text.ends_with(done));
}

#[test]
fn missing_file_fails() {
    let output = uxas_rust(&["-cfgPath", "does-not-exist.xml", "--dry-run"]);
    assert_eq!(output.status.code(), Some(1));
    let text = stdout(&output);
    let expected = "Could not load base XML file 'does-not-exist.xml'\n";
    assert_eq!(text, expected);
    assert!(stderr(&output).contains("does-not-exist.xml"));
}

#[test]
fn malformed_file_fails() {
    let manifest = example("../src/rust/uxas-rust/Cargo.toml");
    let manifest = manifest.to_str().unwrap();
    let output = uxas_rust(&["-cfgPath", manifest]);
    assert_eq!(output.status.code(), Some(1));
    let prefix = "Could not load base XML file";
    assert!(stdout(&output).starts_with(prefix));
}
