//! Shared test fixtures, temporary ledger/git sandboxes, and binary runners.

use std::{
    env,
    fs::{self, Permissions},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use indoc::{formatdoc, indoc};
use insta::{Settings, internals::SettingsBindDropGuard};
use tempfile::TempDir;

pub(crate) fn crate_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

pub(crate) fn crate_file(relative: &str) -> String {
    fs::read_to_string(crate_root().join(relative))
        .unwrap_or_else(|error| panic!("read {relative}: {error}"))
}

pub(crate) struct LedgerDir {
    _root: TempDir,
    pub path: PathBuf,
}

impl LedgerDir {
    pub(crate) fn empty() -> Self {
        let root = TempDir::new().expect("tempdir");
        let path = root.path().join("tasks.yaml");
        Self { _root: root, path }
    }

    pub(crate) fn write(&self, body: &str) {
        fs::write(&self.path, body).expect("write ledger");
    }

    pub(crate) fn parent(&self) -> &Path {
        self.path.parent().expect("parent")
    }

    pub(crate) fn snapshot_scope(&self, suffix: Option<&str>) -> SettingsBindDropGuard {
        let mut settings = Settings::clone_current();
        if let Some(desc) = suffix {
            settings.set_snapshot_suffix(desc);
        }
        settings.set_omit_expression(true);
        let root = self.parent().display().to_string();
        settings.add_filter(&regex::escape(&root), "<DIR>");
        settings.bind_to_scope()
    }

    pub(crate) fn read(&self) -> String {
        fs::read_to_string(&self.path).expect("read ledger")
    }

    /// Put a document beside the ledger, for the rows that point at one.
    pub(crate) fn plant(&self, relative: &str, body: &str) {
        let path = self.parent().join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("create dirs");
        fs::write(path, body).expect("write document");
    }

    /// Put an executable script or file inside the sandbox directory.
    pub(crate) fn plant_executable(&self, relative: &str, body: &str) {
        let path = self.parent().join(relative);
        fs::create_dir_all(path.parent().unwrap_or_else(|| self.parent()))
            .unwrap_or_else(|error| panic!("mkdir for {relative}: {error}"));
        fs::write(&path, body).unwrap_or_else(|error| panic!("write {relative}: {error}"));
        fs::set_permissions(&path, Permissions::from_mode(0o755))
            .unwrap_or_else(|error| panic!("chmod {relative}: {error}"));
    }
}

pub(crate) fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-C", &root.display().to_string()])
        .args(args)
        .status()
        .expect("git");
    assert!(status.success(), "git {args:?}");
}

pub(crate) struct GitRepo {
    root: TempDir,
}

impl GitRepo {
    pub(crate) fn empty() -> Self {
        let root = TempDir::new().expect("tmp");
        git(root.path(), &["init"]);
        Self { root }
    }

    pub(crate) fn unborn(ledger: &str) -> Self {
        let repo = Self::empty();
        repo.write_file("tasks.yaml", ledger);
        repo
    }

    pub(crate) fn with_ledger(ledger: &str) -> Self {
        let repo = Self::empty();
        repo.git(&["config", "user.email", "t@example.com"]);
        repo.git(&["config", "user.name", "t"]);
        repo.write_file("tasks.yaml", ledger);
        repo
    }

    pub(crate) fn path(&self) -> &Path {
        self.root.path()
    }

    pub(crate) fn ledger_path(&self) -> PathBuf {
        self.path().join("tasks.yaml")
    }

    pub(crate) fn write_file(&self, relative: &str, body: &str) {
        let path = self.path().join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create dirs");
        }
        fs::write(path, body).expect("write file");
    }

    pub(crate) fn mkdir(&self, relative: &str) {
        fs::create_dir_all(self.path().join(relative)).expect("create dirs");
    }

    pub(crate) fn read_file(&self, relative: &str) -> String {
        fs::read_to_string(self.path().join(relative)).expect("read file")
    }

    pub(crate) fn git(&self, args: &[&str]) {
        git(self.path(), args);
    }

    pub(crate) fn sha(&self) -> String {
        let out = Command::new("git")
            .args([
                "-C",
                &self.path().display().to_string(),
                "rev-parse",
                "HEAD",
            ])
            .output()
            .expect("sha");
        String::from_utf8(out.stdout)
            .expect("utf-8")
            .trim()
            .to_owned()
    }

    pub(crate) fn pre_push_hook(&self) -> PathBuf {
        let hook = String::from_utf8(
            Command::new("git")
                .args([
                    "-C",
                    &self.path().display().to_string(),
                    "rev-parse",
                    "--git-path",
                    "hooks/pre-push",
                ])
                .output()
                .expect("path")
                .stdout,
        )
        .expect("utf-8");
        let hook = hook.trim();
        let path = PathBuf::from(hook);
        if path.is_absolute() { path } else { self.path().join(path) }
    }
}

/// The variables a caller's shell or CI runner may set that change what qctl
/// prints. Agent shells export `CLICOLOR_FORCE=1` and `FORCE_COLOR=3`, which
/// colour piped output, and GitHub Actions exports `GITHUB_ACTIONS=true`,
/// which appends `::error::` workflow commands to stderr.
const CALLER_ENV: [&str; 6] = [
    "CLICOLOR",
    "CLICOLOR_FORCE",
    "FORCE_COLOR",
    "NO_COLOR",
    "COLORTERM",
    "GITHUB_ACTIONS",
];

/// The qctl binary with none of [`CALLER_ENV`] and no `QCTL_*` variable,
/// which every long option reads, so a test sees the same output in an agent
/// shell, a plain terminal, and CI. Every test that starts qctl goes through
/// it; a test about colour or a variable sets its own back on top.
pub(crate) fn binary() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_qctl"));
    for name in CALLER_ENV {
        command.env_remove(name);
    }
    for (name, _) in env::vars_os() {
        if name.to_string_lossy().starts_with("QCTL_") {
            command.env_remove(name);
        }
    }
    command
}

/// Content checks run wide, so a message is matched whole rather than across
/// the fallback width's line breaks.
pub(crate) fn qctl(args: &[&str]) -> Output {
    binary()
        .args(args)
        .env("COLUMNS", "1000")
        .output()
        .expect("spawn qctl")
}

pub(crate) fn qctl_in(dir: &Path, args: &[&str]) -> Output {
    binary()
        .current_dir(dir)
        .args(args)
        .env("COLUMNS", "1000")
        .output()
        .expect("spawn qctl")
}

pub(crate) fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub(crate) fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

pub(crate) const MINIMAL: &str = indoc! {r#"
    schema_version: 6
    prefix: QCTL
    style:
      timezone: "+00:00"
    active: null
    queue: []
    archive: []
    horizon: []
"#};

/// A queued row on its own, in the smallest ledger that can hold one.
pub(crate) fn queued(row: &str) -> String {
    formatdoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
        active: null
        queue:
        {row}
        archive: []
    "#, row = nested(row)}
}

/// An archived row on its own.
pub(crate) fn archived(row: &str) -> String {
    formatdoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
        active: null
        queue: []
        archive:
        {row}
    "#, row = nested(row)}
}

/// A horizon row on its own.
pub(crate) fn on_the_horizon(row: &str) -> String {
    formatdoc! {r#"
        schema_version: 6
        prefix: QCTL
        style:
          timezone: "+00:00"
        active: null
        queue: []
        archive: []
        horizon:
        {row}
    "#, row = nested(row)}
}

/// A row as written in a case, indented to sit under its section.
fn nested(row: &str) -> String {
    row.trim_end()
        .lines()
        .map(|line| format!("  {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `qctl check` accepts this ledger, and what it said.
pub(crate) fn check(body: &str) -> (bool, String) {
    check_in(&LedgerDir::empty(), body)
}

/// The same, in a directory a case has already prepared — a row naming a plan
/// needs that document to be there.
pub(crate) fn check_in(dir: &LedgerDir, body: &str) -> (bool, String) {
    dir.write(body);
    let path = dir.path.to_string_lossy().into_owned();
    let output = qctl(&["check", "--file", &path, "--no-git"]);
    (output.status.success(), stderr(&output))
}

pub(crate) fn accepted(body: &str) {
    let (ok, complaint) = check(body);
    assert!(ok, "refused: {complaint}");
}

/// Refused, and the complaint names the field — "invalid" that does not say
/// where is a bug report, not a message.
pub(crate) fn refused(body: &str, field: &str) {
    let (ok, complaint) = check(body);
    assert!(!ok, "accepted, but should not have been: {body}");
    assert!(
        complaint.contains(field),
        "the complaint never names {field:?}: {complaint}"
    );
}
