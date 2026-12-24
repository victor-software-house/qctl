//! Surgical edits to one existing queue, horizon, or archive row.

mod fields;
mod lists;
mod policy;
mod position;

use std::path::Path;

use anyhow::{Context as _, Result, bail, ensure};
use fields::ListEdit;
use lists::Removals;
use policy::RowSection;

use crate::cli::{EditArgs, RemoveField};
use crate::document::Change;
use crate::ledger::{Ledger, load, resolve_path};
use crate::mutate::{self, stamp};
use crate::report::Report;
use crate::schema::Style;

/// `qctl edit`: rewrite named fields, list items, or the queue position of
/// one row.
///
/// # Errors
///
/// Fails when no field or position is asked for, when the ledger does not
/// [`load`], when no list holds the id, or when that list does not take a
/// requested field. It also fails on a field both set and unset, an empty
/// value, a duplicate list item, or a removal or reorder that names an item
/// the row lacks. A queued row may not lose its last acceptance, an archived
/// row its last evidence, or the active row its place at the front. Last,
/// `--plan` must name a file next to the ledger, the position must keep every
/// dependency pointing backward, and the file must write, which needs the
/// ledger's `style.timezone`. A note that opens with a date and no time is
/// refused.
pub fn run(args: &EditArgs) -> Result<Report> {
    let requested = policy::requested(args);
    ensure!(!requested.is_empty(), "edit needs a field or a position");
    let path = resolve_path(&args.ledger);
    let ledger = load(&path)?;
    mutate::one_line_notes(&ledger.style, &args.note)?;
    let located = locate(&ledger, &args.id)?;
    policy::validate(&requested, located.section)?;
    let added_notes = if args.note.is_empty() {
        Vec::new()
    } else {
        stamp::notes(&args.note, stamp::now(stamp::zone(&path, &ledger)?))?
    };
    let row = RowLists::new(&ledger, located)?;
    let removals = Removals::new(args);

    let notes = lists::apply(
        row.notes,
        &added_notes,
        removals.for_field(RemoveField::Note),
        args.reorder_notes.as_deref(),
    )?;
    let links = lists::apply(
        row.links,
        &args.links,
        removals.for_field(RemoveField::Link),
        None,
    )?;
    let mut changed_lists = vec![
        ListEdit::new("notes", row.notes, notes),
        ListEdit::new("links", row.links, links),
    ];

    let mut edited_blockers = None;
    if let Some(current) = row.acceptance {
        let acceptance = lists::apply(
            current,
            &args.acceptance,
            removals.for_field(RemoveField::Acceptance),
            None,
        )?;
        ensure!(!acceptance.is_empty(), "queued rows need acceptance");
        changed_lists.push(ListEdit::new("acceptance", current, acceptance));
    }
    if let Some(current) = row.blocked_by {
        let blocked_by = lists::apply(
            current,
            &args.blocked_by,
            removals.for_field(RemoveField::BlockedBy),
            None,
        )?;
        changed_lists.push(ListEdit::new("blocked_by", current, blocked_by.clone()));
        edited_blockers = Some(blocked_by);
    }
    if let Some(current) = row.evidence {
        let evidence = lists::apply(
            current,
            &args.evidence,
            removals.for_field(RemoveField::Evidence),
            None,
        )?;
        ensure!(!evidence.is_empty(), "archived rows need evidence");
        changed_lists.push(ListEdit::new("evidence", current, evidence));
    }

    let changes = fields::changes(args, &path, &changed_lists)?;
    let destination = if located.section == RowSection::Queue {
        position::destination(&ledger, args, edited_blockers.as_deref())?
    } else {
        located.index
    };
    rewrite_row(
        &path,
        &ledger.style,
        located.section.name(),
        &args.id,
        destination,
        &changes,
    )?;
    Ok(Report::Edited {
        path: path.display().to_string(),
        id: args.id.clone(),
    })
}

#[derive(Clone, Copy)]
struct Located {
    section: RowSection,
    index: usize,
}

fn locate(ledger: &Ledger, id: &str) -> Result<Located> {
    if let Some(index) = ledger.queue.iter().position(|task| task.id == id) {
        return Ok(Located {
            section: RowSection::Queue,
            index,
        });
    }
    if let Some(index) = ledger.horizon.iter().position(|task| task.id == id) {
        return Ok(Located {
            section: RowSection::Horizon,
            index,
        });
    }
    if let Some(index) = ledger.archive.iter().position(|task| task.id == id) {
        return Ok(Located {
            section: RowSection::Archive,
            index,
        });
    }
    bail!("{id} is not in the ledger")
}

struct RowLists<'a> {
    notes: &'a [String],
    links: &'a [String],
    acceptance: Option<&'a [String]>,
    blocked_by: Option<&'a [String]>,
    evidence: Option<&'a [String]>,
}

impl<'a> RowLists<'a> {
    fn new(ledger: &'a Ledger, located: Located) -> Result<Self> {
        match located.section {
            RowSection::Queue => {
                let row = ledger
                    .queue
                    .get(located.index)
                    .with_context(|| format!("missing queue row at index {}", located.index))?;
                Ok(Self {
                    notes: &row.notes,
                    links: &row.links,
                    acceptance: Some(&row.acceptance),
                    blocked_by: Some(&row.blocked_by),
                    evidence: None,
                })
            }
            RowSection::Horizon => {
                let row = ledger
                    .horizon
                    .get(located.index)
                    .with_context(|| format!("missing horizon row at index {}", located.index))?;
                Ok(Self {
                    notes: &row.notes,
                    links: &row.links,
                    acceptance: None,
                    blocked_by: None,
                    evidence: None,
                })
            }
            RowSection::Archive => {
                let row = ledger
                    .archive
                    .get(located.index)
                    .with_context(|| format!("missing archive row at index {}", located.index))?;
                Ok(Self {
                    notes: &row.notes,
                    links: &row.links,
                    acceptance: None,
                    blocked_by: None,
                    evidence: Some(&row.evidence),
                })
            }
        }
    }
}

fn rewrite_row(
    path: &Path,
    style: &Style,
    section: &str,
    id: &str,
    destination: usize,
    changes: &[Change],
) -> Result<()> {
    let mut document = mutate::read(path, style)?;
    let current = document.position_of(section, id)?;
    if changes.is_empty() && current == destination {
        return Ok(());
    }
    document.move_row(section, id, destination)?;
    document.revise(section, destination, changes)?;
    mutate::write(path, document)
}
