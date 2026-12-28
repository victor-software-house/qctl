//! The moments qctl writes into a ledger: when a row left the queue, and the
//! minute each note was taken. Both are written in the one fixed offset the
//! ledger declares in `style.timezone`, and carry no offset of their own.
//!
//! Every function takes the moment it writes, so a test names that moment
//! instead of reading the clock.

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use time::{Date, OffsetDateTime, PrimitiveDateTime, UtcOffset, macros::format_description};

use crate::schema::Ledger;

/// The offset a ledger's stamps are written in. A ledger that declares none
/// still reads, but nothing may write a stamp into it.
///
/// # Errors
///
/// Fails when the ledger has no `style.timezone`, naming the key and the line
/// to add, or when the value is not an offset from UTC.
pub(crate) fn zone(path: &Path, ledger: &Ledger) -> Result<UtcOffset> {
    let Some(zone) = ledger.style.timezone.as_deref() else {
        bail!(
            "{path} declares no style.timezone, the UTC offset qctl writes its stamps in: {hint}",
            path = path.display(),
            hint = missing_zone_hint(ledger)?,
        );
    };
    offset(zone)
}

/// The line a ledger without a zone should add, and why.
///
/// Before `style.timezone` had to be declared, a ledger that left it out
/// wrote `completed` in `+00:00`. An archive with rows holds those stamps,
/// so any other offset would move every one of them and leave the archive out
/// of order against the next stamp. A ledger with an empty archive has no
/// stamp to keep, so the machine's offset is offered when the system reports
/// one, and an example otherwise.
fn missing_zone_hint(ledger: &Ledger) -> Result<String> {
    const LINE: &str = "under `style:`, starting that block if the file has none";
    match (
        !ledger.archive.is_empty(),
        UtcOffset::current_local_offset(),
    ) {
        (true, _) => Ok(format!(
            r#"add the line `timezone: "+00:00"` {LINE}. Its archive's completed stamps were written in +00:00, and any other offset reinterprets every one of them"#
        )),
        (false, Err(_)) => Ok(format!(
            r#"add a line such as `timezone: "-03:00"` {LINE}, with the offset the ledger's stamps should be written in"#
        )),
        (false, Ok(here)) => Ok(format!(
            r#"add the line `timezone: "{here}"` {LINE}, this machine's offset now, or the offset the ledger's stamps should be written in"#,
            here = offset_text(here)?,
        )),
    }
}

/// An offset as a ledger spells it: `-03:00`, `+00:00`.
///
/// # Errors
///
/// Fails when the text is not a sign, two digits of hours, a colon, and two
/// digits of minutes.
pub(crate) fn offset(text: &str) -> Result<UtcOffset> {
    UtcOffset::parse(
        text,
        format_description!("[offset_hour sign:mandatory]:[offset_minute]"),
    )
    .with_context(|| format!("{text} is not an offset from UTC, such as -03:00"))
}

/// The offset this machine is in now, which `init` writes when it is given
/// none.
///
/// # Errors
///
/// Fails when the system does not report an offset.
pub(crate) fn machine_offset() -> Result<UtcOffset> {
    UtcOffset::current_local_offset()
        .context("read this machine's UTC offset; pass --timezone, such as -03:00")
}

/// An offset written the way `style.timezone` holds it.
///
/// # Errors
///
/// Fails when the offset does not format, which a valid offset always does.
pub(crate) fn offset_text(offset: UtcOffset) -> Result<String> {
    offset
        .format(format_description!(
            "[offset_hour sign:mandatory]:[offset_minute]"
        ))
        .context("format a UTC offset")
}

/// The moment now, in `zone`.
#[must_use]
pub(crate) fn now(zone: UtcOffset) -> OffsetDateTime {
    OffsetDateTime::now_utc().to_offset(zone)
}

/// `completed` as a stamp is written: to the second, with no offset.
///
/// # Errors
///
/// Fails when the moment does not format.
pub(crate) fn completed(moment: OffsetDateTime) -> Result<String> {
    moment
        .format(format_description!(
            "[year]-[month]-[day]T[hour]:[minute]:[second]"
        ))
        .context("format the moment this row left the queue")
}

/// Each note opened with the minute it was taken, `2026-12-06 15:20, text`.
///
/// A note that already opens with a full minute keeps it, so a reading taken
/// earlier records when it was taken; a zone word after that minute, such as
/// `2026-12-06 15:20 BRT`, stays as written. A note that opens with a date
/// in any other way, such as a day alone or `2026-12-06T15:20`, is refused:
/// a day alone is the stamp this rule replaces.
///
/// # Errors
///
/// Fails on an empty note, on a note that opens with a date but not with
/// `YYYY-MM-DD HH:MM`, or when the minute does not format.
pub(crate) fn notes(notes: &[String], moment: OffsetDateTime) -> Result<Vec<String>> {
    let minute = moment
        .format(format_description!("[year]-[month]-[day] [hour]:[minute]"))
        .context("format the minute a note was taken")?;
    notes
        .iter()
        .map(|note| {
            ensure!(
                !note.trim().is_empty(),
                "a note is empty: pass its text after -n/--note"
            );
            match opening(note) {
            Opening::Minute => Ok(note.clone()),
            Opening::Day => bail!(
                r#"note {note:?} opens with a date but not with "YYYY-MM-DD HH:MM": leave the date out and qctl writes the minute it was taken, or open it with that full minute, a space between the day and the time"#
            ),
            Opening::Text => Ok(format!("{minute}, {note}")),
            }
        })
        .collect()
}

/// What a note opens with, as far as its stamp goes.
#[derive(Debug, PartialEq, Eq)]
enum Opening {
    /// A minute that exists: `2026-12-06 15:20`, then anything but a digit.
    Minute,
    /// A day that exists, not followed by a space and a minute that exists.
    Day,
    /// Anything else.
    Text,
}

fn opening(note: &str) -> Opening {
    let minute = note.get(..16).is_some_and(|head| {
        PrimitiveDateTime::parse(
            head,
            format_description!("[year]-[month]-[day] [hour]:[minute]"),
        )
        .is_ok()
    }) && note
        .get(16..)
        .is_some_and(|rest| !rest.starts_with(|next: char| next.is_ascii_digit()));
    if minute {
        return Opening::Minute;
    }
    let day = note
        .get(..10)
        .is_some_and(|head| Date::parse(head, format_description!("[year]-[month]-[day]")).is_ok());
    if day { Opening::Day } else { Opening::Text }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use time::macros::{datetime, offset};

    use super::{Opening, completed, notes, opening};

    /// 18:20 UTC is 15:20 three hours west, and the stamp is the zone's.
    #[test]
    fn a_note_is_stamped_in_the_ledgers_zone() {
        let moment = datetime!(2026-12-06 18:20:41 UTC).to_offset(offset!(-03:00));
        let written = notes(&["The dream job failed.".to_owned()], moment).unwrap();
        assert_eq!(written, ["2026-12-06 15:20, The dream job failed."]);
    }

    #[test]
    fn completed_is_written_in_the_same_zone() {
        let moment = datetime!(2026-12-06 01:05:09 UTC).to_offset(offset!(+05:30));
        assert_eq!(completed(moment).unwrap(), "2026-12-06T06:35:09");
    }

    #[test]
    fn a_note_with_its_own_minute_keeps_it() {
        let moment = datetime!(2026-12-06 18:20 UTC);
        let kept = [
            "2026-11-30 09:05, measured before the upgrade",
            "2026-11-30 09:05 BRT, measured before the upgrade",
            "2026-11-30 09:05",
        ]
        .map(str::to_owned);
        assert_eq!(notes(&kept, moment).unwrap(), kept);
    }

    #[test]
    fn a_note_that_opens_with_a_day_alone_is_refused() {
        let moment = datetime!(2026-12-06 18:20 UTC);
        let error = notes(&["2026-12-06, the dream job failed".to_owned()], moment).unwrap_err();
        assert!(error.to_string().contains("YYYY-MM-DD HH:MM"), "{error}");
    }

    #[rstest]
    #[case::empty("")]
    #[case::whitespace("   ")]
    fn an_empty_note_is_refused_before_it_is_stamped(#[case] empty: &str) {
        let moment = datetime!(2026-12-06 18:20 UTC);
        let error = notes(&[empty.to_owned()], moment).unwrap_err();
        assert!(error.to_string().contains("a note is empty"), "{error}");
    }

    #[test]
    fn only_a_real_date_counts_as_one() {
        assert_eq!(opening("2026-12-06 15:20, text"), Opening::Minute);
        assert_eq!(opening("2026-12-06 15:205 is not a minute"), Opening::Day);
        assert_eq!(opening("2026-12-06 25:00, no such hour"), Opening::Day);
        assert_eq!(opening("2026-12-06: a day"), Opening::Day);
        assert_eq!(opening("2026-12-06T15:20, as completed"), Opening::Day);
        assert_eq!(opening("2026-02-31 is no day"), Opening::Text);
        assert_eq!(opening("Version 2026.12 shipped"), Opening::Text);
        assert_eq!(opening("short"), Opening::Text);
    }
}
