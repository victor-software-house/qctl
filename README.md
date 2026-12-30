# qctl

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/banner-dark.svg">
  <img src="docs/banner.svg" alt="qctl — In-repo YAML work queues. One file, one active task.">
</picture>

Control in-repo YAML work queues. One file, one active task, file order is
priority. Queue, horizon, and archive partition one continuous, globally unique
id sequence. Replaces copied Ajv `test:ledger` scripts.

Every command returns typed data through ctl-core. Human output is pretty by
default; `--color never` or `--no-color` keeps the same layout without ANSI,
`--format json` emits the report as one JSON line, and `--quiet` suppresses
successful human output only. `-f` remains the ledger-file shorthand.

Clap remains the command grammar. Templates under `templates/` retain skill
and instruction prose, the version line, and the mounted invocation/no-`--` rule,
and render the visible command inventory from ctl-core's `CommandCatalog`.
Tests byte-compare both committed documents.

```sh
mise run q check
mise run q status
mise run q status --format json
mise run q check --format json
mise run q add -t 'Document the schema' -s docs -o 'Readers can verify every row field.' -a 'The schema page names the queue, archive, and horizon fields.'
mise run q start QCTL-001
mise run q archive QCTL-001 -e 'Shipped.'
```

Every long option also reads `QCTL_<LONG>`: `QCTL_FILE` names a ledger other
than `./tasks.yaml`, and `QCTL_FORMAT=json` asks for JSON. A flag on the
command line wins.

Acceptance states observable, demonstrably true end conditions for closing the
task. Write the resulting state in the present tense. Put implementation steps
in `plan` and supporting context in `notes`. Repeat `-n/--note` for distinct
facts; each argument is one ordered list item, written on one line unless the
ledger declares `style.list_items: auto`.

Consumer mise catalog — copy [`examples/mise.toml`](examples/mise.toml), which
pins the tool and the task include to the same release:

```toml
[task_config]
includes = [
  "git::https://github.com/victor-software-house/qctl.git//tasks/q?ref=v0.8.0-rc.11",
  "mise-tasks",
]
```

Install:

```sh
cargo install qctl --locked
# or through mise, which installs, locks and completes the signed release:
mise use packslip:victor-software-house/qctl
mise x packslip:victor-software-house/qctl@0.8.0-rc.11 -- qctl --version
```

Each release carries five tarballs: macOS arm64, and glibc and musl builds for Linux x64 and arm64.
The Linux names are `qctl_<version>_linux_x64.tar.gz`, `qctl_<version>_linux_x64_musl.tar.gz`, and the `arm64` pair.
It also carries `packslip.sigstore.json`, a signed manifest of the tarballs, the shell completions (bash, zsh, fish, PowerShell and elvish) and the `qctl` skill.
mise picks the glibc build on a glibc host, and falls back to the musl build when the host's glibc is older or absent.

Do not name this `taskctl` (existing Go Make alternative) or `pi-tasks`
(different VSH TypeScript product).
