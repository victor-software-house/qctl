//! List items through `add`, `edit`, and `fmt`, in each declared layout
//! and quotes.

use ctl_core::input::Input;
use indoc::indoc;
use rstest::rstest;
use time::OffsetDateTime;
use time::macros::offset;

use crate::common::{self, LedgerDir, qctl, stderr};

#[test]
fn every_note_is_written_on_its_own_line() {
    let dir = LedgerDir::empty();
    dir.write(common::MINIMAL);
    let path = dir.path.to_string_lossy();
    let output = qctl(&[
        "add",
        "-f",
        &path,
        "-t",
        "t",
        "-s",
        "s",
        "-o",
        "o",
        "-a",
        "Done: every row passes",
        "-n",
        "2026-10-15 09:00, Short context.",
        "-n",
        "2026-10-15 09:00: found in review",
        "-n",
        "2026-10-15 09:00 BRT, found in review",
        "-n",
        "2026-10-15 09:00: it's blocked on review",
        "-n",
        "2026-10-15 09:00, Done: every row passes",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let body = dir.read();
    let written: Vec<&str> = body
        .lines()
        .skip_while(|line| line.trim_start() != "acceptance:")
        .collect();
    let expected = [
        "    acceptance:",
        "      - 'Done: every row passes'",
        "    notes:",
        "      - 2026-10-15 09:00, Short context.",
        "      - '2026-10-15 09:00: found in review'",
        "      - 2026-10-15 09:00 BRT, found in review",
        r#"      - "2026-10-15 09:00: it's blocked on review""#,
        "      - '2026-10-15 09:00, Done: every row passes'",
    ];
    assert_eq!(
        written.get(..expected.len()),
        Some(expected.as_slice()),
        "{body}"
    );
    assert!(!body.contains("''"), "{body}");
}

#[rstest]
#[case::add_newline(
    &["add", "-t", "t", "-s", "s", "-o", "o", "-a", "a"],
    indoc! {"
        First line.
        Second line.
    "}.trim_end(),
)]
#[case::add_cr(
    &["add", "-t", "t", "-s", "s", "-o", "o", "-a", "a"],
    "One line.\r",
)]
#[case::edit_newline(
    &["edit", "QCTL-001"],
    indoc! {"
        First line.
        Second line.
    "}.trim_end(),
)]
#[case::edit_cr(&["edit", "QCTL-001"], "One line.\r")]
fn a_note_holding_a_line_break_is_refused(#[case] verb: &[&str], #[case] note: &str) {
    let dir = LedgerDir::empty();
    let ledger = common::queued(QUEUED);
    dir.write(&ledger);
    let path = dir.path.to_string_lossy().into_owned();
    let mut argv = verb.to_vec();
    argv.extend(["-n", note, "-f", &path]);
    let output = qctl(&argv);
    assert!(!output.status.success(), "{verb:?} was accepted");
    let error = stderr(&output);
    assert!(
        error.contains("a note is one line: pass each line as its own -n/--note"),
        "{error}"
    );
    assert_eq!(dir.read(), ledger);
}

/// Under `list_items: auto`, a note keeps its line breaks as a literal block,
/// and `fmt` leaves it that way.
#[test]
fn the_automatic_layout_keeps_line_breaks() {
    let dir = LedgerDir::empty();
    dir.write(AUTO);
    let path = dir.path.to_string_lossy();
    let notes = [
        "2026-10-15 09:00, Short context.",
        "2026-10-15 09:00, Source: the colon stays readable.",
        indoc! {"
            2026-10-15 09:00, First intentional line.
            Second intentional line.

            Next paragraph.
        "}
        .trim_end(),
        indoc! {"
            2026-10-15 09:00, Plain first line.
              Indented second line.
        "}
        .trim_end(),
        "2026-10-15 09:00, one trailing\n",
        indoc! {"
            2026-10-15 09:00, two trailing

        "},
    ];
    let mut argv = vec![
        "add", "-f", &path, "-t", "t", "-s", "s", "-o", "o", "-a", "a",
    ];
    argv.extend(notes.iter().flat_map(|note| ["-n", note]));
    let output = qctl(&argv);
    assert!(output.status.success(), "{}", stderr(&output));
    let body = dir.read();
    let written: Vec<&str> = body
        .lines()
        .skip_while(|line| line.trim_start() != "notes:")
        .collect();
    let expected = [
        "    notes:",
        "      - 2026-10-15 09:00, Short context.",
        "      - '2026-10-15 09:00, Source: the colon stays readable.'",
        "      - |-",
        "        2026-10-15 09:00, First intentional line.",
        "        Second intentional line.",
        "",
        "        Next paragraph.",
        "      - |-",
        "        2026-10-15 09:00, Plain first line.",
        "          Indented second line.",
    ];
    assert_eq!(
        written.get(..expected.len()),
        Some(expected.as_slice()),
        "{body}"
    );
    assert_eq!(strings(&row(&body)["notes"]), notes);

    let formatted = qctl(&["fmt", "-f", &path]);
    assert!(formatted.status.success(), "{}", stderr(&formatted));
    assert_eq!(dir.read(), body);
}

#[test]
fn single_quotes_when_the_ledger_asks() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
          quotes: single
        active: null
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
    "#});
    let path = dir.path.to_string_lossy();
    let output = qctl(&[
        "edit",
        "QCTL-001",
        "-f",
        &path,
        "-n",
        "2026-10-15 09:00: it's blocked",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let body = dir.read();
    assert!(
        has_line(&body, "      - '2026-10-15 09:00: it''s blocked'"),
        "{body}"
    );
}

#[test]
fn edit_uses_the_same_item_writer() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
        active: null
        queue:
          - id: QCTL-001
            title: t
            scope: s
            outcome: o
            blocked_by: []
            acceptance:
              - a
            notes:
              - Existing.
        archive: []
        horizon: []
    "#});
    let path = dir.path.to_string_lossy();
    let output = qctl(&[
        "edit",
        "QCTL-001",
        "-f",
        &path,
        "-n",
        "2026-10-15 09:00, Context: added.",
        "-a",
        "It's checked: yes",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let expected = indoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
        active: null
        queue:
          - id: QCTL-001
            title: t
            scope: s
            outcome: o
            blocked_by: []
            acceptance:
              - a
              - "It's checked: yes"
            notes:
              - Existing.
              - '2026-10-15 09:00, Context: added.'
        archive: []
        horizon: []
    "#};
    assert_eq!(dir.read(), expected);
}

/// `fmt` writes every block item on one line and every string in the
/// declared quotes, a second run finds nothing to change, and each value
/// reads back as it did, a multi-line note as its lines.
#[test]
fn fmt_keeps_every_value_and_settles() {
    let dir = LedgerDir::empty();
    dir.write(indoc! {r#"
        schema_version: 6
        prefix: "QCTL"
        style:
          timezone: "+00:00"
        active: QCTL-001
        queue:
          - id: QCTL-001
            title: 'It''s here: now'
            scope: "s"
            outcome: o
            blocked_by: []
            acceptance:
              - >-
                The first half,
                and the second half.
            notes:
              - >2-
                2026-09-28: the old shape
              - |-
                Lead: the design.

                1. It's the first.
              - "First.\nSecond."
              - |+
                Kept: a final line break.

        archive: []
        horizon: []
    "#});
    let path = dir.path.to_string_lossy();
    let before = row(&dir.read());

    let formatted = qctl(&["fmt", "-f", &path]);
    assert!(formatted.status.success(), "{}", stderr(&formatted));
    let once = dir.read();
    let after = row(&once);
    assert_eq!(after["title"], before["title"], "title");
    assert_eq!(after["scope"], before["scope"], "scope");
    assert_eq!(after["acceptance"], before["acceptance"], "acceptance");
    assert!(has_line(&once, r#"    title: "It's here: now""#), "{once}");
    assert!(has_line(&once, "prefix: QCTL"), "{once}");
    assert!(has_line(&once, "    scope: s"), "{once}");
    let expected_notes: Vec<String> = strings(&before["notes"])
        .iter()
        .flat_map(|note| note.split('\n'))
        .filter(|line| !line.trim().is_empty())
        .map(ToOwned::to_owned)
        .collect();
    assert_eq!(strings(&after["notes"]), expected_notes);
    assert!(
        !once.lines().any(|line| {
            let item = line.trim_start();
            item.starts_with("- >") || item.starts_with("- |")
        }),
        "{once}"
    );

    let again = qctl(&["fmt", "--check", "-f", &path]);
    assert!(again.status.success(), "{}", stderr(&again));
    assert_eq!(dir.read(), once);
}

/// A note `add` or `edit` writes opens with the minute it was added, in the
/// zone the ledger declares. The zone here is 5 hours 30 minutes east, so a
/// stamp taken in UTC or in the machine's zone would not match.
#[rstest]
#[case::add(
    &["add", "-t", "t", "-s", "s", "-o", "o", "-a", "a", "-n", "Added by add."],
    "Added by add.",
)]
#[case::edit(
    &["edit", "QCTL-001", "-n", "Added by edit."],
    "Added by edit.",
)]
fn a_note_opens_with_the_minute_it_was_added_in_the_ledgers_zone(
    #[case] args: &[&str],
    #[case] note: &str,
) {
    let dir = LedgerDir::empty();
    dir.write(&common::queued(QUEUED).replace(r#"timezone: "+00:00""#, r#"timezone: "+05:30""#));
    let path = dir.path.to_string_lossy().into_owned();
    let zone = offset!(+05:30);
    let before = minute(OffsetDateTime::now_utc().to_offset(zone));
    let mut argv = args.to_vec();
    argv.extend(["-f", &path]);
    let output = qctl(&argv);
    assert!(output.status.success(), "{}", stderr(&output));
    let after = minute(OffsetDateTime::now_utc().to_offset(zone));
    let body = dir.read();
    assert!(
        [&before, &after]
            .iter()
            .any(|taken| has_line(&body, &format!("      - {taken}, {note}"))),
        "{body}"
    );
}

const DATED_REFUSAL: &str = r#"opens with a date but not with "YYYY-MM-DD HH:MM""#;

/// A note that opens with a day and no time is refused, and so is an empty
/// one, which would otherwise hold only the stamp; nothing is written.
#[rstest]
#[case::add_day_comma(
    &["add", "-t", "t", "-s", "s", "-o", "o", "-a", "a"],
    "2026-12-06, the dream job failed",
    DATED_REFUSAL,
)]
#[case::add_day_colon(
    &["add", "-t", "t", "-s", "s", "-o", "o", "-a", "a"],
    "2026-12-06: the dream job failed",
    DATED_REFUSAL,
)]
#[case::add_empty(
    &["add", "-t", "t", "-s", "s", "-o", "o", "-a", "a"],
    "",
    "a note is empty",
)]
#[case::add_whitespace(
    &["add", "-t", "t", "-s", "s", "-o", "o", "-a", "a"],
    "   ",
    "a note is empty",
)]
#[case::edit_day_comma(
    &["edit", "QCTL-001"],
    "2026-12-06, the dream job failed",
    DATED_REFUSAL,
)]
#[case::edit_day_colon(
    &["edit", "QCTL-001"],
    "2026-12-06: the dream job failed",
    DATED_REFUSAL,
)]
#[case::edit_empty(&["edit", "QCTL-001"], "", "a note is empty")]
#[case::edit_whitespace(&["edit", "QCTL-001"], "   ", "a note is empty")]
fn a_day_alone_or_empty_note_is_refused(
    #[case] verb: &[&str],
    #[case] note: &str,
    #[case] refusal: &str,
) {
    let dir = LedgerDir::empty();
    let ledger = common::queued(QUEUED);
    dir.write(&ledger);
    let path = dir.path.to_string_lossy().into_owned();
    let mut argv = verb.to_vec();
    argv.extend(["-n", note, "-f", &path]);
    let output = qctl(&argv);
    assert!(!output.status.success(), "{verb:?} was accepted");
    let error = stderr(&output);
    assert!(error.contains(refusal), "{verb:?}: {error}");
    assert_eq!(dir.read(), ledger);
}

/// A note that already opens with its minute keeps it, also with a zone word
/// after that minute.
#[test]
fn a_note_keeps_its_own_minute() {
    let dir = LedgerDir::empty();
    let ledger = common::queued(QUEUED);
    dir.write(&ledger);
    let path = dir.path.to_string_lossy();
    let kept = [
        "2026-11-30 09:05, measured before the upgrade",
        "2026-11-30 09:05 BRT, measured before the upgrade",
    ];
    let output = qctl(&[
        "edit", "QCTL-001", "-f", &path, "-n", kept[0], "-n", kept[1],
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(strings(&row(&dir.read())["notes"]), kept);
}

/// `YYYY-MM-DD HH:MM`, the way a note's stamp is written.
fn minute(moment: OffsetDateTime) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        moment.year(),
        u8::from(moment.month()),
        moment.day(),
        moment.hour(),
        moment.minute()
    )
}

fn has_line(body: &str, wanted: &str) -> bool {
    body.lines().any(|line| line == wanted)
}

fn row(body: &str) -> serde_json::Value {
    let ledger: serde_json::Value = Input::new("tasks.yaml", body)
        .parse()
        .expect("parse output");
    ledger["queue"][0].clone()
}

fn strings(list: &serde_json::Value) -> Vec<String> {
    list.as_array()
        .expect("a list")
        .iter()
        .map(|item| item.as_str().expect("a string").to_owned())
        .collect()
}

/// One queued row, `QCTL-001`.
const QUEUED: &str = indoc! {"
    - id: QCTL-001
      title: t
      scope: s
      outcome: o
      blocked_by: []
      acceptance:
        - a
"};

/// An empty ledger that writes its list items in the automatic layout.
const AUTO: &str = indoc! {r#"
    schema_version: 6
    prefix: QCTL
    style:
      timezone: "+00:00"
      list_items: auto
    active: null
    queue: []
    archive: []
    horizon: []
"#};
