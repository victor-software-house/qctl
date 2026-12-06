---
name: qctl
description: >-
  Operate qctl in-repo YAML work queues: status, check, add, start, archive,
  park, promote, edit, show, fmt, and instructions. Use when a repository has
  tasks.yaml, prefix QCTL or another qctl prefix, mise run q, horizon
  research/evaluation rows, or the user mentions qctl, the work queue, or
  replacing Ajv test:ledger. Use when adding, parking, or editing a ledger
  row instead of editing tasks.yaml by hand.
license: MIT
version: 0.8.0-rc.5
compatibility: Requires a qctl binary. A repository-mounted mise `q` task may provision an exact version after a GitHub Release exists.
---

# qctl

Treat `qctl` as the policy owner for `tasks.yaml`. Do not reimplement
validation with a copied Ajv test. Do not vendor `tasks.schema.json`.

`qctl instructions` and `--help` are the installed-version contract. This
skill is the operator workflow; it does not duplicate the flag grammar.

## Invocation

```sh
mise run q status
mise run q check
mise run q check --no-git
mise run q instructions
```

Never `mise run q --`.

The `--` in `#USAGE mount` is mise's completion bootstrap.

## Commands

| Command | Aliases | Purpose |
|:--|:--|:--|
| `init` | — | Write a tasks.yaml for a prefix and the offset its stamps are written in. Does not copy a schema file |
| `status` | — | Print the active task and the priority-ordered queue |
| `check` | — | Validate schema, graph, git trailers, and agreement with `openspec` changes |
| `add` | — | Add a task to the queue, or to the horizon |
| `start` | — | Make one unblocked queued task active (moves it to queue head) |
| `archive` | — | Move a queued task to the archive |
| `park` | — | Demote a queued task onto the horizon |
| `promote` | — | Move a horizon row onto the queue |
| `edit` | — | Rewrite fields or queue position of an existing row |
| `show` | — | Print one queued, archived, or horizon task |
| `fmt` | — | Rewrite a ledger into the style it declares. Upgrades schema 3, 4, and 5 to 6 |
| `close-from-git` | — | Archive queued ids that commit-body trailers closed |
| `close-from-openspec` | — | Archive queued rows whose `openspec` change was archived, and repoint plans |
| `hook` | — | Install git hooks for this ledger |
| `schema` | — | Write schema/tasks.schema.json from the ledger types |
| `instructions` | — | Print the installed-version operator contract |
| `completion` | — | Print the script that loads shell completion for this command |

## Establish the contract

1. Find `tasks.yaml`. Read `active`, then `queue`, then `horizon` if the
   ask is research, evaluation, or "not now".
2. Use the mounted invocation above when the repository provides it. Otherwise
   call `qctl` directly. Never invent commands.
3. Run `status`, then `check`, before mutation.

## Read output

Human output is pretty on a terminal. Piped output defaults to `tsv`,
tab-separated lines; `--format pretty` or `QCTL_FORMAT=pretty` gives the
table when piped. Use `--color never` or `--no-color` for
the same layout without ANSI. Use `--format json` for one typed JSON report
on stdout, never coloured whatever `CLICOLOR_FORCE` or `FORCE_COLOR` say; `status` includes the ledger state, and `check` carries a
`problems` array, on stdout when it is empty and on stderr with a non-zero
exit when it is not. A failed run leaves stdout empty. `--quiet`
suppresses successful human output only. `-f` remains `--file`; format has
no short `-f`. Every long option also reads `QCTL_<LONG>`, such as
`QCTL_FILE` or `QCTL_FORMAT`; the command line wins.

## Input document

Every command takes `--input FILE`, or `--input -` for standard input, and
`--input-format NAME`, either `yaml` or `json`, which standard input needs and
a file's extension otherwise names. They read `QCTL_INPUT` and
`QCTL_INPUT_FORMAT`.

The document fills the arguments of the command the command line names. Its
keys are long option names and positional ids, such as `title`, `acceptance`,
`note`, `blocked-by`, and `id`, and a list value is a list with one item per
entry. Each value passes the argument's own parser. The command line wins over
the environment, the environment over the document, and the document over the
default; a key that loses is dropped. A key that names no argument fails with
its file and line.

```yaml
title: Document the schema
scope: docs
outcome: Readers can verify every row field.
acceptance:
  - The schema page names every row field.
note:
  - The type definitions are authoritative.
```

`qctl add --input row.yaml` adds that row; `edit ID --input edit.yaml` edits one.

## Three lists

- **queue** — short-term. File order is priority. `active` is `queue[0]` or `null`.
- **archive** — done or dropped. Newest first. IDs never reused.
- **horizon** — mapped work with no start condition. `reason` says why it
  waits (`research`, `evaluation`, `deferred`); `open` names what would end
  the wait. Not priority. Never `active`.

The three lists partition one global task corpus. Every id from `PREFIX-001`
through the highest id exists exactly once across them. `qctl check` reports
missing numbers, duplicate rows, and an id claimed by more than one status.
Moving a row changes its status; it never creates another copy.

Promote horizon → queue with `qctl promote ID -a …` after `open` is
resolved. Do not start a horizon id.

`schema_version` is 6. `notes` is a list. A schema 3, 4, or 5 file is
upgraded by `qctl fmt`, which renames each horizon row's `kind` key to
`reason`; other verbs refuse it.

Acceptance is closure truth stated in advance: observable, demonstrably true end
conditions written as the resulting state. For example, `The schema page names
every row field.` is acceptance; `Run the schema generator` is an implementation
step. Put the procedure in `plan` and supporting context in `notes`.

`notes` is an ordered list; each repeated `-n/--note` is one item. Use separate
items for distinct facts. Every item is one line unless the ledger declares
`style.list_items: auto`, so a note holding a line break is refused: pass each
line as its own `-n/--note`. Qctl does not mechanically wrap sentences.

`add` and `edit` open each note with the minute it is added, in the ledger's
`style.timezone`, followed by a comma: `2026-12-06 15:20, found in review`.
Do not type the date. A note that opens with its own `YYYY-MM-DD HH:MM` keeps
it, also with a zone word after it, and a note that opens with a date and no
time is refused. Existing notes are never rewritten.

`style.timezone`, a fixed UTC offset such as `-03:00`, has no default: a
ledger without it reads, but every verb that writes refuses it and names the
line to add. A ledger with archived rows adds `timezone: "+00:00"`, the zone
its `completed` stamps were written in; another offset reinterprets them.
The pre-push hook's `close-from-git` may be the first verb to refuse.
`qctl init` writes the key from `-z/--timezone`, or from the machine's offset
now.

## Mutate

Do not splice a new `- id:` into `tasks.yaml`. `add` creates queue rows;
`add --horizon` creates unfleshed horizon rows; `park ID` demotes queue →
horizon. Prefer every other verb over a YAML edit: `archive` also takes the
archived id out of every `blocked_by` that named it. `edit ID` updates
fields and queue position on an existing row.

```sh
qctl add -t 'Document the schema' -s docs -o 'Readers can verify every row field.' -a 'The schema page names the queue, archive, and horizon fields.'
qctl add -t 'Document the schema' -s docs -o 'Readers can verify every row field.' -a 'The schema page names every row field.' -n 'The type definitions are authoritative.' -b QCTL-001 -A QCTL-001
qctl add -t 'Choose storage' -s design -o 'One storage decision is recorded.' -H -r research -O 'The benchmark result is missing.'
qctl park QCTL-001 -r research -O 'The benchmark result is missing.'
qctl promote QCTL-001 -a 'The decision record names the selected storage.'
qctl edit QCTL-001 -n 'An addendum' -t 'New title'
qctl edit QCTL-001 -x note:1 -p before:QCTL-002
qctl start QCTL-001
qctl archive QCTL-001 -e 'Shipped.'
qctl archive QCTL-002 -d dropped -e 'Superseded by QCTL-003.'
qctl fmt
qctl close-from-git
qctl close-from-openspec
qctl hook install
```

`edit -x/--remove` accepts `note`, `acceptance`, `link`, `blocked-by`, or
`evidence` plus a 1-based index or exact text. `edit -p/--position` accepts
`front`, `back`, `before:ID`, or `after:ID`; every dependency must still point
to an earlier queued row.

An archived row takes only notes, evidence, links, and its plan. After its
OpenSpec change is archived, `close-from-openspec` archives the queued rows
that named it and points every such row at the moved proposal; `edit ID -l
PATH` does it by hand, and `-U plan` removes the plan.

A row names an OpenSpec change only through `plan:`. Beside an `openspec/`
folder, `check` fails on a finished row whose change is still open, on a plan
into a change since archived, and on an open change no row names. No flag turns
that off. `archive` refuses the last queued row of an open change unless
`-K/--keep-change-open REASON` says why it stays open.

`--plan` must be a file next to the ledger. `add --horizon` and `park`
write `horizon:` if the ledger omitted it. `close-from-git` archives
queued ids closed by `Closes PREFIX-NNN` / `Completes: PREFIX-NNN` in
the commit **body**. `hook install` prints the `mise run q close-from-git`
snippet to add under Lefthook `pre-push.commands` when `lefthook.yml`
exists; it does not edit that file, and exits non-zero until Lefthook
already runs it. Otherwise it writes a git pre-push. `--force` overwrites
the git hook only. Neither amends.

Optional `patch:` is a forkctl patch name. When `active` has one, select
that patch before editing.

`$schema` is a **pinned** qctl URL. `init` must not copy a schema file into
the consumer.

## Stop conditions

Stop and ask when the work has no start condition (horizon, do not queue),
when `active` would point at horizon, or when installed help disagrees with
remembered syntax.
