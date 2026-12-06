# Stamp notes with their minute and zone

## Why

A note is the one place a ledger records when something happened, and qctl leaves that stamp to whoever types the note.
The result is a day without a time, in no stated zone, such as `2026-12-06, the nightly job failed`.
Two notes from the same day cannot be ordered, and a reader in another zone cannot tell which day it was where the work ran.

Measured at the head of `main` on 2026-12-06:

1. This repository's `tasks.yaml` holds 21 notes that open with a bare date and none that open with a time.
2. `style.timezone` already names the fixed offset `archive` writes `completed` in, but it defaults to `+00:00`.
   A ledger that never set it writes UTC stamps without saying so.

Queue row: `QCTL-067` names this change.

## What changes

1. `add -n` and `edit -n` open each note with the minute it is added, in the ledger's `style.timezone`, followed by a comma: `2026-12-06 15:20, the nightly job failed`.
   The caller never types the date.
2. A note that already opens with a full `YYYY-MM-DD HH:MM` keeps that minute, so a reading taken earlier records when it was taken.
   A zone word after the minute, such as `2026-12-06 15:20 BRT`, stays as written.
3. A note that opens with a date and no time is refused, with an error that names the rule.
4. Notes already in a ledger are never rewritten or checked for a stamp.
5. **BREAKING**: `style.timezone` has no default.
   A ledger without it still reads through `status`, `check`, and `show`, but every verb that writes it, `fmt` included, refuses and names the line to add.
6. `qctl init` writes `style.timezone`, from the new `-z/--timezone` flag or from the machine's offset now.
7. The key stays a fixed UTC offset such as `-03:00`.
   `schema_version` stays 6, because a ledger that is valid today stays valid.

## Capabilities

### New Capabilities

1. `note-stamps`: the minute a verb opens each note with, the stamps it keeps, and the ones it refuses.

### Modified Capabilities

1. `ledger-style`: `style.timezone` has no default, every verb that writes needs it, and `init` writes it.
2. `list-items`: the instructions describe the stamp qctl writes, instead of a date the operator types.

## Impact

1. Code: `src/mutate/stamp.rs` (new), `src/schema.rs` (`Style::timezone` becomes optional), `src/mutate.rs`, `src/edit.rs`, `src/format.rs`, and `src/cli.rs`.
2. Dependencies: the `local-offset` feature of `time`, which `init` uses to read the machine's offset.
   It adds no direct dependency.
3. Schema: `schema/tasks.schema.json` drops the `+00:00` default of `timezone`.
4. Contracts: `src/instructions.md`, `skills/qctl/SKILL.md`, the templates under `.ctl/operator/`, and `AGENTS.md`.
5. Consumers: each ledger without `style.timezone` adds one line under `style:`, in the pull request that takes the release.
   A ledger with archived rows adds `timezone: "+00:00"`, the zone its `completed` stamps were written in, because another offset reinterprets them and `check` then reports the archive out of order.
   A ledger with an empty archive adds the offset its stamps should be written in.
   Where the pre-push hook runs `close-from-git`, the first refusal can come from that hook.
