//! Commit trailers that close ids, and the `check` failure they cause while
//! the id is still queued.

use indoc::indoc;
use qctl::cli::{CheckArgs, LedgerArgs};
use qctl::trailers::GitRoot;
use qctl::{check, trailers};

use crate::common::{self, GitRepo, LedgerDir, qctl, qctl_in, stderr};

const EMPTY_CTC: &str = indoc! {"
    schema_version: 6
    prefix: CTC
    active: null
    queue: []
    archive: []
"};

const QUEUED_CTC: &str = indoc! {"
    schema_version: 6
    prefix: CTC
    active: CTC-001
    queue:
      - id: CTC-001
        title: Chassis
        scope: ctl-core
        outcome: Crate exists.
        blocked_by: []
        acceptance:
          - prelude ships
    archive: []
"};

#[test]
fn parse_log_needs_body_trailer() {
    assert_eq!(
        trailers::parse_log(indoc! {"
            abc\0Closes CTC-001 only in subject
        "}),
        Vec::new()
    );
}

#[test]
fn git_root_status_absent_vs_missing_dir() {
    let dir = LedgerDir::empty();
    assert!(matches!(
        trailers::git_root_status(dir.parent()),
        GitRoot::Absent
    ));
    let missing = dir.parent().join("nope");
    assert!(matches!(
        trailers::git_root_status(&missing),
        GitRoot::Failed(_)
    ));
}

/// A repository whose last commit closes `CTC-001`, which its ledger still
/// queues.
fn repo_closing_a_queued_id() -> GitRepo {
    let repo = GitRepo::with_ledger(QUEUED_CTC);
    repo.write_file("note", "x");
    repo.git(&["add", "tasks.yaml", "note"]);
    repo.git(&["commit", "-m", "feat: chassis", "-m", "Closes CTC-001"]);
    repo
}

#[test]
fn check_fails_when_trailer_closes_queued_id() {
    let repo = repo_closing_a_queued_id();
    let path = repo.ledger_path();
    let output = qctl_in(repo.path(), &["check", "-f", path.to_str().expect("utf-8")]);
    assert!(!output.status.success());
    let err = stderr(&output);
    let expected = format!(
        "CTC-001 is closed by {} but still queued; archive it (Closes/Completes trailer)",
        repo.sha()
    );
    assert!(err.contains(&expected), "{err}");
}

/// A git hook exports its repository's `GIT_DIR`. `check` must still read the
/// ledger's own repository.
#[test]
fn check_reads_the_ledger_repo_when_git_dir_points_elsewhere() {
    let other = GitRepo::empty();
    let repo = repo_closing_a_queued_id();
    let path = repo.ledger_path();
    let output = common::binary()
        .current_dir(repo.path())
        .args(["check", "-f", path.to_str().expect("utf-8")])
        .env("COLUMNS", "1000")
        .env("GIT_DIR", other.path().join(".git"))
        .output()
        .expect("spawn qctl");
    assert!(!output.status.success());
    let err = stderr(&output);
    let expected = format!(
        "CTC-001 is closed by {} but still queued; archive it (Closes/Completes trailer)",
        repo.sha()
    );
    assert!(err.contains(&expected), "{err}");
}

#[test]
fn check_ok_with_no_git() {
    let dir = LedgerDir::empty();
    dir.write(EMPTY_CTC);
    let args = CheckArgs {
        ledger: LedgerArgs {
            file: Some(dir.path),
        },
        no_git: true,
    };
    check::run(&args).expect("ok");
}

#[test]
fn check_reports_when_the_ledger_is_outside_the_cwd_repo() {
    let ledger_repo = GitRepo::with_ledger(EMPTY_CTC);
    ledger_repo.git(&["add", "tasks.yaml"]);
    ledger_repo.git(&["commit", "-m", "init"]);

    let cwd_repo = GitRepo::empty();
    let path = ledger_repo.ledger_path();
    let output = qctl_in(
        cwd_repo.path(),
        &["check", "-f", path.to_str().expect("utf-8")],
    );
    assert!(!output.status.success(), "foreign ledger must not pass");
    let err = stderr(&output);
    assert!(
        err.contains(
            "git trailer scan skipped: ledger is not in the current repository; pass --no-git"
        ),
        "{err}"
    );
}

#[test]
fn check_without_no_git_does_not_pass_a_scratch_ledger() {
    let dir = LedgerDir::empty();
    dir.write(EMPTY_CTC);
    let output = qctl(&["check", "-f", dir.path.to_str().expect("utf-8")]);
    assert!(!output.status.success(), "silence is the bug");
    let err = stderr(&output);
    assert!(err.contains("git trailer scan skipped"), "{err}");
}

#[test]
fn check_accepts_an_unborn_head() {
    let repo = GitRepo::unborn(EMPTY_CTC);
    let path = repo.ledger_path();
    let output = qctl_in(repo.path(), &["check", "-f", path.to_str().expect("utf-8")]);
    assert!(output.status.success(), "{}", stderr(&output));
}

#[test]
fn check_reports_when_git_cannot_run() {
    let repo = GitRepo::unborn(EMPTY_CTC);
    let path = repo.ledger_path();
    let empty = LedgerDir::empty();
    let output = common::binary()
        .current_dir(repo.path())
        .args([
            "check",
            "-f",
            path.to_str().expect("utf-8"),
            "--format",
            "json",
        ])
        .env("PATH", empty.parent())
        .env("COLUMNS", "1000")
        .output()
        .expect("spawn qctl");
    assert!(!output.status.success(), "missing git must not pass");
    let report: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("check json report");
    let problems = report["problems"].as_array().expect("problems array");
    assert_eq!(problems.len(), 1, "{report}");
    let problem = problems[0].as_str().expect("problem string");
    assert!(problem.starts_with("git trailer scan failed:"), "{problem}");
    assert!(!problem.contains("pass --no-git"), "{problem}");
}

#[test]
fn check_default_path_scans_the_cwd_repo() {
    let repo = GitRepo::unborn(EMPTY_CTC);
    let output = qctl_in(repo.path(), &["check"]);
    assert!(output.status.success(), "{}", stderr(&output));
}
