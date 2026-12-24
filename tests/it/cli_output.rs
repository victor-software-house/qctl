//! Binary contract: JSON/color/quiet output modes and `QCTL_*` environment
//! variables.

use indoc::indoc;
use rstest::rstest;
use serde_json::{Value, json};

use crate::common::{self, LedgerDir, MINIMAL, qctl, stderr};

#[test]
fn status_and_check_share_typed_json_output() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        active: QCTL-001
        queue:
          - id: QCTL-001
            title: now
            scope: qctl
            outcome: done
            blocked_by: []
            acceptance: [shipped]
        archive: []
        horizon:
          - id: QCTL-002
            title: later
            scope: qctl
            outcome: mapped
            reason: research
            open: missing fact
    "});
    let path = dir.path.to_str().unwrap();

    let status = qctl(&["status", "-f", path, "--format", "json"]);
    assert!(status.status.success(), "{}", stderr(&status));
    assert_eq!(status.stderr, Vec::<u8>::new());
    assert!(!status.stdout.contains(&0x1b));
    let status_json: Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(status_json["type"], "status");
    assert_eq!(status_json["ledger"]["active"], "QCTL-001");
    assert_eq!(status_json["ledger"]["queue"][0]["title"], "now");
    assert_eq!(status_json["ledger"]["horizon"][0]["reason"], "research");

    let check = qctl(&["check", "-f", path, "--no-git", "--format", "json"]);
    assert!(check.status.success(), "{}", stderr(&check));
    assert_eq!(check.stderr, Vec::<u8>::new());
    let check_json: Value = serde_json::from_slice(&check.stdout).unwrap();
    assert_eq!(check_json["type"], "check");
    assert_eq!(check_json["problems"], json!([]));
}

#[test]
fn failed_check_is_a_json_problem_array_on_stderr() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        active: null
        queue: []
        archive: []
        nope: true
    "});
    let output = qctl(&[
        "check",
        "-f",
        dir.path.to_str().unwrap(),
        "--no-git",
        "--format",
        "json",
    ]);
    assert!(!output.status.success());
    assert_eq!(output.stdout, Vec::<u8>::new());
    assert!(!output.stderr.contains(&0x1b));
    let report: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(report["type"], "check");
    let problems = report["problems"].as_array().unwrap();
    assert!(
        problems
            .iter()
            .any(|problem| problem.as_str().unwrap().contains("nope"))
    );
}

#[test]
fn quiet_suppresses_only_successful_human_output() {
    let dir = LedgerDir::empty();
    dir.write(MINIMAL);
    let path = dir.path.to_str().unwrap();

    let quiet = qctl(&["status", "-f", path, "--quiet"]);
    assert!(quiet.status.success(), "{}", stderr(&quiet));
    assert_eq!(quiet.stdout, Vec::<u8>::new());
    assert_eq!(quiet.stderr, Vec::<u8>::new());

    let json = qctl(&["status", "-f", path, "--quiet", "--format", "json"]);
    assert!(json.status.success(), "{}", stderr(&json));
    assert_eq!(json.stderr, Vec::<u8>::new());
    assert_eq!(
        serde_json::from_slice::<Value>(&json.stdout).unwrap()["type"],
        "status"
    );

    let failed = qctl(&["show", "QCTL-999", "-f", path, "--quiet"]);
    assert!(!failed.status.success());
    assert_eq!(failed.stdout, Vec::<u8>::new());
    assert!(stderr(&failed).contains("no task QCTL-999"));
}

#[test]
fn colorless_flags_render_the_same_document() {
    let dir = LedgerDir::empty();
    dir.write(MINIMAL);
    let path = dir.path.to_str().unwrap();
    let color = qctl(&["status", "-f", path, "--color", "never"]);
    let no_color = qctl(&["status", "-f", path, "--no-color"]);
    assert!(color.status.success(), "{}", stderr(&color));
    assert!(no_color.status.success(), "{}", stderr(&no_color));
    assert_eq!(color.stderr, Vec::<u8>::new());
    assert_eq!(no_color.stderr, Vec::<u8>::new());
    assert_eq!(color.stdout, no_color.stdout);
    assert!(!color.stdout.contains(&0x1b));
}

#[derive(Clone, Copy)]
enum JsonColorCase {
    GoodStatus,
    BrokenYamlCheck,
    DriftedOpenspecCheck,
    UnknownFlag,
    UnknownVerb,
}

/// Agent shells force colour through `CLICOLOR_FORCE`, `FORCE_COLOR`, and
/// `COLORTERM`. JSON output, a JSON error, a parse error, and the problems
/// `check` finds beside an `openspec/` tree stay plain under `--format json`
/// whatever they say, so `jq` never sees an ESC.
#[rstest]
#[case::good_status(JsonColorCase::GoodStatus)]
#[case::broken_yaml_check(JsonColorCase::BrokenYamlCheck)]
#[case::drifted_openspec_check(JsonColorCase::DriftedOpenspecCheck)]
#[case::unknown_flag(JsonColorCase::UnknownFlag)]
#[case::unknown_verb(JsonColorCase::UnknownVerb)]
fn json_output_holds_no_escape_byte_under_forced_colour(#[case] case: JsonColorCase) {
    let dir = LedgerDir::empty();
    let path = dir.path.to_str().expect("UTF-8 path").to_owned();
    let args: &[&str] = match case {
        JsonColorCase::GoodStatus => {
            dir.write(MINIMAL);
            &["status", "--format", "json", "--file", &path]
        }
        JsonColorCase::BrokenYamlCheck => {
            dir.write("nope: [\n");
            &["check", "--no-git", "--format", "json", "--file", &path]
        }
        JsonColorCase::DriftedOpenspecCheck => {
            dir.write(MINIMAL);
            dir.plant("openspec/config.yaml", "schema: spec-driven\n");
            dir.plant("openspec/changes/add-thing/proposal.md", "# Proposal\n");
            &["check", "--no-git", "--format", "json", "--file", &path]
        }
        JsonColorCase::UnknownFlag => &["status", "--bogus", "--format", "json"],
        JsonColorCase::UnknownVerb => &["--format=json", "nosuchverb"],
    };

    let output = common::binary()
        .args(args)
        .env("CLICOLOR_FORCE", "1")
        .env("FORCE_COLOR", "3")
        .env("COLORTERM", "truecolor")
        .output()
        .expect("spawn qctl");
    assert!(
        !output.stdout.contains(&0x1b) && !output.stderr.contains(&0x1b),
        "{args:?}: {}{}",
        common::stdout(&output),
        stderr(&output)
    );
    // A failed run writes its JSON to stderr and leaves stdout empty.
    let (json_bytes, other) = if output.status.success() {
        (&output.stdout, &output.stderr)
    } else {
        (&output.stderr, &output.stdout)
    };
    assert!(
        other.is_empty(),
        "{args:?}: {}",
        String::from_utf8_lossy(other)
    );
    let parsed: Value = serde_json::from_slice(json_bytes)
        .unwrap_or_else(|error| panic!("{args:?}: output is not JSON: {error}"));
    if matches!(case, JsonColorCase::DriftedOpenspecCheck) {
        assert_eq!(
            parsed["problems"],
            json!([
                "change add-thing is named by no row; point a row's plan at openspec/changes/add-thing/proposal.md"
            ])
        );
    }
}

/// Every long option reads `QCTL_<LONG>`, and the command line wins over the
/// variable.
#[test]
fn variables_set_flags_under_the_command_line() {
    let dir = LedgerDir::empty();
    dir.write(MINIMAL);
    let path = dir.path.to_string_lossy();
    let json = common::binary()
        .args(["status", "-f", &path])
        .env("QCTL_FORMAT", "json")
        .output()
        .expect("run qctl");
    assert!(json.status.success(), "{}", stderr(&json));
    serde_json::from_slice::<Value>(&json.stdout).expect("JSON on stdout");

    let pretty = common::binary()
        .args(["status", "-f", &path, "--format", "pretty"])
        .env("QCTL_FORMAT", "json")
        .output()
        .expect("run qctl");
    assert!(pretty.status.success(), "{}", stderr(&pretty));
    let parse_error = serde_json::from_slice::<Value>(&pretty.stdout).unwrap_err();
    assert!(parse_error.is_syntax(), "{parse_error}");
}

/// `QCTL_FILE` names the ledger; the retired `TASKS_LEDGER` does not.
#[test]
fn the_ledger_comes_from_qctl_file() {
    let dir = LedgerDir::empty();
    dir.write(MINIMAL);
    let elsewhere = LedgerDir::empty();
    let selected = common::binary()
        .args(["status", "--format", "json"])
        .env("QCTL_FILE", &dir.path)
        .current_dir(elsewhere.parent())
        .output()
        .expect("run qctl");
    assert!(selected.status.success(), "{}", stderr(&selected));

    let retired = common::binary()
        .arg("status")
        .env("TASKS_LEDGER", &dir.path)
        .current_dir(elsewhere.parent())
        .output()
        .expect("run qctl");
    assert!(!retired.status.success());
    assert!(
        stderr(&retired).contains("tasks.yaml"),
        "{}",
        stderr(&retired)
    );
}
