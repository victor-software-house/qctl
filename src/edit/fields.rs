use std::path::Path;

use anyhow::{Result, bail, ensure};

use crate::cli::{EditArgs, UnsetField};
use crate::document::Change;
use crate::mutate;

pub(super) struct ListEdit<'a> {
    key: &'static str,
    before: &'a [String],
    after: Vec<String>,
}

impl<'a> ListEdit<'a> {
    pub(super) fn new(key: &'static str, before: &'a [String], after: Vec<String>) -> Self {
        Self { key, before, after }
    }
}

pub(super) fn changes(args: &EditArgs, path: &Path, lists: &[ListEdit<'_>]) -> Result<Vec<Change>> {
    let patch_edit = resolve_optional(
        "patch",
        UnsetField::Patch,
        args.patch.as_deref(),
        &args.unset,
    )?;
    let plan_edit = resolve_optional("plan", UnsetField::Plan, args.plan.as_deref(), &args.unset)?;
    mutate::require_plan(path, args.plan.as_deref())?;

    let mut changes = Vec::new();
    push_scalar(&mut changes, "title", args.title.as_deref())?;
    push_scalar(&mut changes, "scope", args.scope.as_deref())?;
    push_scalar(&mut changes, "outcome", args.outcome.as_deref())?;
    if let Some(reason) = args.reason {
        changes.push(Change::set("reason", reason.to_string()));
    }
    push_scalar(&mut changes, "open", args.open.as_deref())?;
    push_optional(&mut changes, "patch", patch_edit)?;
    push_optional(&mut changes, "plan", plan_edit)?;
    for list in lists {
        push_list(&mut changes, list);
    }
    Ok(changes)
}

#[derive(Clone, Copy)]
enum OptionalEdit<'a> {
    Unset,
    Keep,
    Set(&'a str),
}

fn resolve_optional<'a>(
    key: &str,
    field: UnsetField,
    value: Option<&'a str>,
    unset: &[UnsetField],
) -> Result<OptionalEdit<'a>> {
    match (value, unset.contains(&field)) {
        (Some(_), true) => bail!("use --{key} or --unset {key}, not both"),
        (None, true) => Ok(OptionalEdit::Unset),
        (Some(val), false) => Ok(OptionalEdit::Set(val)),
        (None, false) => Ok(OptionalEdit::Keep),
    }
}

fn push_scalar(changes: &mut Vec<Change>, key: &str, value: Option<&str>) -> Result<()> {
    let Some(value) = value else {
        return Ok(());
    };
    ensure!(!value.is_empty(), "--{key} needs a value");
    changes.push(Change::set(key, value));
    Ok(())
}

fn push_optional(changes: &mut Vec<Change>, key: &str, edit: OptionalEdit<'_>) -> Result<()> {
    match edit {
        OptionalEdit::Unset => {
            changes.push(Change::unset(key));
            Ok(())
        }
        OptionalEdit::Keep => Ok(()),
        OptionalEdit::Set(value) => push_scalar(changes, key, Some(value)),
    }
}

fn push_list(changes: &mut Vec<Change>, list: &ListEdit<'_>) {
    if list.before == list.after.as_slice() {
        return;
    }
    changes.push(Change::List {
        key: list.key.to_owned(),
        before: list.before.to_vec(),
        after: list.after.clone(),
    });
}
