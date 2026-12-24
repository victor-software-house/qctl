//! Hidden `--usage-spec` and the served-task mount line.

use std::collections::BTreeMap;
use std::process::Command;
use std::{env, iter};

use ctl_core::catalog::CommandCatalog;
use indoc::indoc;
use minijinja::{Environment, context};
use qctl::cli::Cli;

use crate::common::{self, LedgerDir, qctl, stderr, stdout};

#[test]
fn usage_spec_is_the_mounted_q_grammar() {
    let output = qctl(&["--usage-spec=q"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let spec = stdout(&output);
    assert!(spec.lines().any(|line| line == "name q"), "{spec}");
    assert!(spec.lines().any(|line| line == "bin q"), "{spec}");
    insta::with_settings!({
        filters => vec![(r#"version "[^"]+""#, r#"version "<version>""#)],
        omit_expression => true,
        snapshot_path => "../snapshots",
        prepend_module_to_snapshot => false,
    }, {
        insta::assert_snapshot!("usage__usage_spec_is_the_mounted_q_grammar", spec);
    });
}

#[test]
fn usage_spec_bare_defaults_to_q() {
    let output = qctl(&["--usage-spec"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), stdout(&qctl(&["--usage-spec=q"])));
}

#[test]
fn every_long_option_has_a_short() {
    CommandCatalog::for_cli::<Cli>("qctl")
        .require_shorts(["--format", "--json", "--stream", "--color", "--no-color"])
        .expect("every other long option has an operator-visible short");
}

#[test]
fn template_mount_is_ctl_core() {
    let template = common::crate_file(".config/templates/q.jinja");
    let directives = ctl_core::mount_directives("q");
    assert!(
        template.contains(&directives),
        r#"template must carry ctl_core::mount_directives("q"): expected {directives:?} in {template:?}"#
    );
}

/// In prefix output mode, which mise uses for several tasks at once or when
/// `MISE_TASK_OUTPUT=prefix` is set, mise relays a task's output itself unless
/// the task is `raw`, and appends an SGR reset to every relayed line whenever
/// its own colour is on, which `CLICOLOR_FORCE=1` turns on even into a pipe.
/// A single task defaults to `interleave`, which passes output through, so the
/// test forces prefix mode: without `raw` it fails. The served task, rendered
/// from its template, runs in a scrubbed environment with a stub `qctl` on
/// PATH, so neither the caller's mise configuration nor a download is
/// involved.
#[test]
fn the_served_task_pipes_json_without_an_escape_byte() {
    let source = common::crate_file(".config/templates/q.jinja");
    let mut env = Environment::new();
    env.add_template("q.jinja", &source)
        .unwrap_or_else(|error| panic!("parse q.jinja: {error}"));
    let mut task = env
        .get_template("q.jinja")
        .and_then(|template| {
            template.render(context! {
                versions => BTreeMap::from([("qctl", "0.0.0")]),
            })
        })
        .unwrap_or_else(|error| panic!("render q.jinja: {error}"));
    // MiniJinja drops the final newline of a template.
    task.push('\n');
    let dir = LedgerDir::empty();
    dir.plant_executable(
        "mise.toml",
        indoc! {r#"
            [task_config]
            includes = ["tasks"]
        "#},
    );
    dir.plant_executable("tasks/q", &task);
    dir.plant_executable(
        "bin/qctl",
        indoc! {r#"
            #!/bin/sh
            printf '{"ok":true}\n'
        "#},
    );
    let root = dir.parent();
    let path = env::join_paths(
        iter::once(root.join("bin"))
            .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default())),
    )
    .unwrap_or_else(|error| panic!("PATH: {error}"));
    let output = Command::new("mise")
        .args(["run", "q", "status", "--format", "json"])
        .current_dir(root)
        .env_clear()
        .env("PATH", path)
        .env("HOME", env::var_os("HOME").unwrap_or_default())
        .env("MISE_CONFIG_DIR", root.join("mise-config"))
        .env("MISE_TRUSTED_CONFIG_PATHS", root)
        .env("MISE_DISABLE_TOOLS", "packslip:victor-software-house/qctl")
        .env("MISE_TASK_OUTPUT", "prefix")
        .env("CLICOLOR_FORCE", "1")
        .env("FORCE_COLOR", "3")
        .env("COLORTERM", "truecolor")
        .output()
        .unwrap_or_else(|error| panic!("this test needs mise on PATH: {error}"));
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        "{\"ok\":true}\n",
        "stdout must be exactly what the CLI printed"
    );
}
