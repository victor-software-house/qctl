//! `qctl edit`: the fields it rewrites, the positions it allows, and which
//! list takes which field.

use indoc::indoc;
use qctl::ledger::load;
use rstest::rstest;

use crate::common::{self, LedgerDir, qctl, stderr};

#[test]
fn queued_edit_updates_only_requested_fields_and_preserves_flow_lists() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
        active: QCTL-001
        queue:
          - id: QCTL-001
            title: Old
            scope: core
            outcome: Keep the outcome.
            blocked_by: []
            acceptance: [It holds.]
            notes:
              - First note.
              - Second note.
            links: [https://old.example/a:b]

          - id: QCTL-002
            title: Untouched
            scope: other
            outcome: This row stays byte-identical.
            blocked_by: []
            acceptance: [It holds.]
        archive: []
        horizon: []
    "#});
    let untouched_before = dir
        .read()
        .split_once("  - id: QCTL-002")
        .expect("second row")
        .1
        .to_owned();
    let path = dir.path.to_string_lossy();
    let output = qctl(&[
        "edit",
        "QCTL-001",
        "-f",
        &path,
        "-t",
        "New",
        "-n",
        "Third note.",
        "-a",
        "A second condition.",
        "-L",
        "https://new.example",
        "-x",
        "note:1",
        "-x",
        "link:https://old.example/a:b",
        "-R",
        "1",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));

    let body = dir.read();
    let ledger = load(&dir.path).expect("edited ledger loads");
    let row = &ledger.queue[0];
    assert_eq!(row.title, "New");
    assert_eq!(row.acceptance, ["It holds.", "A second condition."]);
    assert_eq!(row.links, ["https://new.example"]);
    assert_eq!(row.notes.len(), 2, "{:?}", row.notes);
    assert_eq!(row.notes[0], "Second note.");
    assert!(row.notes[1].ends_with(", Third note."), "{:?}", row.notes);
    assert!(
        body.lines()
            .any(|line| line == "    acceptance: [It holds., A second condition.]"),
        "{body}"
    );
    assert!(
        body.lines()
            .any(|line| line == "    links: [https://new.example]"),
        "{body}"
    );
    let untouched_after = body.split_once("  - id: QCTL-002").expect("second row").1;
    assert_eq!(untouched_after, untouched_before);
}

#[test]
fn queue_position_revalidates_every_dependency() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
        active: QCTL-001
        queue:
          - id: QCTL-001
            title: First
            scope: core
            outcome: First.
            blocked_by: []
            acceptance: [It holds.]
          - id: QCTL-002
            title: Second
            scope: core
            outcome: Second.
            blocked_by: [QCTL-001]
            acceptance: [It holds.]
          - id: QCTL-003
            title: Third
            scope: core
            outcome: Third.
            blocked_by: []
            acceptance: [It holds.]
        archive: []
        horizon: []
    "#});
    let path = dir.path.to_string_lossy();

    let moved = qctl(&[
        "edit",
        "QCTL-003",
        "-f",
        &path,
        "-b",
        "QCTL-002",
        "-p",
        "after:QCTL-002",
    ]);
    assert!(moved.status.success(), "{}", stderr(&moved));
    let body = dir.read();
    assert!(
        body.find("id: QCTL-002") < body.find("id: QCTL-003"),
        "{body}"
    );

    let refused = qctl(&["edit", "QCTL-002", "-f", &path, "-p", "after:QCTL-003"]);
    assert!(!refused.status.success());
    assert!(stderr(&refused).contains("QCTL-003 <- QCTL-002 is not earlier"));
    assert_eq!(dir.read(), body);
}

const ARCHIVE_AND_HORIZON: &str = indoc! {r#"
    schema_version: 6
    prefix: QCTL
    style:
      timezone: "+00:00"
    active: null
    queue: []
    archive:
      - id: QCTL-001
        title: Done
        scope: core
        completed: 2026-08-01T09:12:00
        outcome: Done.
        evidence: [landed]
        notes: [Keep]
        links: [https://example.com]
    horizon:
      - id: QCTL-002
        title: Later
        scope: core
        reason: research
        outcome: Later.
        open: Need a fact.
        notes: [Old]
"#};

#[test]
fn archive_row_accepts_note_evidence_and_link_edits() {
    let dir = LedgerDir::empty();
    dir.write(ARCHIVE_AND_HORIZON);
    let path = dir.path.to_string_lossy();

    let archive = qctl(&[
        "edit",
        "QCTL-001",
        "-f",
        &path,
        "-n",
        "New",
        "-e",
        "verified",
        "-x",
        "note:Keep",
        "-x",
        "link:1",
    ]);
    assert!(archive.status.success(), "{}", stderr(&archive));
    let ledger = load(&dir.path).expect("edited ledger loads");
    let row = &ledger.archive[0];
    assert_eq!(row.evidence, ["landed", "verified"]);
    assert_eq!(row.links, Vec::<String>::new());
    assert_eq!(row.notes.len(), 1);
    assert!(row.notes[0].ends_with(", New"), "{:?}", row.notes);
}

#[rstest]
#[case::archive_title(
    "QCTL-001",
    &["-t", "Nope"],
    "archive rows accept only plan, note, evidence, and link ops"
)]
#[case::archive_scope(
    "QCTL-001",
    &["-s", "other"],
    "archive rows accept only plan, note, evidence, and link ops"
)]
#[case::archive_outcome(
    "QCTL-001",
    &["-o", "Other."],
    "archive rows accept only plan, note, evidence, and link ops"
)]
#[case::archive_acceptance(
    "QCTL-001",
    &["-a", "It holds."],
    "archive rows accept only plan, note, evidence, and link ops"
)]
#[case::archive_blocked_by(
    "QCTL-001",
    &["-b", "QCTL-002"],
    "archive rows accept only plan, note, evidence, and link ops"
)]
#[case::horizon_position(
    "QCTL-002",
    &["-p", "front"],
    "horizon rows do not accept --position"
)]
fn row_section_policy_refuses_disallowed_flags(
    #[case] id: &str,
    #[case] flags: &[&str],
    #[case] expected: &str,
) {
    let dir = LedgerDir::empty();
    dir.write(ARCHIVE_AND_HORIZON);
    let path = dir.path.to_string_lossy().into_owned();
    let mut args = vec!["edit", id, "-f", &path];
    args.extend(flags);
    let output = qctl(&args);
    assert!(!output.status.success(), "{id} {flags:?} was accepted");
    assert!(stderr(&output).contains(expected), "{}", stderr(&output));
    assert_eq!(dir.read(), ARCHIVE_AND_HORIZON);
}

#[test]
fn an_archived_row_follows_its_moved_plan() {
    let dir = LedgerDir::empty();
    dir.plant(
        "openspec/changes/archive/2026-08-01-done/proposal.md",
        "# Done",
    );
    dir.write(indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
        active: null
        queue: []
        archive:
          - id: QCTL-001
            title: Done
            scope: core
            completed: 2026-08-01T09:12:00
            outcome: Done.
            evidence: [landed]
            plan: openspec/changes/done/proposal.md
        horizon: []
    "#});
    let path = dir.path.to_string_lossy();
    let moved = "openspec/changes/archive/2026-08-01-done/proposal.md";

    let stale = qctl(&["check", "--no-git", "-f", &path, "--format", "json"]);
    assert!(!stale.status.success());
    let report: serde_json::Value =
        serde_json::from_slice(&stale.stderr).expect("stale check JSON");
    assert_eq!(
        report["problems"],
        serde_json::json!([
            "missing plan openspec/changes/done/proposal.md; change done was archived to openspec/changes/archive/2026-08-01-done/; run qctl close-from-openspec"
        ])
    );

    let repoint = qctl(&["edit", "QCTL-001", "-f", &path, "-l", moved]);
    assert!(repoint.status.success(), "{}", stderr(&repoint));
    assert_eq!(
        load(&dir.path).expect("load").archive[0].plan.as_deref(),
        Some(moved)
    );
    let check = qctl(&["check", "--no-git", "-f", &path]);
    assert!(check.status.success(), "{}", stderr(&check));

    let missing = qctl(&["edit", "QCTL-001", "-f", &path, "-l", "nope.md"]);
    assert!(!missing.status.success());
    assert!(
        stderr(&missing).contains("missing plan nope.md"),
        "{}",
        stderr(&missing)
    );

    let unset = qctl(&["edit", "QCTL-001", "-f", &path, "-U", "plan"]);
    assert!(unset.status.success(), "{}", stderr(&unset));
    assert_eq!(load(&dir.path).expect("load").archive[0].plan, None);
}

#[rstest]
#[case::id(&["--id", "value"], "unexpected argument")]
#[case::completed(&["--completed", "value"], "unexpected argument")]
#[case::remove_title(&["-x", "title:value"], "remove field must be")]
fn id_completed_and_unknown_remove_fields_are_not_editable(
    #[case] flags: &[&str],
    #[case] expected: &str,
) {
    let dir = LedgerDir::empty();
    dir.write(common::MINIMAL);
    let path = dir.path.to_string_lossy().into_owned();
    let mut args = vec!["edit", "QCTL-001", "-f", &path];
    args.extend(flags);
    let output = qctl(&args);
    assert!(!output.status.success());
    assert!(stderr(&output).contains(expected), "{}", stderr(&output));
}
