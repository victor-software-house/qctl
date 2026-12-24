use anyhow::{Result, bail};

use crate::cli::{EditArgs, RemoveField, UnsetField};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum RowSection {
    Queue,
    Horizon,
    Archive,
}

impl RowSection {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Queue => "queue",
            Self::Horizon => "horizon",
            Self::Archive => "archive",
        }
    }

    fn allowed(self) -> &'static [Field] {
        match self {
            Self::Queue => &[
                Field::Title,
                Field::Scope,
                Field::Outcome,
                Field::Patch,
                Field::Plan,
                Field::Acceptance,
                Field::Note,
                Field::Link,
                Field::BlockedBy,
                Field::Position,
            ],
            Self::Horizon => &[
                Field::Title,
                Field::Scope,
                Field::Outcome,
                Field::Reason,
                Field::Open,
                Field::Patch,
                Field::Plan,
                Field::Note,
                Field::Link,
            ],
            Self::Archive => &[Field::Plan, Field::Note, Field::Link, Field::Evidence],
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Field {
    Title,
    Scope,
    Outcome,
    Reason,
    Open,
    Patch,
    Plan,
    Acceptance,
    Note,
    Link,
    BlockedBy,
    Evidence,
    Position,
}

impl Field {
    fn option(self) -> &'static str {
        match self {
            Self::Title => "--title",
            Self::Scope => "--scope",
            Self::Outcome => "--outcome",
            Self::Reason => "--reason",
            Self::Open => "--open",
            Self::Patch => "--patch/--unset patch",
            Self::Plan => "--plan/--unset plan",
            Self::Acceptance => "--acceptance/--remove acceptance:…",
            Self::Note => "--note/--remove note:…/--reorder-notes",
            Self::Link => "--link/--remove link:…",
            Self::BlockedBy => "--blocked-by/--remove blocked-by:…",
            Self::Evidence => "--evidence/--remove evidence:…",
            Self::Position => "--position",
        }
    }
}

pub(super) fn validate(requested: &[Field], section: RowSection) -> Result<()> {
    let invalid = requested
        .iter()
        .find(|field| !section.allowed().contains(field));
    let Some(invalid) = invalid else {
        return Ok(());
    };
    if section == RowSection::Archive {
        bail!("archive rows accept only plan, note, evidence, and link ops");
    }
    bail!("{} rows do not accept {}", section.name(), invalid.option())
}

pub(super) fn requested(args: &EditArgs) -> Vec<Field> {
    let scalar_fields = [
        (args.title.is_some(), Field::Title),
        (args.scope.is_some(), Field::Scope),
        (args.outcome.is_some(), Field::Outcome),
        (args.reason.is_some(), Field::Reason),
        (args.open.is_some(), Field::Open),
        (args.patch.is_some(), Field::Patch),
        (args.plan.is_some(), Field::Plan),
    ]
    .into_iter()
    .filter_map(|(present, field)| present.then_some(field));

    let unset_fields = args.unset.iter().map(|unset| match unset {
        UnsetField::Patch => Field::Patch,
        UnsetField::Plan => Field::Plan,
    });

    let list_fields = [
        (!args.acceptance.is_empty(), Field::Acceptance),
        (!args.note.is_empty(), Field::Note),
        (!args.links.is_empty(), Field::Link),
        (!args.blocked_by.is_empty(), Field::BlockedBy),
        (!args.evidence.is_empty(), Field::Evidence),
    ]
    .into_iter()
    .filter_map(|(present, field)| present.then_some(field));

    let remove_fields = args.remove.iter().map(|removal| match removal.field {
        RemoveField::Note => Field::Note,
        RemoveField::Acceptance => Field::Acceptance,
        RemoveField::Link => Field::Link,
        RemoveField::BlockedBy => Field::BlockedBy,
        RemoveField::Evidence => Field::Evidence,
    });

    let trailing_fields = [
        (args.reorder_notes.is_some(), Field::Note),
        (args.position.is_some(), Field::Position),
    ]
    .into_iter()
    .filter_map(|(present, field)| present.then_some(field));

    scalar_fields
        .chain(unset_fields)
        .chain(list_fields)
        .chain(remove_fields)
        .chain(trailing_fields)
        .collect()
}
