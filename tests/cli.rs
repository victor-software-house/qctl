//! Binary contract: init, check, add, start, archive, park, promote.

#[path = "common/fixtures.rs"]
mod common;

use common::{LedgerDir, MINIMAL, qctl, stderr, stdout};
use indoc::indoc;

#[test]
fn init_writes_ledger_without_schema_copy() {
    let dir = LedgerDir::empty();
    let output = qctl(&["init", "-p", "frk", "-f", dir.path.to_str().unwrap()]);
    assert!(output.status.success(), "{}", stderr(&output));
    let body = dir.read();
    assert!(body.contains("prefix: FRK"));
    assert!(body.contains("horizon: []"));
    assert!(body.contains("$schema="));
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

/// A ledger with no `style.timezone` still reads. Every verb that writes it
/// refuses, names the key and the line to add, and leaves the file as it was.
#[test]
fn a_ledger_without_a_zone_reads_and_refuses_every_write() {
    let ledger = indoc! {"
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
    let dir = LedgerDir::empty();
    dir.write(ledger);
    let path = dir.path.to_string_lossy();
    for args in [
        ["status"].as_slice(),
        ["check", "--no-git"].as_slice(),
        ["show", "QCTL-001"].as_slice(),
    ] {
        let mut argv = args.to_vec();
        argv.extend(["-f", &path]);
        let output = qctl(&argv);
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));
    }
    for args in [
        ["add", "-t", "t", "-s", "s", "-o", "o", "-a", "a"].as_slice(),
        ["edit", "QCTL-001", "-t", "New"].as_slice(),
        ["edit", "QCTL-001", "-n", "A note."].as_slice(),
        ["archive", "QCTL-001", "-e", "Done."].as_slice(),
        ["park", "QCTL-001", "-r", "research", "-O", "Later."].as_slice(),
        ["fmt"].as_slice(),
    ] {
        let mut argv = args.to_vec();
        argv.extend(["-f", &path]);
        let output = qctl(&argv);
        assert!(!output.status.success(), "{args:?} was accepted");
        let error = stderr(&output);
        assert!(
            error.contains("declares no style.timezone"),
            "{args:?}: {error}"
        );
        assert!(
            error.contains(r#"add the line `timezone: ""#),
            "{args:?}: {error}"
        );
        assert_eq!(dir.read(), ledger, "{args:?}");
    }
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
#[test]
fn a_ledger_with_archived_rows_and_no_zone_is_told_to_keep_utc() {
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
    let path = dir.path.to_string_lossy();
    for args in [
        ["add", "-t", "t", "-s", "s", "-o", "o", "-a", "a"].as_slice(),
        ["archive", "QCTL-002", "-e", "Done."].as_slice(),
    ] {
        let mut argv = args.to_vec();
        argv.extend(["-f", &path]);
        let output = qctl(&argv);
        assert!(!output.status.success(), "{args:?} was accepted");
        let error = stderr(&output);
        assert!(
            error.contains(r#"add the line `timezone: "+00:00"`"#),
            "{args:?}: {error}"
        );
        assert!(
            error.contains("reinterprets every one of them"),
            "{args:?}: {error}"
        );
        assert_eq!(dir.read(), ledger, "{args:?}");
    }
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
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("tasks.yaml:2:9: prefix:"),
        "{}",
        stderr(&output)
    );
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

/// The ledger declares its zone, so a stamp is already local and `show` must
/// not shift it — only separate the day from the time. This stamp sits late in
/// the evening on purpose: a version that converted it, in either direction,
/// would name a different day and not merely a different hour.
#[test]
fn show_reads_a_stamp_without_moving_it() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: \"-03:00\"
        active: null
        queue: []
        archive:
          - id: QCTL-001
            title: Shipped late
            scope: qctl
            completed: 2026-08-16T23:08:28
            outcome: It shipped.
            evidence: [The tag exists.]
    "});
    let output = qctl(&[
        "show",
        "QCTL-001",
        "-f",
        dir.path.to_str().unwrap(),
        "--format",
        "pretty",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output).trim_end(),
        "QCTL-001  Shipped late  (archived 2026-08-16 23:08:28)"
    );
}

/// Agent and CI captures pipe every stream and set no `COLUMNS`, so the
/// fallback width is what keeps `show` inside a readable line there.
#[test]
fn piped_show_without_columns_stays_within_80_columns() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        active: null
        queue: []
        archive:
          - id: QCTL-001
            title: Keep every piped line inside the fallback width even when a title runs far past what one line holds
            scope: qctl
            completed: 2026-08-16T23:08:28
            outcome: It shipped.
            evidence: [The tag exists.]
    "});
    let output = common::binary()
        .args([
            "show",
            "QCTL-001",
            "-f",
            dir.path.to_str().unwrap(),
            "--format",
            "pretty",
        ])
        .env_remove("COLUMNS")
        .output()
        .expect("spawn qctl");
    assert!(output.status.success(), "{}", stderr(&output));
    let out = stdout(&output);
    assert!(out.lines().count() > 1, "{out}");
    assert!(out.lines().all(|line| line.chars().count() <= 80), "{out}");
}

/// The zone a stamp is written in comes from the ledger, and the only way to
/// see that is to read the stamp back as the declared zone and land on now.
/// Written in UTC instead, it would be three hours out.
#[test]
fn archive_stamps_in_the_zone_the_ledger_declares() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: \"-03:00\"
        active: QCTL-001
        queue:
          - id: QCTL-001
            title: About to close
            scope: qctl
            outcome: Something is true.
            blocked_by: []
            acceptance: [It holds.]
        archive: []
    "});
    let archived = qctl(&[
        "archive",
        "QCTL-001",
        "-f",
        dir.path.to_str().unwrap(),
        "-e",
        "It shipped.",
    ]);
    assert!(archived.status.success(), "{}", stderr(&archived));

    let body = dir.read();
    let stamp = body
        .lines()
        .find_map(|line| line.trim().strip_prefix("completed: "))
        .expect("a stamp");
    let written = time::PrimitiveDateTime::parse(
        stamp,
        time::macros::format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]"),
    )
    .unwrap_or_else(|error| panic!("{stamp}: {error}"))
    .assume_offset(time::macros::offset!(-3));
    let drift = time::OffsetDateTime::now_utc() - written;
    assert!(
        drift.abs() < time::Duration::seconds(30),
        "{stamp} read as -03:00 is {drift} from now, so it was not written in that zone"
    );
}

/// `fmt --check` is for a hook: it writes nothing, exits non-zero, and says
/// which line to look at rather than only that something is out of style.
#[test]
fn fmt_check_names_the_line_and_writes_nothing() {
    let dir = LedgerDir::empty();
    let untidy = indoc! {"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: \"+00:00\"
        active: null
        queue: []
        archive: []
        horizon: []


    "};
    dir.write(untidy);
    let output = qctl(&["fmt", "--check", "-f", dir.path.to_str().unwrap()]);
    assert!(!output.status.success(), "accepted an untidy ledger");
    assert!(
        stderr(&output).contains("is not in its declared style"),
        "{}",
        stderr(&output)
    );
    assert_eq!(dir.read(), untidy, "--check wrote to the file");

    let fixed = qctl(&["fmt", "-f", dir.path.to_str().unwrap()]);
    assert!(fixed.status.success(), "{}", stderr(&fixed));
    assert!(dir.read().ends_with("horizon: []\n"));
    assert!(
        qctl(&["fmt", "--check", "-f", dir.path.to_str().unwrap()])
            .status
            .success()
    );
}

/// A lost separator is a style difference like any other: `--check` refuses
/// it and leaves the file alone, and `fmt` puts it back.
#[test]
fn fmt_check_refuses_a_lost_row_separator() {
    let dir = LedgerDir::empty();
    let tight = indoc! {"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: \"+00:00\"
          row_spacing: blank_line
        active: null
        queue:
          - id: QCTL-001
            title: First
            scope: qctl
            outcome: o
            blocked_by: []
            acceptance: [a]
          - id: QCTL-002
            title: Second
            scope: qctl
            outcome: o
            blocked_by: []
            acceptance: [a]
        archive: []
        horizon: []
    "};
    dir.write(tight);
    let path = dir.path.to_str().unwrap();
    let output = qctl(&["fmt", "--check", "-f", path]);
    assert!(!output.status.success(), "accepted a lost separator");
    assert_eq!(dir.read(), tight, "--check wrote to the file");

    let fixed = qctl(&["fmt", "-f", path]);
    assert!(fixed.status.success(), "{}", stderr(&fixed));
    assert!(
        // ast-grep-ignore: no-escaped-newline -- TODO(QCTL-064)
        dir.read().contains("acceptance: [a]\n\n  - id: QCTL-002"),
        "{}",
        dir.read()
    );
    assert!(qctl(&["fmt", "--check", "-f", path]).status.success());
}

/// A comment directly above a key belongs to that list and moves with it. One
/// with a blank line under it belongs to no list, so the lists trade places
/// around it and it stays where it was written.
#[test]
fn fmt_moves_lists_around_a_comment_that_belongs_to_none() {
    let dir = LedgerDir::empty();
    let orphaned = indoc! {"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: \"+00:00\"
          section_order: [queue, horizon, archive]
        active: null
        queue: []

        # A note with a blank line under it, so it sits between the lists.

        archive: []
        horizon: []
    "};
    dir.write(orphaned);
    let output = qctl(&["fmt", "-f", dir.path.to_str().unwrap()]);
    assert!(output.status.success(), "{}", stderr(&output));
    let expected = indoc! {"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: \"+00:00\"
          section_order: [queue, horizon, archive]
        active: null
        queue: []

        # A note with a blank line under it, so it sits between the lists.

        horizon: []
        archive: []
    "};
    assert_eq!(dir.read(), expected);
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
    let body = dir.read();
    assert!(body.contains("disposition: completed"));
    assert!(body.contains("QCTL-001"));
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
    let body = dir.read();
    assert!(
        body.contains("notes:") && body.contains("Why this exists."),
        "{body}"
    );
    assert!(
        // ast-grep-ignore: no-escaped-newline -- TODO(QCTL-064)
        body.contains("blocked_by:\n      - QCTL-001") || body.contains("blocked_by: [QCTL-001]"),
        "{body}"
    );
    assert!(body.contains("plan: docs/plan.md"), "{body}");
    assert!(body.contains("https://example.com/x"), "{body}");
    let check = qctl(&["check", "-f", dir.path.to_str().unwrap(), "--no-git"]);
    assert!(check.status.success(), "{}", stderr(&check));
}

#[test]
fn add_refuses_a_blocker_that_would_not_sit_earlier() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: \"+00:00\"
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
    "});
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
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: \"+00:00\"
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
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: \"+00:00\"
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
    "});
    let output = qctl(&[
        "promote",
        "QCTL-002",
        "-f",
        dir.path.to_str().unwrap(),
        "-a",
        "It holds.",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let body = dir.read();
    assert!(body.contains("active: QCTL-001"), "{body}");
    assert!(!body.contains("reason: research"), "{body}");
    let check = qctl(&["check", "-f", dir.path.to_str().unwrap(), "--no-git"]);
    assert!(check.status.success(), "{}", stderr(&check));
}

#[test]
fn start_refuses_blocked_or_horizon() {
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
    let blocked = qctl(&["start", "QCTL-002", "-f", dir.path.to_str().unwrap()]);
    assert!(!blocked.status.success());
    assert!(stderr(&blocked).contains("blocked"));

    let horizon = qctl(&["start", "QCTL-009", "-f", dir.path.to_str().unwrap()]);
    assert!(!horizon.status.success());
    assert!(stderr(&horizon).contains("not queued"));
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
    let output = qctl(&["status", "-f", dir.path.to_str().unwrap()]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("QCTL-001"));
    assert!(text.contains("QCTL-008"));
    assert!(text.contains("evaluation"));
}

#[test]
fn park_demotes_a_queued_row_and_writes_a_missing_horizon_key() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: \"+00:00\"
        active: QCTL-001
        queue:
          - id: QCTL-001
            title: later
            scope: s
            outcome: o
            blocked_by: []
            acceptance: [It holds.]
        archive: []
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
    assert!(output.status.success(), "{}", stderr(&output));
    let body = dir.read();
    assert!(body.contains("horizon:"), "{body}");
    assert!(body.contains("reason: research"), "{body}");
    assert!(body.contains("active: null"), "{body}");
    assert!(!body.contains("acceptance:"), "{body}");
}

#[test]
fn park_reads_its_reason_from_qctl_reason_and_refuses_kind() {
    let dir = LedgerDir::empty();
    let body = indoc! {"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: \"+00:00\"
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
    "};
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
    assert!(dir.read().contains("reason: deferred"), "{}", dir.read());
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
    dir.write(indoc! {"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: \"+00:00\"
        active: QCTL-099
        queue: []
        archive: []
        horizon: []
    "});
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
    assert!(!stderr(&output).contains("--before"), "{}", stderr(&output));
    assert!(dir.read().contains("QCTL-001"));
}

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
    assert!(!status.stdout.contains(&b'\x1b'));
    let status_json: serde_json::Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(status_json["type"], "status");
    assert_eq!(status_json["ledger"]["active"], "QCTL-001");
    assert_eq!(status_json["ledger"]["queue"][0]["title"], "now");
    assert_eq!(status_json["ledger"]["horizon"][0]["reason"], "research");

    let check = qctl(&["check", "-f", path, "--no-git", "--format", "json"]);
    assert!(check.status.success(), "{}", stderr(&check));
    assert_eq!(check.stderr, Vec::<u8>::new());
    let check_json: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    assert_eq!(check_json["type"], "check");
    assert_eq!(check_json["problems"], serde_json::json!([]));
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
    assert!(!output.stderr.contains(&b'\x1b'));
    let report: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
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
        serde_json::from_slice::<serde_json::Value>(&json.stdout).unwrap()["type"],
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
    assert!(!color.stdout.contains(&b'\x1b'));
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

/// Agent shells force colour through `CLICOLOR_FORCE`, `FORCE_COLOR`, and
/// `COLORTERM`. JSON output, a JSON error, a parse error, and the problems
/// `check` finds beside an `openspec/` tree stay plain under `--format json`
/// whatever they say, so `jq` never sees an ESC.
#[test]
fn json_output_holds_no_escape_byte_under_forced_colour() {
    let good = LedgerDir::empty();
    good.write(MINIMAL);
    let bad = LedgerDir::empty();
    bad.write("nope: [\n");
    let drifted = LedgerDir::empty();
    drifted.write(MINIMAL);
    drifted.plant("openspec/config.yaml", "schema: spec-driven\n");
    drifted.plant("openspec/changes/add-thing/proposal.md", "# Proposal\n");
    let good = good.path.to_str().expect("UTF-8 path").to_owned();
    let bad_path = bad.path.to_str().expect("UTF-8 path").to_owned();
    let drifted_path = drifted.path.to_str().expect("UTF-8 path").to_owned();
    let cases: [&[&str]; 5] = [
        &["status", "--format", "json", "--file", &good],
        &["check", "--no-git", "--format", "json", "--file", &bad_path],
        &[
            "check",
            "--no-git",
            "--format",
            "json",
            "--file",
            &drifted_path,
        ],
        &["status", "--bogus", "--format", "json"],
        &["--format=json", "nosuchverb"],
    ];
    for args in cases {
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
            stdout(&output),
            stderr(&output)
        );
        // A failed run writes its JSON to stderr and leaves stdout empty.
        let (json, other) = if output.status.success() {
            (&output.stdout, &output.stderr)
        } else {
            (&output.stderr, &output.stdout)
        };
        assert!(
            other.is_empty(),
            "{args:?}: {}",
            String::from_utf8_lossy(other)
        );
        serde_json::from_slice::<serde_json::Value>(json)
            .unwrap_or_else(|error| panic!("{args:?}: output is not JSON: {error}"));
        if args.contains(&drifted_path.as_str()) {
            assert!(
                String::from_utf8_lossy(json).contains("change add-thing is named by no row"),
                "{}",
                String::from_utf8_lossy(json)
            );
        }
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
    serde_json::from_slice::<serde_json::Value>(&json.stdout).expect("JSON on stdout");

    let pretty = common::binary()
        .args(["status", "-f", &path, "--format", "pretty"])
        .env("QCTL_FORMAT", "json")
        .output()
        .expect("run qctl");
    assert!(pretty.status.success(), "{}", stderr(&pretty));
    let _ = serde_json::from_slice::<serde_json::Value>(&pretty.stdout).unwrap_err();
}

/// `QCTL_FILE` names the ledger; the retired `TASKS_LEDGER` does not.
#[test]
fn the_ledger_comes_from_qctl_file() {
    let dir = LedgerDir::empty();
    dir.write(MINIMAL);
    let elsewhere = tempfile::tempdir().expect("temp dir");
    let selected = common::binary()
        .args(["status", "--format", "json"])
        .env("QCTL_FILE", &dir.path)
        .current_dir(elsewhere.path())
        .output()
        .expect("run qctl");
    assert!(selected.status.success(), "{}", stderr(&selected));

    let retired = common::binary()
        .arg("status")
        .env("TASKS_LEDGER", &dir.path)
        .current_dir(elsewhere.path())
        .output()
        .expect("run qctl");
    assert!(!retired.status.success());
    assert!(
        stderr(&retired).contains("tasks.yaml"),
        "{}",
        stderr(&retired)
    );
}
