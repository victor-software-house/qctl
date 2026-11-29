//! The `completion` verb from ctl-core and the `COMPLETE` request a shell
//! sends at each TAB.

#[path = "common/fixtures.rs"]
mod common;

use std::process::Output;

use common::{binary, stderr, stdout};

fn run(args: &[&str], vars: &[(&str, &str)]) -> Output {
    binary()
        .args(args)
        .envs(vars.iter().copied())
        .output()
        .expect("spawn qctl")
}

#[test]
fn each_shell_registers_qctl_through_complete() {
    for shell in ["bash", "zsh", "fish"] {
        let output = run(&["completion", shell], &[]);
        assert!(output.status.success(), "{shell}: {}", stderr(&output));
        let script = stdout(&output);
        assert!(script.contains("COMPLETE"), "{shell}: {script}");
        assert!(script.contains("qctl"), "{shell}: {script}");
    }
}

#[test]
fn json_output_is_one_tagged_script_record() {
    let output = run(&["completion", "zsh", "--format", "json"], &[]);
    assert!(output.status.success(), "{}", stderr(&output));
    let record: serde_json::Value =
        serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(record["type"], "script", "{record}");
    assert_eq!(record["shell"], "zsh", "{record}");
    assert!(
        record["text"]
            .as_str()
            .is_some_and(|text| text.contains("COMPLETE")),
        "{record}"
    );
}

#[test]
fn complete_offers_start_and_status_for_a_prefix() {
    let output = run(
        &["--", "qctl", "st"],
        &[("COMPLETE", "bash"), ("_CLAP_COMPLETE_INDEX", "1")],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    let candidates = stdout(&output);
    for verb in ["start", "status"] {
        assert!(
            candidates.lines().any(|line| line == verb),
            "{verb}: {candidates}"
        );
    }
}
