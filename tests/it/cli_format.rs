//! Binary contract: `show`, stamp zones, and `fmt`.

use indoc::indoc;
use time::{
    Duration, OffsetDateTime, PrimitiveDateTime,
    macros::{format_description, offset},
};

use crate::common::{self, LedgerDir, qctl, stderr, stdout};

/// The ledger declares its zone, so a stamp is already local and `show` must
/// not shift it — only separate the day from the time. This stamp sits late in
/// the evening on purpose: a version that converted it, in either direction,
/// would name a different day and not merely a different hour.
#[test]
fn show_reads_a_stamp_without_moving_it() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "-03:00"
        active: null
        queue: []
        archive:
          - id: QCTL-001
            title: Shipped late
            scope: qctl
            completed: 2026-08-16T23:08:28
            outcome: It shipped.
            evidence: [The tag exists.]
    "#});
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
    dir.write(indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "-03:00"
        active: QCTL-001
        queue:
          - id: QCTL-001
            title: About to close
            scope: qctl
            outcome: Something is true.
            blocked_by: []
            acceptance: [It holds.]
        archive: []
    "#});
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
    let written = PrimitiveDateTime::parse(
        stamp,
        format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]"),
    )
    .unwrap_or_else(|error| panic!("{stamp}: {error}"))
    .assume_offset(offset!(-3));
    let drift = OffsetDateTime::now_utc() - written;
    assert!(
        drift.abs() < Duration::seconds(30),
        "{stamp} read as -03:00 is {drift} from now, so it was not written in that zone"
    );
}

/// `fmt --check` is for a hook: it writes nothing, exits non-zero, and says
/// which line to look at rather than only that something is out of style.
#[test]
fn fmt_check_names_the_line_and_writes_nothing() {
    let dir = LedgerDir::empty();
    let untidy = indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
        active: null
        queue: []
        archive: []
        horizon: []


    "#};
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
    let tight = indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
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
    "#};
    dir.write(tight);
    let path = dir.path.to_str().unwrap();
    let output = qctl(&["fmt", "--check", "-f", path]);
    assert!(!output.status.success(), "accepted a lost separator");
    assert_eq!(dir.read(), tight, "--check wrote to the file");

    let fixed = qctl(&["fmt", "-f", path]);
    assert!(fixed.status.success(), "{}", stderr(&fixed));
    let expected = indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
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
    "#};
    assert_eq!(dir.read(), expected);
    assert!(qctl(&["fmt", "--check", "-f", path]).status.success());
}

/// A comment directly above a key belongs to that list and moves with it. One
/// with a blank line under it belongs to no list, so the lists trade places
/// around it and it stays where it was written.
#[test]
fn fmt_moves_lists_around_a_comment_that_belongs_to_none() {
    let dir = LedgerDir::empty();
    let orphaned = indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
          section_order: [queue, horizon, archive]
        active: null
        queue: []

        # A note with a blank line under it, so it sits between the lists.

        archive: []
        horizon: []
    "#};
    dir.write(orphaned);
    let output = qctl(&["fmt", "-f", dir.path.to_str().unwrap()]);
    assert!(output.status.success(), "{}", stderr(&output));
    let expected = indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
          section_order: [queue, horizon, archive]
        active: null
        queue: []

        # A note with a blank line under it, so it sits between the lists.

        horizon: []
        archive: []
    "#};
    assert_eq!(dir.read(), expected);
}
