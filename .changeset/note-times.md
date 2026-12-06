---
"qctl": minor
---

`add -n` and `edit -n` open each note with the minute it is added, in the ledger's `style.timezone`, as `2026-12-06 15:20, text`. A note that already opens with a full `YYYY-MM-DD HH:MM` keeps it, also with a zone word after it such as `BRT`. A note that opens with a date and no time is refused, and so is an empty note. Notes already in a ledger are not rewritten or checked.
`style.timezone` has no default any more. A ledger without it still passes `status`, `check`, and `show`, but every verb that writes it, `fmt` included, refuses and names the line to add under `style:`. Add that line once per ledger. A ledger with archived rows wrote `completed` in `+00:00`, the old default, so it adds `timezone: "+00:00"`: another offset reinterprets every stamp already written, and `check` then reports the archive out of order. A ledger with an empty archive adds the offset its stamps should be written in, such as `-03:00`. In a repository whose pre-push hook runs `close-from-git`, the first refusal can come from that hook, when a pushed commit closes a queued id.
`qctl init` writes `style.timezone` from the new `-z/--timezone` flag, also read from `QCTL_TIMEZONE`, or from the machine's offset now.
