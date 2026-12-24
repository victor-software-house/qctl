//! Binary contract: `add` and the `add -> start -> archive` round trip.

use indoc::indoc;
use qctl::ledger::load;
use qctl::schema::Disposition;

use crate::common::{LedgerDir, MINIMAL, qctl, stderr, stdout};

#[test]
fn add_start_archive_round_trip() {
    let dir = LedgerDir::empty();
    assert!(
        qctl(&["init", "-p", "QCTL", "-f", dir.path.to_str().unwrap()])
            .status
            .success()
    );

    let add = qctl(&[
        "add",
        "-f",
        dir.path.to_str().unwrap(),
        "-t",
        "First",
        "-s",
        "qctl",
        "-o",
        "done",
        "-a",
        "shipped",
    ]);
    assert!(add.status.success(), "{}", stderr(&add));
    assert_eq!(stdout(&add).trim(), "QCTL-001");

    let start = qctl(&["start", "QCTL-001", "-f", dir.path.to_str().unwrap()]);
    assert!(start.status.success(), "{}", stderr(&start));

    let check = qctl(&["check", "-f", dir.path.to_str().unwrap(), "--no-git"]);
    assert!(check.status.success(), "{}", stderr(&check));

    let archive = qctl(&[
        "archive",
        "QCTL-001",
        "-f",
        dir.path.to_str().unwrap(),
        "-e",
        "landed",
    ]);
    assert!(archive.status.success(), "{}", stderr(&archive));

    let after = qctl(&["check", "-f", dir.path.to_str().unwrap(), "--no-git"]);
    assert!(after.status.success(), "{}", stderr(&after));
    let loaded = load(&dir.path).expect("archived ledger loads");
    assert_eq!(loaded.active, None);
    assert!(loaded.queue.is_empty());
    assert_eq!(loaded.archive.len(), 1);
    assert_eq!(loaded.archive[0].id, "QCTL-001");
    assert_eq!(loaded.archive[0].disposition, Some(Disposition::Completed));
    assert_eq!(loaded.archive[0].evidence, ["landed"]);
}

#[test]
fn add_writes_notes_blockers_plan_and_links() {
    let dir = LedgerDir::empty();
    assert!(
        qctl(&["init", "-p", "QCTL", "-f", dir.path.to_str().unwrap()])
            .status
            .success()
    );
    let first = qctl(&[
        "add",
        "-f",
        dir.path.to_str().unwrap(),
        "-t",
        "First",
        "-s",
        "qctl",
        "-o",
        "done",
        "-a",
        "shipped",
    ]);
    assert!(first.status.success(), "{}", stderr(&first));
    dir.plant("docs/plan.md", "# Plan\n");
    let second = qctl(&[
        "add",
        "-f",
        dir.path.to_str().unwrap(),
        "-t",
        "Second",
        "-s",
        "qctl",
        "-o",
        "done",
        "-a",
        "shipped",
        "--note",
        "Why this exists.",
        "--blocked-by",
        "QCTL-001",
        "--plan",
        "docs/plan.md",
        "--link",
        "https://example.com/x",
        "--after",
        "QCTL-001",
    ]);
    assert!(second.status.success(), "{}", stderr(&second));
    let loaded = load(&dir.path).expect("ledger loads");
    assert_eq!(loaded.queue.len(), 2);
    let second_row = &loaded.queue[1];
    assert_eq!(second_row.id, "QCTL-002");
    assert_eq!(second_row.notes.len(), 1);
    assert!(
        second_row.notes[0].ends_with(", Why this exists."),
        "{:?}",
        second_row.notes
    );
    assert_eq!(second_row.blocked_by, ["QCTL-001"]);
    assert_eq!(second_row.plan.as_deref(), Some("docs/plan.md"));
    assert_eq!(second_row.links, ["https://example.com/x"]);
    let check = qctl(&["check", "-f", dir.path.to_str().unwrap(), "--no-git"]);
    assert!(check.status.success(), "{}", stderr(&check));
}

#[test]
fn add_refuses_a_blocker_that_would_not_sit_earlier() {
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
            scope: s
            outcome: o
            blocked_by: []
            acceptance: [It holds.]
          - id: QCTL-002
            title: Second
            scope: s
            outcome: o
            blocked_by: []
            acceptance: [It holds.]
        archive: []
        horizon: []
    "#});
    let output = qctl(&[
        "add",
        "-f",
        dir.path.to_str().unwrap(),
        "-t",
        "Third",
        "-s",
        "s",
        "-o",
        "o",
        "-a",
        "a",
        "--before",
        "QCTL-002",
        "--blocked-by",
        "QCTL-002",
    ]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("is not earlier"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn add_refuses_to_become_queue_head_while_active_is_set() {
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
            scope: s
            outcome: o
            blocked_by: []
            acceptance: [It holds.]
        archive: []
        horizon: []
    "#});
    let output = qctl(&[
        "add",
        "-f",
        dir.path.to_str().unwrap(),
        "-t",
        "Ahead",
        "-s",
        "s",
        "-o",
        "o",
        "-a",
        "a",
        "--before",
        "QCTL-001",
    ]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("queue[0]"), "{}", stderr(&output));
}

#[test]
fn add_refuses_a_plan_that_is_not_a_file() {
    let dir = LedgerDir::empty();
    dir.write(MINIMAL);
    let output = qctl(&[
        "add",
        "-f",
        dir.path.to_str().unwrap(),
        "-t",
        "t",
        "-s",
        "s",
        "-o",
        "o",
        "-a",
        "a",
        "--plan",
        "docs/nope.md",
    ]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("missing plan docs/nope.md"),
        "{}",
        stderr(&output)
    );
    assert_eq!(dir.read(), MINIMAL);
}

#[test]
fn add_refuses_an_empty_plan() {
    let dir = LedgerDir::empty();
    dir.write(MINIMAL);
    let output = qctl(&[
        "add",
        "-f",
        dir.path.to_str().unwrap(),
        "-t",
        "t",
        "-s",
        "s",
        "-o",
        "o",
        "-a",
        "a",
        "--plan",
        "",
    ]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("--plan needs a path"),
        "{}",
        stderr(&output)
    );
    assert_eq!(dir.read(), MINIMAL);
}

#[test]
fn add_refuses_a_plan_outside_the_repository() {
    let dir = LedgerDir::empty();
    dir.write(MINIMAL);
    let output = qctl(&[
        "add",
        "-f",
        dir.path.to_str().unwrap(),
        "-t",
        "t",
        "-s",
        "s",
        "-o",
        "o",
        "-a",
        "a",
        "--plan",
        "../elsewhere.md",
    ]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("must stay inside the repository"),
        "{}",
        stderr(&output)
    );
    assert_eq!(dir.read(), MINIMAL);
}

#[test]
fn add_refuses_a_plan_that_is_not_markdown() {
    let dir = LedgerDir::empty();
    dir.write(MINIMAL);
    dir.plant("docs/plan.txt", "not markdown\n");
    let output = qctl(&[
        "add",
        "-f",
        dir.path.to_str().unwrap(),
        "-t",
        "t",
        "-s",
        "s",
        "-o",
        "o",
        "-a",
        "a",
        "--plan",
        "docs/plan.txt",
    ]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("must be a markdown document"),
        "{}",
        stderr(&output)
    );
    assert_eq!(dir.read(), MINIMAL);
}

#[test]
fn add_accepts_a_plan_whose_name_contains_dotdot() {
    let dir = LedgerDir::empty();
    dir.write(MINIMAL);
    dir.plant("docs/foo..bar.md", "# Plan\n");
    let output = qctl(&[
        "add",
        "-f",
        dir.path.to_str().unwrap(),
        "-t",
        "t",
        "-s",
        "s",
        "-o",
        "o",
        "-a",
        "a",
        "--plan",
        "docs/foo..bar.md",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let check = qctl(&["check", "-f", dir.path.to_str().unwrap(), "--no-git"]);
    assert!(check.status.success(), "{}", stderr(&check));
    assert!(dir.read().contains("plan: docs/foo..bar.md"));
}

#[test]
fn add_to_an_empty_queue_does_not_invent_before() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
        active: QCTL-099
        queue: []
        archive: []
        horizon: []
    "#});
    let output = qctl(&[
        "add",
        "-f",
        dir.path.to_str().unwrap(),
        "-t",
        "t",
        "-s",
        "s",
        "-o",
        "o",
        "-a",
        "a",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stderr(&output), "");
    let loaded = load(&dir.path).expect("ledger loads");
    assert_eq!(loaded.queue.len(), 1);
    assert_eq!(loaded.queue[0].id, "QCTL-001");
}

#[test]
fn notes_flag_is_note_not_notes() {
    let dir = LedgerDir::empty();
    dir.write(MINIMAL);
    let rejected = qctl(&[
        "add",
        "-f",
        dir.path.to_str().unwrap(),
        "-t",
        "t",
        "-s",
        "s",
        "-o",
        "o",
        "-a",
        "a",
        "--notes",
        "old",
    ]);
    assert!(!rejected.status.success());
}
