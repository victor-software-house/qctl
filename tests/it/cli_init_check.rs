//! Binary contract: `init`, `check`, and `style.timezone` validation.

use indoc::indoc;
use insta::assert_snapshot;
use qctl::{ledger::load, schema};
use rstest::rstest;

use crate::common::{self, LedgerDir, MINIMAL, qctl, stderr, stdout};

#[test]
fn init_writes_ledger_without_schema_copy() {
    let dir = LedgerDir::empty();
    let output = qctl(&["init", "-p", "frk", "-f", dir.path.to_str().unwrap()]);
    assert!(output.status.success(), "{}", stderr(&output));
    let body = dir.read();
    let loaded = load(&dir.path).expect("initialized ledger loads");
    assert_eq!(loaded.schema_version, schema::VERSION);
    assert_eq!(loaded.prefix, "FRK");
    assert_eq!(loaded.active, None);
    assert!(loaded.queue.is_empty());
    assert!(loaded.archive.is_empty());
    assert!(loaded.horizon.is_empty());
    assert_eq!(
        body.lines().next(),
        Some(
            "# yaml-language-server: $schema=https://raw.githubusercontent.com/victor-software-house/qctl/main/schema/tasks.schema.json"
        )
    );
    assert!(body.lines().any(|line| line == "horizon: []"), "{body}");
    assert!(!dir.parent().join("tasks.schema.json").exists());
}

#[test]
fn init_writes_the_offset_it_is_given() {
    let dir = LedgerDir::empty();
    let path = dir.path.to_string_lossy();
    let output = qctl(&["init", "-p", "frk", "-z", "+05:30", "-f", &path]);
    assert!(output.status.success(), "{}", stderr(&output));
    let body = dir.read();
    assert!(
        body.contains(indoc! {r#"
            style:
              timezone: "+05:30"
        "#}),
        "{body}"
    );
}

/// Without `--timezone`, `init` writes the machine's offset, and the ledger
/// it writes takes a note straight away.
#[test]
fn init_writes_this_machines_offset_without_one() {
    let dir = LedgerDir::empty();
    let path = dir.path.to_string_lossy();
    let output = qctl(&["init", "-p", "frk", "-f", &path]);
    assert!(output.status.success(), "{}", stderr(&output));
    let body = dir.read();
    let zone = body
        .lines()
        .find_map(|line| line.strip_prefix("  timezone: "))
        .unwrap_or_else(|| panic!("no timezone in {body}"));
    let offset = zone.trim_matches('"');
    assert!(
        offset.len() == 6 && offset.starts_with(['+', '-']) && offset.get(3..4) == Some(":"),
        "{zone}"
    );
    let added = qctl(&[
        "add", "-f", &path, "-t", "t", "-s", "s", "-o", "o", "-a", "a", "-n", "First.",
    ]);
    assert!(added.status.success(), "{}", stderr(&added));
}

#[test]
fn init_refuses_a_zone_that_is_not_an_offset() {
    let dir = LedgerDir::empty();
    let path = dir.path.to_string_lossy();
    let output = qctl(&["init", "-p", "frk", "-z", "America/Sao_Paulo", "-f", &path]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("America/Sao_Paulo is not an offset from UTC"),
        "{}",
        stderr(&output)
    );
    assert!(!dir.path.exists());
}

const NO_ZONE_LEDGER: &str = indoc! {"
    schema_version: 6
    prefix: QCTL
    active: QCTL-001
    queue:
      - id: QCTL-001
        title: t
        scope: s
        outcome: o
        blocked_by: []
        acceptance:
          - a
    archive: []
    horizon: []
"};

/// A ledger with no `style.timezone` still reads.
#[rstest]
#[case::status(&["status"])]
#[case::check(&["check", "--no-git"])]
#[case::show(&["show", "QCTL-001"])]
fn a_ledger_without_a_zone_still_reads(#[case] args: &[&str]) {
    let dir = LedgerDir::empty();
    dir.write(NO_ZONE_LEDGER);
    let path = dir.path.to_string_lossy().into_owned();
    let mut argv = args.to_vec();
    argv.extend(["-f", &path]);
    let output = qctl(&argv);
    assert!(output.status.success(), "{args:?}: {}", stderr(&output));
}

/// Every verb that writes a ledger without `style.timezone` refuses, names the
/// key and the line to add, and leaves the file as it was.
#[rstest]
#[case::add(&["add", "-t", "t", "-s", "s", "-o", "o", "-a", "a"])]
#[case::edit_title(&["edit", "QCTL-001", "-t", "New"])]
#[case::edit_note(&["edit", "QCTL-001", "-n", "A note."])]
#[case::archive(&["archive", "QCTL-001", "-e", "Done."])]
#[case::park(&["park", "QCTL-001", "-r", "research", "-O", "Later."])]
#[case::fmt(&["fmt"])]
fn a_ledger_without_a_zone_refuses_every_write(#[case] args: &[&str]) {
    let dir = LedgerDir::empty();
    dir.write(NO_ZONE_LEDGER);
    let path = dir.path.to_string_lossy().into_owned();
    let mut argv = args.to_vec();
    argv.extend(["-f", &path]);
    let output = qctl(&argv);
    assert!(!output.status.success(), "{args:?} was accepted");
    let error = stderr(&output);
    assert!(
        error.contains(
            r#"declares no style.timezone, the UTC offset qctl writes its stamps in: add the line `timezone: ""#
        ),
        "{args:?}: {error}"
    );
    assert_eq!(dir.read(), NO_ZONE_LEDGER, "{args:?}");
}

#[test]
fn check_refuses_a_zone_name_in_place_of_an_offset() {
    common::refused(
        &MINIMAL.replace(r#"timezone: "+00:00""#, "timezone: America/Sao_Paulo"),
        "timezone",
    );
}

/// An old note keeps passing `check` without a time: no rule reads it back.
#[test]
fn check_takes_an_old_note_without_a_time() {
    common::accepted(&common::queued(indoc! {"
        - id: QCTL-001
          title: t
          scope: s
          outcome: o
          blocked_by: []
          acceptance: [a]
          notes:
            - 2026-10-15, found in review
    "}));
}

/// A ledger that left out `style.timezone` wrote `completed` in `+00:00`, the
/// old default. With archived rows, the refusal asks for that offset, since
/// any other one would misread every stamp already written.
#[rstest]
#[case::add(&["add", "-t", "t", "-s", "s", "-o", "o", "-a", "a"])]
#[case::archive(&["archive", "QCTL-002", "-e", "Done."])]
fn a_ledger_with_archived_rows_and_no_zone_is_told_to_keep_utc(#[case] args: &[&str]) {
    let ledger = indoc! {"
        schema_version: 6
        prefix: QCTL
        active: QCTL-002
        queue:
          - id: QCTL-002
            title: t
            scope: s
            outcome: o
            blocked_by: []
            acceptance:
              - a
        archive:
          - id: QCTL-001
            title: done
            scope: s
            completed: 2026-12-06T18:00:00
            outcome: o
            evidence: [landed]
        horizon: []
    "};
    let dir = LedgerDir::empty();
    dir.write(ledger);
    let path = dir.path.to_string_lossy().into_owned();
    let mut argv = args.to_vec();
    argv.extend(["-f", &path]);
    let output = qctl(&argv);
    assert!(!output.status.success(), "{args:?} was accepted");
    let error = stderr(&output);
    assert!(
        error.contains(
            r#"declares no style.timezone, the UTC offset qctl writes its stamps in: add the line `timezone: "+00:00"` under `style:`, starting that block if the file has none. Its archive's completed stamps were written in +00:00, and any other offset reinterprets every one of them"#
        ),
        "{args:?}: {error}"
    );
    assert_eq!(dir.read(), ledger, "{args:?}");
}

#[test]
fn init_refuses_overwrite_without_force() {
    let dir = LedgerDir::empty();
    dir.write(MINIMAL);
    let output = qctl(&["init", "-p", "QCTL", "-f", dir.path.to_str().unwrap()]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("already exists"));
}

#[test]
fn check_accepts_own_repo_shape() {
    let dir = LedgerDir::empty();
    dir.write(MINIMAL);
    let output = qctl(&["check", "-f", dir.path.to_str().unwrap(), "--no-git"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("ok"));
}

#[test]
fn a_schema_error_from_check_names_its_line() {
    let (ok, complaint) = common::check(&common::queued(indoc! {"
        - id: Q-1
          title: t
          scope: s
          outcome: o
          blocked_by: []
          acceptance: [a]
    "}));
    assert!(!ok, "{complaint}");
    assert!(
        complaint.contains("tasks.yaml:7:9: /queue/0/id:"),
        "{complaint}"
    );
}

#[test]
fn a_value_error_from_a_verb_names_its_line() {
    let dir = LedgerDir::empty();
    dir.write(&MINIMAL.replace("prefix: QCTL", "prefix: q"));
    let output = qctl(&["status", "-f", dir.path.to_str().unwrap()]);
    assert!(!output.status.success(), "expected invalid prefix failure");
    let _guard = dir.snapshot_scope(None);
    assert_snapshot!(stderr(&output));
}

#[test]
fn a_duplicate_key_is_refused_on_its_line() {
    let dir = LedgerDir::empty();
    dir.write(&common::queued(indoc! {"
        - id: QCTL-001
          title: t
          title: again
          scope: s
          outcome: o
          blocked_by: []
          acceptance: [a]
    "}));
    let output = qctl(&["status", "-f", dir.path.to_str().unwrap()]);
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("tasks.yaml:9:"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn check_accepts_archive_notes() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        active: null
        queue: []
        archive:
          - id: QCTL-001
            title: done
            scope: s
            completed: 2026-08-17T09:12:00
            outcome: o
            evidence: [landed]
            notes:
              - Keep the context that would not fit in evidence.
    "});
    let output = qctl(&["check", "-f", dir.path.to_str().unwrap(), "--no-git"]);
    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn check_rejects_unknown_field() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        active: null
        queue: []
        archive: []
        nope: true
    "});
    let output = qctl(&["check", "-f", dir.path.to_str().unwrap(), "--no-git"]);
    assert!(!output.status.success());
}
