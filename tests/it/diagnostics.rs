//! Snapshot tests for `ctl-core` source-excerpt diagnostics on invalid
//! `qctl` ledgers in both pretty terminal and JSON output modes.

use indoc::indoc;
use insta::assert_snapshot;
use rstest::{Context, rstest};
use serde_json::Value;

use crate::common::{LedgerDir, qctl, stderr};

#[derive(Clone, Copy)]
enum OutputFormat {
    Pretty,
    Json,
}

const BROKEN_YAML: &str = indoc! {"
    schema_version: 6
    prefix: QCTL
    active: null
    queue: [
    archive: []
"};

const INVALID_LEDGER: &str = indoc! {"
    schema_version: 6
    prefix: 123bad
    active: null
    queue:
      - id: QCTL-001
        title: Valid title
        scope: ''
        outcome: Something is true.
        blocked_by: []
        acceptance: [It holds.]
    archive: []
    horizon: []
"};

#[rstest]
#[case::pretty_broken_yaml(BROKEN_YAML, OutputFormat::Pretty)]
#[case::json_broken_yaml(BROKEN_YAML, OutputFormat::Json)]
#[case::pretty_invalid_field(INVALID_LEDGER, OutputFormat::Pretty)]
#[case::json_invalid_field(INVALID_LEDGER, OutputFormat::Json)]
fn invalid_ledger_renders_structured_diagnostics(
    #[context] ctx: Context,
    #[case] body: &str,
    #[case] format: OutputFormat,
) {
    let dir = LedgerDir::empty();
    dir.write(body);
    let _guard = dir.snapshot_scope(ctx.description);
    let path = dir.path.to_str().expect("UTF-8 temp path");
    let args: &[&str] = match format {
        OutputFormat::Pretty => &["status", "--no-color", "-f", path],
        OutputFormat::Json => &["status", "--format", "json", "-f", path],
    };

    let output = qctl(args);
    assert!(!output.status.success(), "expected invalid ledger failure");
    assert_eq!(output.stdout, Vec::<u8>::new(), "expected empty stdout");
    assert!(
        !output.stderr.contains(&0x1b),
        "unexpected ANSI escape in stderr"
    );

    let text = stderr(&output);
    match format {
        OutputFormat::Json => {
            let parsed: Value = serde_json::from_str(&text)
                .unwrap_or_else(|error| panic!("invalid JSON diagnostic ({error}): {text}"));
            let pretty = serde_json::to_string_pretty(&parsed).expect("pretty JSON");
            assert_snapshot!(pretty);
        }
        OutputFormat::Pretty => {
            assert_snapshot!(text);
        }
    }
}
