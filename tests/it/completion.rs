//! The `completion` verb from ctl-core and the `COMPLETE` request a shell
//! sends at each TAB.

use std::process::Output;

use rstest::rstest;

use crate::common::{binary, stderr, stdout};

fn run(args: &[&str], vars: &[(&str, &str)]) -> Output {
    binary()
        .args(args)
        .envs(vars.iter().copied())
        .output()
        .expect("spawn qctl")
}

#[rstest]
#[case::bash("bash")]
#[case::zsh("zsh")]
#[case::fish("fish")]
fn each_shell_registers_qctl_through_complete(#[case] shell: &str) {
    let output = run(&["completion", shell], &[]);
    assert!(output.status.success(), "{shell}: {}", stderr(&output));
    let script = stdout(&output);
    insta::with_settings!({
        omit_expression => true,
        snapshot_path => "../snapshots",
        prepend_module_to_snapshot => false,
    }, {
        insta::assert_snapshot!(format!("completion__{shell}"), script);
    });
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
    let mut got: Vec<&str> = candidates.lines().collect();
    got.sort_unstable();
    assert_eq!(got, ["start", "status"], "{candidates}");
}
