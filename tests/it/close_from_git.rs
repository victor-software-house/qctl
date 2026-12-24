//! `close-from-git` and `hook install`.

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::Stdio;

use indoc::indoc;
use qctl::ledger::load;

use crate::common::{self, GitRepo, qctl, qctl_in, stderr, stdout};

const LEDGER: &str = indoc! {r#"
    schema_version: 6
    prefix: CTC
    style:
      timezone: "+00:00"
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
"#};

const EXPECTED_LEFTHOOK_SNIPPET: &str = indoc! {"
    # add under pre-push.commands in lefthook.yml
        qctl-close:
          run: mise run q close-from-git -f 'tasks.yaml'
"};

fn repo() -> GitRepo {
    GitRepo::with_ledger(LEDGER)
}

#[test]
fn close_from_git_archives_a_queued_id() {
    let repo = repo();
    repo.write_file("note", "x");
    repo.git(&["add", "tasks.yaml", "note"]);
    repo.git(&["commit", "-m", "feat: chassis", "-m", "Closes CTC-001"]);
    let path = repo.ledger_path();
    let path_str = path.to_str().expect("utf-8");
    let output = qctl(&["close-from-git", "-f", path_str]);
    assert!(output.status.success(), "{}", stderr(&output));
    let loaded = load(&path).expect("archived ledger loads");
    assert_eq!(loaded.active, None);
    assert!(loaded.queue.is_empty());
    assert_eq!(loaded.archive.len(), 1);
    assert_eq!(loaded.archive[0].id, "CTC-001");
    assert_eq!(loaded.archive[0].evidence, [repo.sha()]);
    let check = qctl_in(repo.path(), &["check", "-f", path_str]);
    assert!(check.status.success(), "{}", stderr(&check));
}

#[test]
fn close_from_git_ignores_a_subject_slogan() {
    let repo = repo();
    repo.write_file("note", "x");
    repo.git(&["add", "tasks.yaml", "note"]);
    repo.git(&["commit", "-m", "Closes CTC-001 in the subject only"]);
    let path = repo.ledger_path();
    let output = qctl(&["close-from-git", "-f", path.to_str().expect("utf-8")]);
    assert!(output.status.success(), "{}", stderr(&output));
    let loaded = load(&path).expect("ledger loads");
    assert_eq!(loaded.active.as_deref(), Some("CTC-001"));
    assert!(loaded.archive.is_empty());
}

#[test]
fn close_from_git_pre_push_refuses_to_amend() {
    let repo = repo();
    repo.write_file("note", "x");
    repo.git(&["add", "tasks.yaml", "note"]);
    repo.git(&["commit", "-m", "feat: chassis", "-m", "Closes CTC-001"]);
    let sha = repo.sha();
    let zeros = "0".repeat(40);
    let stdin = format!("refs/heads/main {sha} refs/heads/main {zeros}\n");
    let path = repo.ledger_path();
    let output = common::binary()
        .args([
            "close-from-git",
            "--pre-push",
            "-f",
            path.to_str().expect("utf-8"),
        ])
        .env("COLUMNS", "1000")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            child
                .stdin
                .as_mut()
                .expect("stdin")
                .write_all(stdin.as_bytes())?;
            child.wait_with_output()
        })
        .expect("run");
    assert!(!output.status.success(), "hook must not amend");
    let err = stderr(&output);
    assert!(
        err.contains("commit the updated ledger and push again; the hook does not amend"),
        "{err}"
    );
    let loaded = load(&path).expect("archived ledger loads");
    assert_eq!(loaded.archive.len(), 1);
    assert_eq!(loaded.archive[0].id, "CTC-001");
}

#[test]
fn hook_install_writes_pre_push() {
    let repo = repo();
    repo.git(&["add", "tasks.yaml"]);
    repo.git(&["commit", "-m", "init"]);
    let path = repo.ledger_path();
    let output = qctl(&["hook", "install", "-f", path.to_str().expect("utf-8")]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("pre-push"), "{}", stdout(&output));
    let hook = repo.pre_push_hook();
    assert_eq!(
        fs::read_to_string(&hook).expect("hook"),
        indoc! {"
            #!/bin/sh
            exec qctl close-from-git --pre-push -f 'tasks.yaml'
        "}
    );
    let mode = fs::metadata(&hook).expect("meta").permissions().mode();
    assert_eq!(mode & 0o111, 0o111, "hook is not executable: {mode:o}");
}

#[test]
fn hook_install_refuses_overwrite_without_force() {
    let repo = repo();
    repo.git(&["add", "tasks.yaml"]);
    repo.git(&["commit", "-m", "init"]);
    let path = repo.ledger_path();
    let path_str = path.to_str().expect("utf-8");
    let first = qctl(&["hook", "install", "-f", path_str]);
    assert!(first.status.success(), "{}", stderr(&first));

    let again = qctl(&["hook", "install", "-f", path_str]);
    assert!(!again.status.success());
    assert!(
        stderr(&again).contains("already exists"),
        "{}",
        stderr(&again)
    );

    let forced = qctl(&["hook", "install", "--force", "-f", path_str]);
    assert!(forced.status.success(), "{}", stderr(&forced));
    assert_eq!(
        fs::read_to_string(repo.pre_push_hook()).expect("hook"),
        indoc! {"
            #!/bin/sh
            exec qctl close-from-git --pre-push -f 'tasks.yaml'
        "}
    );
}

#[test]
fn hook_install_prefers_lefthook_and_mise_q() {
    let repo = repo();
    repo.git(&["add", "tasks.yaml"]);
    repo.git(&["commit", "-m", "init"]);
    let before = indoc! {"
        pre-push:
          commands:
            verify:
              run: mise run verify
    "};
    repo.write_file("lefthook.yml", before);
    let path = repo.ledger_path();
    let path_str = path.to_str().expect("utf-8");

    let json_output = qctl(&["hook", "install", "-f", path_str, "--format", "json"]);
    assert!(!json_output.status.success(), "{}", stderr(&json_output));
    assert_eq!(json_output.stdout, Vec::<u8>::new());
    let report: serde_json::Value =
        serde_json::from_slice(&json_output.stderr).expect("hook install json");
    assert_eq!(report["type"], "hook_installed");
    assert_eq!(report["outcome"], "needs_configuration");
    assert_eq!(report["snippet"], EXPECTED_LEFTHOOK_SNIPPET);

    let pretty = qctl(&["hook", "install", "-f", path_str]);
    assert!(!pretty.status.success(), "{}", stderr(&pretty));
    assert_eq!(pretty.stdout, Vec::<u8>::new());
    assert!(
        stderr(&pretty).contains("qctl does not edit Lefthook config; hook not installed"),
        "{}",
        stderr(&pretty)
    );
    assert_eq!(repo.read_file("lefthook.yml"), before);
    assert!(
        !repo.pre_push_hook().exists(),
        "must not write a git hook when lefthook.yml exists"
    );
}

#[test]
fn hook_install_reports_when_lefthook_already_runs_close_from_git() {
    let repo = repo();
    repo.git(&["add", "tasks.yaml"]);
    repo.git(&["commit", "-m", "init"]);
    let leftover = indoc! {"
        pre-push:
          commands:
            qctl-close:
              run: mise run q close-from-git -f 'tasks.yaml'
    "};
    repo.write_file("lefthook.yml", leftover);
    let path = repo.ledger_path();
    let output = qctl(&["hook", "install", "-f", path.to_str().expect("utf-8")]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("already runs close-from-git"),
        "{}",
        stdout(&output)
    );
    assert_eq!(repo.read_file("lefthook.yml"), leftover);
}

#[test]
fn hook_install_sees_lefthook_yaml() {
    let repo = repo();
    repo.git(&["add", "tasks.yaml"]);
    repo.git(&["commit", "-m", "init"]);
    let before = indoc! {"
        pre-push:
          commands:
            verify:
              run: mise run verify
    "};
    repo.write_file("lefthook.yaml", before);
    let path = repo.ledger_path();
    let path_str = path.to_str().expect("utf-8");

    let output = qctl(&["hook", "install", "-f", path_str, "--format", "json"]);
    assert!(!output.status.success(), "{}", stderr(&output));
    assert_eq!(output.stdout, Vec::<u8>::new());
    let report: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("hook install json");
    assert_eq!(report["outcome"], "needs_configuration");
    assert_eq!(report["snippet"], EXPECTED_LEFTHOOK_SNIPPET);
    assert_eq!(repo.read_file("lefthook.yaml"), before);
    assert!(!repo.pre_push_hook().exists());

    let forced_json = qctl(&[
        "hook", "install", "--force", "-f", path_str, "--format", "json",
    ]);
    assert!(!forced_json.status.success(), "{}", stderr(&forced_json));
    let forced_report: serde_json::Value =
        serde_json::from_slice(&forced_json.stderr).expect("forced hook json");
    assert_eq!(forced_report["outcome"], "force_not_applicable");

    let forced_pretty = qctl(&["hook", "install", "--force", "-f", path_str]);
    assert!(
        !forced_pretty.status.success(),
        "{}",
        stderr(&forced_pretty)
    );
    assert!(
        stderr(&forced_pretty).contains("--force does not apply"),
        "{}",
        stderr(&forced_pretty)
    );
    assert!(!repo.pre_push_hook().exists());
}

#[test]
fn hook_install_works_when_the_ledger_is_missing() {
    let repo = repo();
    repo.git(&["add", "tasks.yaml"]);
    repo.git(&["commit", "-m", "init"]);
    repo.mkdir("queue");
    let missing = repo.path().join("queue").join("tasks.yaml");
    let output = qctl(&["hook", "install", "-f", missing.to_str().expect("utf-8")]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        fs::read_to_string(repo.pre_push_hook()).expect("hook"),
        indoc! {"
            #!/bin/sh
            exec qctl close-from-git --pre-push -f 'queue/tasks.yaml'
        "}
    );
}

#[test]
fn close_from_git_archives_a_completes_trailer() {
    let repo = repo();
    repo.write_file("note", "x");
    repo.git(&["add", "tasks.yaml", "note"]);
    repo.git(&["commit", "-m", "feat: chassis", "-m", "Completes: CTC-001"]);
    let path = repo.ledger_path();
    let output = qctl(&["close-from-git", "-f", path.to_str().expect("utf-8")]);
    assert!(output.status.success(), "{}", stderr(&output));
    let loaded = load(&path).expect("archived ledger loads");
    assert_eq!(loaded.active, None);
    assert!(loaded.queue.is_empty());
    assert_eq!(loaded.archive.len(), 1);
    assert_eq!(loaded.archive[0].id, "CTC-001");
    assert_eq!(loaded.archive[0].evidence, [repo.sha()]);
}
