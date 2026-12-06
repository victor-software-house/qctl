# Design

## Context

`Style::timezone` in `src/schema.rs` is a fixed UTC offset that `archive` already writes `completed` in, through `now_in` in `src/mutate.rs`.
Notes pass from `add` and `edit` to the document unchanged, so their only stamp is the one a person typed.
Every verb but `init` and `fmt` writes through `mutate::write`, and `fmt` writes in `format::run`.

## Goals / Non-Goals

**Goals:**

1. Every note a verb adds carries the minute it was added, in a zone the ledger states once.
2. No verb writes a stamp into a ledger that has not stated its zone.

**Non-Goals:**

1. Rewriting or checking the notes already in a ledger.
2. IANA zone names. The key stays a fixed offset, so a stamp's meaning never depends on a tz database.
3. A schema version bump. Every ledger that is valid today stays valid.

## Decisions

### 1. One key: `style.timezone`

The offset that `completed` is written in also stamps notes.

Alternative: a new top-level `timezone` key.
It lost because the file would then carry two keys for one fact, and moving the key would be schema 7, which every verb would refuse until `fmt` ran.

### 2. A fixed offset, not an IANA name

Alternative: an IANA name such as `America/Sao_Paulo`, resolved with a tz database.
It lost because it needs a new dependency, and an offset already says exactly what a stamp means.

### 3. No default, refused on write and accepted on read

`Style::timezone` becomes `Option<String>` with no default.
`stamp::zone` refuses a ledger without it and names the line to add, and `mutate::write` and `fmt` call it, so no verb that writes can skip it.
`status`, `check`, and `show` never ask for it.

Alternative: keep the `+00:00` default.
It lost because a ledger that never chose a zone would keep writing UTC stamps that read as local ones.

Public override: the operator adds `timezone` under `style:`.
Disable path: none, because a stamp without a zone is the problem this change removes.

### 4. The stamp is a prefix the verb writes, and the caller can give it

`stamp::notes` writes `YYYY-MM-DD HH:MM,` and a space before the text.
A note that already opens with a full minute that exists, followed by anything but a digit, is kept as written.
A note that opens with a day that exists and no minute is refused.

Alternative: a separate `taken` field on each note.
It lost because `notes` is a list of strings in schema 6, and a new item shape is a schema bump.

Public override: open the note with its own `YYYY-MM-DD HH:MM`.
Disable path: none for new notes; existing notes are left alone.

### 5. The clock is passed in

`stamp::notes` and `stamp::completed` take the moment they write, and only the verbs read the clock.
Unit tests in `src/mutate/stamp.rs` name a fixed moment and zone, and the mutation snapshots hold only a verb's own stamp loosely, as they already did for `completed`.

Alternative: a hidden `--now` flag for tests.
It lost because the root parser binds every long option to a `QCTL_*` variable, so a test seam would become a public setting.

### 6. `init` reads the machine's offset through `time`

`-z/--timezone` wins.
Without it, `init` reads the machine's offset now through the `local-offset` feature of `time`, and fails with a message that names `--timezone` when the system does not say.

Alternative: write `+00:00` when no flag is given.
It lost because it brings back the silent default this change removes.

## Risks / Trade-offs

1. Every consumer ledger without `style.timezone` must add one line before its next write.
   The refusal names that line, and `check` keeps passing, so CI does not break before the edit.
2. A ledger whose zone observes daylight saving time keeps one fixed offset, so its stamps stay in standard or summer time all year.
   Changing the key later does not move old stamps, as before.
