//! Each report as a ctl-core document, which ctl-core renders as pretty text.
//! `--format json` serializes the report itself. Nothing here prints.

use ctl_core::{Column, Document, Outcome, Present, Table, doc};

use crate::{
    report::{HookOutcome, Report, Task},
    schema::Ledger,
};

impl Present for Report {
    fn present(&self) -> Document {
        match self {
            Self::Status { path, ledger } => status(path, ledger),
            Self::Check { path, problems } => check(path, problems),
            Self::Show { task, path: _ } => show(task),
            Self::Initialized { path, prefix: _ } | Self::SchemaWritten { path } => wrote(path),
            Self::Added {
                id,
                path: _,
                destination: _,
            } => doc! { p { id(id) } },
            Self::Started { id, path: _ } => doc! { p { success("active") "  " id(id) } },
            Self::Archived { id, path: _ } => doc! { p { success("archived") "  " id(id) } },
            Self::Parked { id, path: _ } => doc! { p { success("parked") "  " id(id) } },
            Self::Edited { id, path: _ } => doc! { p { success("edited") "  " id(id) } },
            Self::Promoted { id, path: _ } => doc! { p { success("queued") "  " id(id) } },
            Self::ClosedFromGit {
                path,
                archived,
                refused,
                retry_push,
            } => closed_from_git(
                path,
                archived,
                refused,
                if *retry_push { PushAction::Retry } else { PushAction::Done },
            ),
            Self::ClosedFromOpenspec {
                path,
                archived,
                repointed,
                left,
            } => closed_from_openspec(path, archived, repointed, left),
            Self::Formatted {
                path,
                changed,
                check,
                differences,
            } => formatted(
                path,
                match (*changed, *check) {
                    (false, _) => FormatPresentation::Unchanged,
                    (true, false) => FormatPresentation::Written,
                    (true, true) => FormatPresentation::CheckFailed(differences),
                },
            ),
            Self::HookInstalled {
                path,
                outcome,
                snippet,
            } => hook(path, *outcome, snippet.as_deref()),
            Self::Script(script) => script.present(),
        }
    }

    fn outcome(&self) -> Outcome {
        match self {
            Self::Check { problems, path: _ } if !problems.is_empty() => Outcome::Error,
            Self::ClosedFromGit {
                retry_push: true,
                path: _,
                archived: _,
                refused: _,
            }
            | Self::Formatted {
                changed: true,
                check: true,
                path: _,
                differences: _,
            }
            | Self::HookInstalled {
                outcome: HookOutcome::NeedsConfiguration | HookOutcome::ForceNotApplicable,
                path: _,
                snippet: _,
            } => Outcome::Error,
            Self::Status { path: _, ledger: _ }
            | Self::Check {
                path: _,
                problems: _,
            }
            | Self::Show { path: _, task: _ }
            | Self::Initialized { path: _, prefix: _ }
            | Self::Added {
                path: _,
                id: _,
                destination: _,
            }
            | Self::Started { path: _, id: _ }
            | Self::Archived { path: _, id: _ }
            | Self::Parked { path: _, id: _ }
            | Self::Edited { path: _, id: _ }
            | Self::Promoted { path: _, id: _ }
            | Self::ClosedFromGit {
                path: _,
                archived: _,
                refused: _,
                retry_push: _,
            }
            | Self::ClosedFromOpenspec {
                path: _,
                archived: _,
                repointed: _,
                left: _,
            }
            | Self::Formatted {
                path: _,
                changed: _,
                check: _,
                differences: _,
            }
            | Self::HookInstalled {
                path: _,
                outcome: _,
                snippet: _,
            }
            | Self::SchemaWritten { path: _ }
            | Self::Script(_) => Outcome::Success,
        }
    }
}

fn status(path: &str, ledger: &Ledger) -> Document {
    let active = ledger.active.as_deref().unwrap_or("none");
    let mut queue = Table::new([
        Column::text("priority"),
        Column::id("id"),
        Column::text("title"),
    ])
    .stacked_below(80, 2);
    for (index, task) in ledger.queue.iter().enumerate() {
        let priority = if ledger.active.as_deref() == Some(task.id.as_str()) {
            format!("{}*", index + 1)
        } else {
            (index + 1).to_string()
        };
        queue = queue.row([priority.as_str(), task.id.as_str(), task.title.as_str()]);
    }
    let horizon = (!ledger.horizon.is_empty()).then(|| {
        let mut table = Table::new([
            Column::id("id"),
            Column::text("reason"),
            Column::text("title"),
        ])
        .stacked_below(80, 2);
        for task in &ledger.horizon {
            table = table.row([task.id.as_str(), task.reason.as_str(), task.title.as_str()]);
        }
        table
    });

    doc! {
        fields {
            "ledger" => path,
            "active" => { id(active) },
        }
        section("queue") {
            @if (queue.is_empty()) {
                p { muted("empty") }
            } else {
                (queue)
            }
        }
        @if let Some(horizon) = horizon {
            section("horizon") {
                (horizon)
            }
        }
    }
}

fn check(path: &str, problems: &[String]) -> Document {
    if problems.is_empty() {
        return doc! {
            notice(success) { success("ok") "  " code(path) }
        };
    }

    let count = problems.len();
    doc! {
        section("problems") {
            table {
                head { "problem" }
                @for problem in problems {
                    row { problem.as_str() }
                }
            }
        }
        notice(error) { #(count) " problem(s) in " #(path) }
    }
}

fn show(task: &Task) -> Document {
    match task {
        Task::Queued { task } => doc! {
            h { id(&task.id) "  " (task.title.as_str()) }
            fields {
                "scope" => task.scope.as_str(),
                "outcome" => task.outcome.as_str(),
                @if let Some(patch) = &task.patch {
                    "patch" => patch.as_str(),
                }
            }
        },
        Task::Archived { task } => {
            let completed = task.completed.replacen('T', " ", 1);
            let notes = (!task.notes.is_empty()).then(|| task.notes.join(" · "));
            doc! {
                h { id(&task.id) "  " (task.title.as_str()) muted { "  (archived " #(completed) ")" } }
                @if let Some(notes) = notes {
                    fields {
                        "notes" => notes,
                    }
                }
            }
        }
        Task::Horizon { task } => doc! {
            h { id(&task.id) "  " (task.title.as_str()) muted { "  (horizon " #(task.reason) ")" } }
            fields {
                "scope" => task.scope.as_str(),
                "outcome" => task.outcome.as_str(),
                "open" => task.open.as_str(),
            }
        },
    }
}

fn wrote(path: &str) -> Document {
    doc! { p { success("wrote") " " code(path) } }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum PushAction {
    Done,
    Retry,
}

fn closed_from_git(
    path: &str,
    archived: &[String],
    refused: &[String],
    push_action: PushAction,
) -> Document {
    if archived.is_empty() && refused.is_empty() {
        return Document::new();
    }
    doc! {
        fields {
            "ledger" => path,
        }
        @if (!archived.is_empty()) {
            table {
                head { id("archived") }
                @for entry in archived {
                    row { entry.as_str() }
                }
            }
        }
        @for entry in refused {
            notice(warning) {
                id(entry) " stays queued: its OpenSpec change is still open; see qctl check"
            }
        }
        @if (push_action == PushAction::Retry) {
            notice(error) {
                "commit the updated ledger and push again; the hook does not amend"
            }
        }
    }
}

fn closed_from_openspec(
    path: &str,
    archived: &[String],
    repointed: &[String],
    left: &[String],
) -> Document {
    if archived.is_empty() && repointed.is_empty() && left.is_empty() {
        return Document::new();
    }
    doc! {
        fields {
            "ledger" => path,
        }
        table {
            head { id("id"), "result" }
            @for entry in archived {
                row { entry.as_str(), "archived, plan repointed" }
            }
            @for entry in repointed {
                row { entry.as_str(), "plan repointed" }
            }
            @for entry in left {
                row { entry.as_str(), "left for the operator" }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum FormatPresentation<'a> {
    Unchanged,
    Written,
    CheckFailed(&'a [String]),
}

fn formatted(path: &str, outcome: FormatPresentation<'_>) -> Document {
    match outcome {
        FormatPresentation::Unchanged => doc! {
            notice(success) { success("ok") "  " code(path) }
        },
        FormatPresentation::Written => wrote(path),
        FormatPresentation::CheckFailed(differences) => doc! {
            table {
                head { "difference" }
                @for difference in differences {
                    row { difference.as_str() }
                }
            }
            notice(error) { #(path) " is not in its declared style" }
        },
    }
}

fn hook(path: &str, outcome: HookOutcome, snippet: Option<&str>) -> Document {
    match outcome {
        HookOutcome::AlreadyConfigured => doc! {
            p { success("lefthook already runs close-from-git") " (" code(path) ")" }
        },
        HookOutcome::Installed => wrote(path),
        HookOutcome::NeedsConfiguration | HookOutcome::ForceNotApplicable => doc! {
            @if let Some(snippet) = snippet {
                verbatim { snippet }
            }
            @if (outcome == HookOutcome::ForceNotApplicable) {
                notice(error) {
                    "--force does not apply when " #(path) " exists; qctl does not edit Lefthook config; hook not installed"
                }
            } else {
                notice(error) {
                    "add the command under pre-push.commands in " #(path) "; qctl does not edit Lefthook config; hook not installed"
                }
            }
        },
    }
}

#[cfg(test)]
mod tests;
