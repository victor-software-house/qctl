//! Each report as a ctl-core document, which ctl-core renders as pretty text.
//! `--format json` serializes the report itself. Nothing here prints.

use ctl_core::{
    Column, Document, Fields, Notice, NoticeLevel, Outcome, Present, Section, Table, Text,
};

use crate::report::{HookOutcome, Report, Task};
use crate::schema::Ledger;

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
            } => Document::new().paragraph(Text::new().id(id)),
            Self::Started { id, path: _ } => {
                Document::new().paragraph(Text::new().success("active").text("  ").id(id))
            }
            Self::Archived { id, path: _ } => {
                Document::new().paragraph(Text::new().success("archived").text("  ").id(id))
            }
            Self::Parked { id, path: _ } => {
                Document::new().paragraph(Text::new().success("parked").text("  ").id(id))
            }
            Self::Edited { id, path: _ } => {
                Document::new().paragraph(Text::new().success("edited").text("  ").id(id))
            }
            Self::Promoted { id, path: _ } => {
                Document::new().paragraph(Text::new().success("queued").text("  ").id(id))
            }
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
    let mut document = Document::new().fields(
        Fields::new()
            .row("ledger", path)
            .row("active", Text::new().id(active)),
    );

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
    let queue_body = if queue.is_empty() {
        Document::new().paragraph(Text::new().muted("empty"))
    } else {
        Document::new().table(queue)
    };
    document = document.section(Section::new("queue", queue_body));

    if !ledger.horizon.is_empty() {
        let mut horizon = Table::new([
            Column::id("id"),
            Column::text("reason"),
            Column::text("title"),
        ])
        .stacked_below(80, 2);
        for task in &ledger.horizon {
            let reason = task.reason.to_string();
            horizon = horizon.row([task.id.as_str(), reason.as_str(), task.title.as_str()]);
        }
        document = document.section(Section::new("horizon", Document::new().table(horizon)));
    }
    document
}

fn check(path: &str, problems: &[String]) -> Document {
    if problems.is_empty() {
        return Document::new().notice(Notice::new(
            NoticeLevel::Success,
            Text::new().success("ok").text("  ").code(path),
        ));
    }

    let mut table = Table::new(["problem"]);
    for problem in problems {
        table = table.row([problem.as_str()]);
    }
    Document::new()
        .section(Section::new("problems", Document::new().table(table)))
        .notice(Notice::new(
            NoticeLevel::Error,
            format!("{} problem(s) in {path}", problems.len()),
        ))
}

fn show(task: &Task) -> Document {
    match task {
        Task::Queued { task } => {
            let mut fields = Fields::new()
                .row("scope", task.scope.as_str())
                .row("outcome", task.outcome.as_str());
            if let Some(patch) = &task.patch {
                fields = fields.row("patch", patch.as_str());
            }
            Document::new()
                .heading(Text::new().id(&task.id).text("  ").text(&task.title))
                .fields(fields)
        }
        Task::Archived { task } => {
            let completed = task.completed.replacen('T', " ", 1);
            let mut document = Document::new().heading(
                Text::new()
                    .id(&task.id)
                    .text("  ")
                    .text(&task.title)
                    .muted(format!("  (archived {completed})")),
            );
            if !task.notes.is_empty() {
                document = document.fields(Fields::new().row("notes", task.notes.join(" · ")));
            }
            document
        }
        Task::Horizon { task } => Document::new()
            .heading(
                Text::new()
                    .id(&task.id)
                    .text("  ")
                    .text(&task.title)
                    .muted(format!("  (horizon {})", task.reason)),
            )
            .fields(
                Fields::new()
                    .row("scope", task.scope.as_str())
                    .row("outcome", task.outcome.as_str())
                    .row("open", task.open.as_str()),
            ),
    }
}

fn wrote(path: &str) -> Document {
    Document::new().paragraph(Text::new().success("wrote").text(" ").code(path))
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
    let mut document = Document::new().fields(Fields::new().row("ledger", path));
    if !archived.is_empty() {
        let mut table = Table::new([Column::id("archived")]);
        for id in archived {
            table = table.row([id.as_str()]);
        }
        document = document.table(table);
    }
    for id in refused {
        document = document.notice(Notice::new(
            NoticeLevel::Warning,
            Text::new()
                .id(id)
                .text(" stays queued: its OpenSpec change is still open; see qctl check"),
        ));
    }
    if push_action == PushAction::Retry {
        document = document.notice(Notice::new(
            NoticeLevel::Error,
            "commit the updated ledger and push again; the hook does not amend",
        ));
    }
    document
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
    let mut table = Table::new([Column::id("id"), Column::text("result")]);
    for id in archived {
        table = table.row([id.as_str(), "archived, plan repointed"]);
    }
    for id in repointed {
        table = table.row([id.as_str(), "plan repointed"]);
    }
    for id in left {
        table = table.row([id.as_str(), "left for the operator"]);
    }
    Document::new()
        .fields(Fields::new().row("ledger", path))
        .table(table)
}

#[derive(Clone, Copy)]
enum FormatPresentation<'a> {
    Unchanged,
    Written,
    CheckFailed(&'a [String]),
}

fn formatted(path: &str, outcome: FormatPresentation<'_>) -> Document {
    match outcome {
        FormatPresentation::Unchanged => Document::new().notice(Notice::new(
            NoticeLevel::Success,
            Text::new().success("ok").text("  ").code(path),
        )),
        FormatPresentation::Written => wrote(path),
        FormatPresentation::CheckFailed(differences) => {
            let mut table = Table::new(["difference"]);
            for difference in differences {
                table = table.row([difference.as_str()]);
            }
            Document::new().table(table).notice(Notice::new(
                NoticeLevel::Error,
                format!("{path} is not in its declared style"),
            ))
        }
    }
}

fn hook(path: &str, outcome: HookOutcome, snippet: Option<&str>) -> Document {
    match outcome {
        HookOutcome::AlreadyConfigured => Document::new().paragraph(
            Text::new()
                .success("lefthook already runs close-from-git")
                .text(" (")
                .code(path)
                .text(")"),
        ),
        HookOutcome::Installed => wrote(path),
        HookOutcome::NeedsConfiguration | HookOutcome::ForceNotApplicable => {
            let mut document = Document::new();
            if let Some(snippet) = snippet {
                document = document.verbatim(snippet);
            }
            let message = if outcome == HookOutcome::ForceNotApplicable {
                format!(
                    "--force does not apply when {path} exists; qctl does not edit Lefthook config; hook not installed"
                )
            } else {
                format!(
                    "add the command under pre-push.commands in {path}; qctl does not edit Lefthook config; hook not installed"
                )
            };
            document.notice(Notice::new(NoticeLevel::Error, message))
        }
    }
}
