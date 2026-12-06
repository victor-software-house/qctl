# qctl agent instructions

`qctl` maintains one in-repo YAML work queue. The file is the ledger.
Session todos, chat recap, and GitHub issues are not.

## Invocation

```sh
mise run q status
mise run q check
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

Use the consumer's mise-provisioned task when it exists. Call `qctl` directly
only when the repository has no mounted task. Do not invent aliases for
rejected commands.

Load shell completion at shell start with `source <(qctl completion zsh)`,
`source <(qctl completion bash)`, or `qctl completion fish | source`.
In PowerShell, add `qctl completion powershell | Out-String | Invoke-Expression`
to `$PROFILE`; in elvish, add `eval (qctl completion elvish | slurp)` to
`~/.config/elvish/rc.elv`.

## Sources of truth

- `tasks.yaml` is the durable queue, archive, and horizon.
- The schema is authored as Rust types (schemars). The generated JSON Schema
  is a qctl publish artifact. Consumers set `$schema` to a **pinned** URL
  and do not vendor `tasks.schema.json`.
- `qctl check` validates from the schema embedded in the binary, plus graph
  rules JSON Schema cannot express, plus git trailers. A body line
  `Closes PREFIX-NNN` or `Completes: PREFIX-NNN` that names a still-queued
  id is a check failure. A git scan that cannot run is a check failure, not
  a skip. `--no-git` is for a scratch ledger that is not in the current
  repository. `qctl close-from-git`
  archives those ids (evidence is the commit SHA). `qctl hook install`
  prints the Lefthook `pre-push` command (`mise run q close-from-git`) when
  `lefthook.yml` exists; it does not edit that file, and exits non-zero until
  Lefthook already runs `close-from-git`. Otherwise it writes a
  git `pre-push` that runs
  `qctl close-from-git --pre-push`. Neither amends. `Closes #12` is
  GitHub's, not ours.
- Beside an `openspec/` folder, `qctl check` also holds each row to the
  OpenSpec change its `plan:` names (see OpenSpec changes).
- `qctl instructions` and `--help` are the installed-version contract.

## Output

Every command returns one typed report. Human output is pretty on a terminal.
Piped output defaults to `tsv`, tab-separated lines with the columns a person
sees; `--format pretty` or `QCTL_FORMAT=pretty` gives the table when piped.
`--color never` and `--no-color` render the same document without ANSI.
`--format json`, or `--json`, serializes the report directly as JSON on stdout;
a failure writes its JSON to stderr, leaves stdout empty, and exits non-zero.
JSON is never coloured, whatever `CLICOLOR_FORCE` or `FORCE_COLOR` say, and a
parse error under `--format json` is a JSON error even when the bad argument
comes first.
`--quiet` suppresses successful human output only, never JSON or failures. `-f` remains
`--file`; format has no `-f` shorthand. `--color` has no `-c` shorthand;
`fmt -c` is `--check`.

Every long option also reads `QCTL_<LONG>`: `QCTL_FILE` names the ledger,
`QCTL_FORMAT=json` asks for JSON, and `--help` prints each name. A flag on the
command line wins over its variable, and an empty variable counts as unset.

`status --format json` includes the complete ledger state. The JSON from
`check --format json` carries `problems` as an array; it is on stdout when the
array is empty, and on stderr with a non-zero exit when it is not.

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

| List | Meaning |
|:--|:--|
| `queue` | Short-term work. File order is priority. Exactly one `active`, or `null`. |
| `archive` | Finished or dropped. Newest `completed` first. IDs never reused. `notes` stay. |
| `horizon` | Mapped but not startable: research, evaluations, deferred. File order is not priority. `active` must never name a horizon id. |

Horizon rows require `reason` (`research` / `evaluation` / `deferred`), which
says why the row waits, and `open` (the missing start condition or the
question), which names what would end the wait. Promote to `queue`
only when `open` is resolved and the row has `acceptance` and `blocked_by`.

IDs are `{prefix}-NNN` (three to six digits), never reused, and never encode
priority. Queue, horizon, and archive partition one task corpus: every id from
`{prefix}-001` through the highest id exists exactly once across those lists. A
move changes status without creating a second copy; `qctl check` reports every
gap and every id claimed by more than one status.

`schema_version` is `6`. `notes` is a list of strings on every row, an
archived row may carry `keep_change_open`, and a horizon row names its
`reason`. A schema 4 or 5 ledger still calls that field `kind`: run `qctl fmt`
once, which renames the key in place and sets version 6. A schema 3 ledger also
has scalar notes: `qctl fmt` splits those on blank-line paragraphs as well.
Other verbs refuse versions 3, 4, and 5 and name that command. A ledger on an
earlier version is not rewritten.

Acceptance is closure truth stated in advance. Each line names an observable,
demonstrably true end condition and reads as the resulting state, for example:
`The generated schema names every row field.` Do not put commands to run,
implementation instructions, or a sequence of steps in acceptance. A `plan`
owns the procedure; `notes` carry context a reader cannot reconstruct.

`notes` is an ordered list. Every repeated `-n/--note` is one item, so separate
facts instead of building one unbounded paragraph. Under the default
`list_items: line`, every list item is one line: a note holding a line break is
refused, so pass each line as its own `-n/--note`. Under `list_items: auto`, such
a note is written as one `|-` literal block. Qctl never inserts mechanical line
breaks mid-sentence.

`add` and `edit` open each `-n/--note` with the minute it is added, in the
ledger's `style.timezone`, followed by a comma, not a colon:
`2026-12-06 15:20, found in review`. Do not type the date. A note that already
opens with a full `YYYY-MM-DD HH:MM`, such as a reading taken earlier, keeps
that minute, and a zone word after it, such as `2026-12-06 15:20 BRT`, stays
as written. A note that opens with a date and no time is refused. Notes
already in a ledger are never rewritten or checked for a stamp.

Inside a note, a colon followed by a space, or a space followed by `#`,
forces YAML quotes, so prefer a comma. Do not rewrite existing note text for
this.

## Style

A ledger declares how it is written, under `style`. Every option but
`timezone` has a default, so a file with no `style` block is valid and reads,
but every verb that writes it, `fmt` included, refuses until it declares
`timezone`. The refusal names the line to add under `style:`. A ledger with
archived rows wrote `completed` in `+00:00`, the old default, so it adds
`timezone: "+00:00"`: any other offset reinterprets every stamp already
written, and `check` then finds the archive out of order. A ledger with an
empty archive takes the offset its stamps should be written in, such as
`-03:00`. In a repository whose pre-push hook runs `close-from-git`, the
first refusal can come from that hook, when a pushed commit closes a queued
id. `qctl init` writes the key from `-z/--timezone`, or from the
machine's offset now. Most defaults are what qctl already wrote. `list_items` and `quotes` change the shape of a ledger written before
them; its first `qctl fmt` brings it into that shape.

| Option | Default | What it decides |
|:--|:--|:--|
| `timezone` | none, and a verb that writes needs it | The fixed UTC offset, such as `-03:00`, that `completed` and the minute opening each new note are written in. Stamps carry no offset of their own. |
| `section_order` | `[queue, archive, horizon]` | The order the three lists appear in. |
| `indent` | `2` | How far a row sits under its list's key. |
| `archive_order` | `newest_first` | Whether `fmt` sorts the archive or leaves it as written. |
| `row_spacing` | `as_written` | Whether `fmt` keeps exactly one blank line between rows (`blank_line`) or leaves the spacing as written. |
| `normalize_on_write` | `false` | Whether every verb normalizes the whole file, or only the lines it changes. |
| `list_items` | `line` | Whether every list item is one line (`line`), or a literal block when it holds a line break (`auto`). |
| `quotes` | `auto` | The quotes a string gets when it cannot be plain: `auto` takes single quotes, or double quotes for text holding `'`; `single` and `double` pin one. |

`qctl fmt` writes a ledger in its declared style. `qctl fmt --check` writes
nothing, names the lines that differ, and exits non-zero — that is the one
for a hook.

`fmt` does not guess. On a current-version file it changes what an option
names, sorts the archive when asked, and removes whitespace nobody chose. It
writes every one-line string outside `style` in the declared quotes, and under
`list_items: line` every block list item on one line, a note holding line
breaks as one item per line with its blank lines dropped. A block row scalar,
such as a folded `outcome`, keeps its layout. It never adds a comment or a
key, and it never rewrites a value. It adds a blank line only between rows,
when `row_spacing: blank_line` asks for one, and never after a row whose last
value is a `|+` or `>+` block, which would absorb it.
Older schemas are the exception: schema 3's scalar `notes` become a list,
schema 4 has only its version raised, then the style rules run.

Changing `timezone` does not move the stamps already written: nothing records
which zone an old stamp was taken in. Change it deliberately.

## OpenSpec changes

A row names an OpenSpec change through its `plan:` path: a file under
`openspec/changes/<name>/`, or under
`openspec/changes/archive/<YYYY-MM-DD>-<name>/` once the change is archived.
A change mentioned only in a note is not named. One change may serve several
rows; a row names at most one.

When an `openspec/` folder sits next to the ledger, `qctl check` also reports:

1. a finished row whose change is still open, unless a queued or horizon row
   still names that change or the row gives a `keep_change_open` reason;
2. a plan that points into a change since archived, with the archive folder
   and the command that fixes it;
3. an open change that no row's plan names.

No flag turns these off. `qctl archive` refuses the last queued row of an open
change: archive the change first, or pass `-K/--keep-change-open REASON`, which
the archived row keeps as `keep_change_open`. `close-from-git` leaves such a
row queued and reports it as refused.

After `openspec archive`, run `qctl close-from-openspec`. It archives each
queued row whose change moved, with the archive folder as evidence, and points
every row that named the change at the moved file. Horizon rows and changes
archived more than once are listed and left alone. It refuses while `active`
names a row it would archive. qctl reads folder names itself and never runs
`openspec`.

## Workflow

1. `qctl status` then `qctl check` before mutation.
2. `qctl add` writes a queue row and prints the new id. Repeatable `-n/--note`,
   `-b/--blocked-by`, `-l/--plan` and `-L/--link` fill the fields a hand edit
   used to. `-A/--after ID` / `-B/--before ID` place it; the tail is the
   default. A blocker that would not sit earlier than the new row is
   refused. `-H/--horizon -r REASON -O OPEN` writes a horizon row
   instead. `--plan` must name a file next to the ledger, the same
   rule `check` uses. A tail add to an empty queue is allowed even
   when `active` is set; it does not invent a `--before`.
3. `qctl start ID` requires the id to be queued and unblocked; it becomes
   `queue[0]` and `active`.
4. `qctl archive ID -e EVIDENCE` moves a queued row to archive with
   `disposition: completed`; `-d dropped` records work that will not be done.
   `qctl close-from-git` archives every queued id a commit-body trailer
   closed. Default scan is the same history `check` uses. `-r/--range
   main..HEAD` narrows it. `-u/--pre-push` reads the hook stdin. If it
   wrote the ledger, it exits non-zero so the file can be committed;
   it does not amend.
5. `qctl hook install` prefers Lefthook: it prints `mise run q close-from-git`
   for `pre-push.commands` and does not edit `lefthook.yml`. Until that command
   is in Lefthook, install exits non-zero. Without Lefthook it writes
   `.git/hooks/pre-push`. `-F/--force` overwrites the git hook only.
6. `qctl park ID -r REASON -O OPEN` demotes a queued row onto the horizon,
   dropping `acceptance` and `blocked_by`. It refuses if another queued
   row still names that id as a blocker. Parking `active` nulls `active`.
   `qctl promote ID -a 'The decision record names the selected storage.'`
   moves a horizon row onto the queue tail, dropping reason and open. It does
   not become active. `--blocked-by` must name a queued id. `add --horizon`
   creates an unfleshed horizon row; `park` no longer creates. Both write a
   `horizon:` key if the ledger omitted it. `fmt` still never inserts a key.
7. `qctl edit ID` rewrites named fields on a queued, horizon, or archived
   row. Scalars replace (`-t/-s/-o`, `-r/-O`, `-P/-l`, `-U/--unset
   patch|plan`). Lists append (`-a/-n/-L/-b/-e`). Repeatable
   `-x/--remove field:index|exact-text` drops notes, acceptance, links,
   blockers, or evidence; the field names are `note`, `acceptance`, `link`,
   `blocked-by`, and `evidence`. `-R/--reorder-notes 3,1,2` permutes notes.
   `-p/--position front|back|before:ID|after:ID` moves a queued row without
   stealing `active`; every dependency must still point backward. Archive
   rows accept only plan, note, evidence, and link operations. `id` and `completed`
   are never editable. A missing id fails.

YAML: quote list items that start with `#` or contain `: `.

`add` / `start` / `archive` / `park` / `promote` / `edit` change only the
lines they must, so a comment, a blank line, a folded scalar and an inline
list all survive a verb. Do not splice a new `- id:` into the file: `add`
creates rows; `add --horizon` creates unfleshed horizon rows; `park`
demotes. Prefer the verb over a hand edit: `archive` also takes the
archived id out of every `blocked_by` that named it, which a hand edit
forgets. `edit` is the verb for notes, acceptance, and the other fields
on an existing row.

## Stop conditions

Stop and ask when:

- a row has no clear short-term start condition — put it on `horizon`;
- `active` would name a horizon id;
- a blocker is not an earlier queued id;
- installed help differs from remembered syntax.
