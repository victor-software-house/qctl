//! Binary contract: `start`, `park`, `promote`, `status`, and `skill`.

use indoc::indoc;
use qctl::ledger::load;
use qctl::schema::Reason;
use rstest::rstest;

use crate::common::{self, LedgerDir, qctl, stderr, stdout};

#[test]
fn promote_refuses_a_queued_id() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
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
    "});
    let output = qctl(&[
        "promote",
        "QCTL-001",
        "-f",
        dir.path.to_str().unwrap(),
        "-a",
        "a",
    ]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("not on the horizon"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn promote_keeps_active_on_the_queue_head() {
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
        horizon:
          - id: QCTL-002
            title: Parked
            scope: s
            outcome: o
            reason: research
            open: missing
    "#});
    let output = qctl(&[
        "promote",
        "QCTL-002",
        "-f",
        dir.path.to_str().unwrap(),
        "-a",
        "It holds.",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let loaded = load(&dir.path).expect("promoted ledger loads");
    assert_eq!(loaded.active.as_deref(), Some("QCTL-001"));
    assert!(loaded.horizon.is_empty());
    let queue_ids: Vec<&str> = loaded.queue.iter().map(|task| task.id.as_str()).collect();
    assert_eq!(queue_ids, ["QCTL-001", "QCTL-002"]);
    let check = qctl(&["check", "-f", dir.path.to_str().unwrap(), "--no-git"]);
    assert!(check.status.success(), "{}", stderr(&check));
}

#[rstest]
#[case::blocked("QCTL-002", "blocked")]
#[case::horizon("QCTL-009", "not queued")]
fn start_refuses_blocked_or_horizon(#[case] id: &str, #[case] expected: &str) {
    let dir = LedgerDir::empty();
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        active: null
        queue:
          - id: QCTL-002
            title: blocked
            scope: s
            outcome: o
            blocked_by: [QCTL-001]
            acceptance: [a]
          - id: QCTL-001
            title: first
            scope: s
            outcome: o
            blocked_by: []
            acceptance: [a]
        archive: []
        horizon:
          - id: QCTL-009
            title: later
            scope: s
            outcome: o
            reason: research
            open: unknown
    "});
    let output = qctl(&["start", id, "-f", dir.path.to_str().unwrap()]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains(expected), "{}", stderr(&output));
}

#[test]
fn skill_stub_guide_and_topics_render_cleanly() {
    let stub = qctl(&["skill", "--stub"]);
    assert!(stub.status.success(), "{}", stderr(&stub));
    assert_eq!(stub.stderr, Vec::<u8>::new());
    let stub_text = String::from_utf8(stub.stdout).unwrap();
    assert!(stub_text.lines().take(2).eq(["---", "name: qctl"]));

    let guide = qctl(&["skill"]);
    assert!(guide.status.success(), "{}", stderr(&guide));
    let guide_text = String::from_utf8(guide.stdout).unwrap();
    assert_eq!(guide_text.lines().next(), Some("# qctl"));

    let topic = qctl(&["skill", "lists"]);
    assert!(topic.status.success(), "{}", stderr(&topic));
    let topic_text = String::from_utf8(topic.stdout).unwrap();
    assert_eq!(topic_text.lines().next(), Some("# qctl skill: lists"));
}

#[test]
fn status_lists_horizon() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        active: QCTL-001
        queue:
          - id: QCTL-001
            title: now
            scope: s
            outcome: o
            blocked_by: []
            acceptance: [a]
        archive: []
        horizon:
          - id: QCTL-008
            title: later
            scope: s
            outcome: o
            reason: evaluation
            open: wait
    "});
    let path = dir.path.to_str().unwrap();
    let output = qctl(&["status", "-f", path]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output).replace(path, "<ledger>");
    insta::with_settings!({
        omit_expression => true,
        snapshot_path => "../snapshots",
        prepend_module_to_snapshot => false,
    }, {
        insta::assert_snapshot!("cli_verbs__status_lists_horizon", text);
    });
}

#[test]
fn park_demotes_a_queued_row_and_writes_a_missing_horizon_key() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
        active: QCTL-001
        queue:
          - id: QCTL-001
            title: later
            scope: s
            outcome: o
            blocked_by: []
            acceptance: [It holds.]
        archive: []
    "#});
    let output = qctl(&[
        "park",
        "QCTL-001",
        "-f",
        dir.path.to_str().unwrap(),
        "-r",
        "research",
        "-O",
        "wait",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let loaded = load(&dir.path).expect("parked ledger loads");
    assert_eq!(loaded.active, None);
    assert!(loaded.queue.is_empty());
    assert_eq!(loaded.horizon.len(), 1);
    assert_eq!(loaded.horizon[0].id, "QCTL-001");
    assert_eq!(loaded.horizon[0].reason, Reason::Research);
    assert_eq!(loaded.horizon[0].open, "wait");
}

#[test]
fn park_reads_its_reason_from_qctl_reason_and_refuses_kind() {
    let dir = LedgerDir::empty();
    let body = indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
        active: null
        queue:
          - id: QCTL-001
            title: later
            scope: s
            outcome: o
            blocked_by: []
            acceptance: [It holds.]
        archive: []
        horizon: []
    "#};
    dir.write(body);
    let path = dir.path.to_str().unwrap();

    let old = qctl(&[
        "park", "QCTL-001", "-f", path, "--kind", "research", "-O", "wait",
    ]);
    assert!(!old.status.success());
    assert!(stderr(&old).contains("--kind"), "{}", stderr(&old));
    assert_eq!(dir.read(), body);

    let output = common::binary()
        .args(["park", "QCTL-001", "-f", path, "-O", "wait"])
        .env("QCTL_REASON", "deferred")
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    let loaded = load(&dir.path).expect("parked ledger loads");
    assert_eq!(loaded.horizon.len(), 1);
    assert_eq!(loaded.horizon[0].reason, Reason::Deferred);
}

#[test]
fn park_refuses_when_a_queued_row_still_names_it() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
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
            blocked_by: [QCTL-001]
            acceptance: [It holds.]
        archive: []
        horizon: []
    "});
    let output = qctl(&[
        "park",
        "QCTL-001",
        "-f",
        dir.path.to_str().unwrap(),
        "-r",
        "research",
        "-O",
        "wait",
    ]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("still blocks"),
        "{}",
        stderr(&output)
    );
}
