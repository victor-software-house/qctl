//! `qctl check`: the schema, the graph rules, git trailers, and, beside an
//! `openspec/` folder, whether rows and `openspec` changes agree, reported in
//! one pass.

use std::collections::HashSet;
use std::env;
use std::path::Path;

use anyhow::Result;
use ctl_core::input::Input;

use crate::cli::CheckArgs;
use crate::ledger::{
    Ledger, graph_errors, load_value, resolve_path, schema_value, schema_version,
    stale_schema_message, upgradable,
};
use crate::openspec::{self, Layout};
use crate::report::Report;
use crate::trailers;

/// `qctl check`: hold a ledger to the schema, the graph rules, and the git
/// trailers, and report every problem in one pass.
///
/// # Errors
///
/// Fails only when nothing can be checked: the file cannot be read or is not
/// YAML, or the embedded schema does not compile. Every other problem is a
/// line in the report's `problems`.
pub fn run(args: &CheckArgs) -> Result<Report> {
    let path = resolve_path(&args.ledger);
    let schema = schema_value()?;
    let input = Input::read(&path)?;
    let instance = load_value(&input)?;
    if schema_version(&input).is_some_and(upgradable)
        && let Some(message) = stale_schema_message(&input)
    {
        return Ok(Report::Check {
            path: path.display().to_string(),
            problems: vec![message],
        });
    }
    // `format` is an annotation by default, which would let `completed: last
    // Tuesday` through the one keyword that describes it.
    let validator = jsonschema::options()
        .should_validate_formats(true)
        .build(&schema)?;
    let placed = yamled::Document::parse(input.text()).ok();
    let mut errors: Vec<String> = validator
        .iter_errors(&instance)
        .map(|error| {
            let pointer = error.instance_path().to_string();
            let at = placed.as_ref().and_then(|document| {
                document.locate_nearest(&yamled::Path::from_pointer(&pointer).ok()?)
            });
            at.map_or_else(
                || format!("{}: {pointer}: {error}", input.name()),
                |at| {
                    format!(
                        "{}:{}:{}: {pointer}: {error}",
                        input.name(),
                        at.line,
                        at.column
                    )
                },
            )
        })
        .collect();

    // A wrong value must not hide a wrong graph, so the rows are read without
    // being judged and every rule reports in the same pass. The values are the
    // schema's business here — garde states the same rules for the verbs, and
    // repeating it would print each defect twice.
    match input.parse::<Ledger>() {
        Ok(ledger) => {
            let layout = Layout::read(&path)?;
            errors.extend(graph_errors(&ledger, &path, layout.as_ref()));
            if let Some(layout) = &layout {
                errors.extend(openspec::problems(&ledger, layout));
            }
            if !args.no_git {
                errors.extend(trailer_errors(&ledger, &path, layout.as_ref()));
            }
        }
        Err(error) => errors.push(format!("{error:#}")),
    }

    if errors.is_empty() {
        return Ok(Report::Check {
            path: path.display().to_string(),
            problems: Vec::new(),
        });
    }
    Ok(Report::Check {
        path: path.display().to_string(),
        problems: errors,
    })
}

fn trailer_errors(ledger: &Ledger, path: &Path, layout: Option<&Layout>) -> Vec<String> {
    let cwd = match env::current_dir() {
        Ok(cwd) => cwd,
        Err(error) => return vec![format!("git trailer scan failed: {error}")],
    };
    let ledger_dir = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => cwd.as_path(),
    };
    let skip = "git trailer scan skipped: ledger is not in the current repository; pass --no-git";
    let ledger_root = match trailers::git_root_status(ledger_dir) {
        trailers::GitRoot::Failed(error) => {
            return vec![format!("git trailer scan failed: {error:#}")];
        }
        trailers::GitRoot::Absent => return vec![skip.into()],
        trailers::GitRoot::Root(root) => root,
    };
    let cwd_root = match trailers::git_root_status(&cwd) {
        trailers::GitRoot::Failed(error) => {
            return vec![format!("git trailer scan failed: {error:#}")];
        }
        trailers::GitRoot::Absent => return vec![skip.into()],
        trailers::GitRoot::Root(root) => root,
    };
    let ledger_root = ledger_root.canonicalize().unwrap_or(ledger_root);
    let cwd_root = cwd_root.canonicalize().unwrap_or(cwd_root);
    if ledger_root != cwd_root {
        return vec![skip.into()];
    }
    let closed = match trailers::closed_ids(&ledger_root) {
        Ok(closed) => closed,
        Err(error) => return vec![format!("git trailer scan failed: {error:#}")],
    };
    let queued: HashSet<_> = ledger.queue.iter().map(|task| task.id.as_str()).collect();
    let mut errors = Vec::new();
    let mut seen = HashSet::new();
    for (id, sha) in closed {
        if !queued.contains(id.as_str()) || !seen.insert(id.clone()) {
            continue;
        }
        // `close-from-git` will not archive the last row of an open change, so
        // pointing back at it would leave the row stuck; name the ways out.
        let left_open = layout.and_then(|layout| openspec::left_open(ledger, layout, &id));
        errors.push(left_open.map_or_else(
            || format!("{id} is closed by {sha} but still queued; archive it (Closes/Completes trailer)"),
            |change| {
                format!(
                    "{id} is closed by {sha} but its change {change} is still open; archive the change with openspec archive and run qctl close-from-openspec, or run qctl archive {id} --keep-change-open REASON"
                )
            },
        ));
    }
    errors
}
