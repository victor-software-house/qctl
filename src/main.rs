//! The `qctl` command: it parses the arguments, runs one verb from the
//! library, and prints its report. ctl-core's `App` owns parsing, help,
//! output, `describe`, and `skill`.

#[path = "cli/skill.rs"]
mod skill;

use anyhow::Result;
use ctl_core::prelude::{App, ExitCode};
use ctl_core::shell;
#[cfg(target_env = "musl")]
use mimalloc::MiMalloc;
use qctl::cli::{Cli, Command, HookCommand};
use qctl::report::Report;
use qctl::{check, edit, format, hooks, ledger, mutate, schema};

#[cfg(target_env = "musl")]
#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn app() -> App<Cli> {
    App::<Cli>::new("qctl")
        .completion()
        .mounted_as("q")
        .skill(skill::doc())
        .view(|cli| {
            if matches!(cli.command, Command::Completion(_)) {
                shell::view(cli.format.format)
            } else {
                cli.format.view(cli.color.color())
            }
        })
}

fn main() -> ExitCode {
    app().run(execute)
}

fn execute(cli: Cli) -> Result<Report> {
    match cli.command {
        Command::Init(args) => mutate::init(&args),
        Command::Status(args) => ledger::status(&args),
        Command::Check(args) => check::run(&args),
        Command::Add(args) => mutate::add(&args),
        Command::Start(args) => mutate::start(&args),
        Command::Archive(args) => mutate::archive(&args),
        Command::Park(args) => mutate::park(&args),
        Command::Promote(args) => mutate::promote(&args),
        Command::Edit(args) => edit::run(&args),
        Command::Show(args) => ledger::show(&args),
        Command::Fmt(args) => format::run(&args),
        Command::CloseFromGit(args) => mutate::close_from_git(&args),
        Command::CloseFromOpenspec(args) => mutate::close_from_openspec(&args),
        Command::Hook(args) => match args.command {
            HookCommand::Install(args) => hooks::install(&args),
        },
        Command::Schema(args) => schema::write(&args),
        Command::Completion(command) => Ok(Report::Script(command.script("qctl")?)),
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::app;

    #[test]
    fn skill_passes_contract() -> Result<(), Box<dyn Error>> {
        app().verify_skill()?;
        Ok(())
    }
}
