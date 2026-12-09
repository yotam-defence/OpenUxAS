//! Verifies that the Ctrl-C handler terminates the process with status 1.
//!
//! The test re-executes its own binary as a child: the child installs the
//! handler and waits, and the parent sends it `SIGINT`.

#![cfg(unix)]

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CHILD_ENV: &str = "UXAS_CTRL_C_CHILD";

#[test]
fn sigint_exits_with_status_one() {
    if std::env::var_os(CHILD_ENV).is_some() {
        uxas_rust::install_ctrl_c_handler().expect("failed to install handler");
        println!("UXAS_CTRL_C_READY");
        std::thread::sleep(Duration::from_secs(30));
        return;
    }

    let mut child = Command::new(std::env::current_exe().expect("current exe"))
        .args(["sigint_exits_with_status_one", "--exact", "--nocapture"])
        .args(["--test-threads=1"])
        .env(CHILD_ENV, "1")
        .stdout(Stdio::piped())
        .spawn()
        .expect("failed to spawn child");

    let stdout = child.stdout.take().expect("child stdout");
    let mut ready = false;
    for line in BufReader::new(stdout).lines() {
        if line.expect("read line").contains("UXAS_CTRL_C_READY") {
            ready = true;
            break;
        }
    }
    assert!(ready, "child never reported readiness");

    let signalled = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .expect("failed to run kill");
    assert!(signalled.success());

    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.try_wait().expect("try_wait") {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("child did not exit after SIGINT");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(
        status.code(),
        Some(uxas_rust::ctrl_c_handler::INTERRUPTED_EXIT_STATUS)
    );
    assert_eq!(status.code(), Some(1));
}
