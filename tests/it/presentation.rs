//! Presentation coverage for report variants rendered through `ctl_core::doc!`.

use ctl_core::{Block, Outcome, Present};
use indoc::indoc;
use qctl::{
    report::{HookOutcome, Report, Task},
    schema::{ArchivedTask, HorizonTask, QueuedTask, Reason},
};
use rstest::rstest;

#[test]
fn show_presents_queued_archived_and_horizon_rows() {
    let queued = Report::Show {
        path: "tasks.yaml".into(),
        task: Task::Queued {
            task: QueuedTask {
                id: "DEMO-001".into(),
                title: "Queued task".into(),
                scope: "demo".into(),
                outcome: "Done".into(),
                blocked_by: Vec::new(),
                acceptance: vec!["passes".into()],
                patch: Some("add-feature".into()),
                plan: None,
                links: Vec::new(),
                notes: Vec::new(),
            },
        },
    };
    assert_eq!(queued.outcome(), Outcome::Success);
    assert_eq!(queued.present().blocks().len(), 2);

    let archived = Report::Show {
        path: "tasks.yaml".into(),
        task: Task::Archived {
            task: ArchivedTask {
                id: "DEMO-002".into(),
                title: "Archived task".into(),
                scope: "demo".into(),
                completed: "2026-12-29T00:00:00".into(),
                outcome: "Shipped".into(),
                evidence: vec!["pr".into()],
                disposition: None,
                patch: None,
                plan: None,
                keep_change_open: None,
                links: Vec::new(),
                notes: vec!["first note".into(), "second note".into()],
            },
        },
    };
    assert_eq!(archived.outcome(), Outcome::Success);
    assert_eq!(archived.present().blocks().len(), 2);

    let horizon = Report::Show {
        path: "tasks.yaml".into(),
        task: Task::Horizon {
            task: HorizonTask {
                id: "DEMO-003".into(),
                title: "Horizon task".into(),
                scope: "demo".into(),
                outcome: "Decided".into(),
                reason: Reason::Research,
                open: "Waiting on benchmark".into(),
                patch: None,
                plan: None,
                links: Vec::new(),
                notes: Vec::new(),
            },
        },
    };
    assert_eq!(horizon.outcome(), Outcome::Success);
    assert_eq!(horizon.present().blocks().len(), 2);
}

#[test]
fn empty_close_reports_produce_empty_documents() {
    let from_git = Report::ClosedFromGit {
        path: "tasks.yaml".into(),
        archived: Vec::new(),
        refused: Vec::new(),
        retry_push: false,
    };
    assert_eq!(from_git.present().blocks(), []);

    let from_openspec = Report::ClosedFromOpenspec {
        path: "tasks.yaml".into(),
        archived: Vec::new(),
        repointed: Vec::new(),
        left: Vec::new(),
    };
    assert_eq!(from_openspec.present().blocks(), []);
}

#[rstest]
#[case::already_configured(HookOutcome::AlreadyConfigured, None, Outcome::Success, 1)]
#[case::installed(HookOutcome::Installed, None, Outcome::Success, 1)]
#[case::needs_configuration(
    HookOutcome::NeedsConfiguration,
    Some(indoc! {"
        pre-push:
          commands:
    "}),
    Outcome::Error,
    2
)]
#[case::force_not_applicable(
    HookOutcome::ForceNotApplicable,
    Some(indoc! {"
        pre-push:
          commands:
    "}),
    Outcome::Error,
    2
)]
fn hook_presentation_matches_outcome_and_block_count(
    #[case] hook_outcome: HookOutcome,
    #[case] snippet: Option<&str>,
    #[case] expected_outcome: Outcome,
    #[case] expected_blocks: usize,
) {
    let report = Report::HookInstalled {
        path: "lefthook.yml".into(),
        outcome: hook_outcome,
        snippet: snippet.map(str::to_owned),
    };
    assert_eq!(report.outcome(), expected_outcome);
    assert_eq!(report.present().blocks().len(), expected_blocks);
}

#[test]
fn formatted_presentation_covers_unchanged_and_check_failed() {
    let unchanged = Report::Formatted {
        path: "tasks.yaml".into(),
        changed: false,
        check: true,
        differences: Vec::new(),
    };
    assert_eq!(unchanged.outcome(), Outcome::Success);
    assert!(matches!(unchanged.present().blocks(), [Block::Notice(_)]));

    let failed = Report::Formatted {
        path: "tasks.yaml".into(),
        changed: true,
        check: true,
        differences: vec!["line 1 differs".into()],
    };
    assert_eq!(failed.outcome(), Outcome::Error);
    assert!(matches!(
        failed.present().blocks(),
        [Block::Table(_), Block::Notice(_)]
    ));
}
