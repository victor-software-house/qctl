---
"qctl": minor
---

`add -n` and `edit -n` open each note with the minute it is added, in the ledger's `style.timezone`, as `2026-12-06 15:20, text`. A note that already opens with a full `YYYY-MM-DD HH:MM` keeps it, also with a zone word after it such as `BRT`, and a note that opens with a date and no time is refused. Notes already in a ledger are not rewritten or checked.
`style.timezone` has no default any more. A ledger without it still passes `status`, `check`, and `show`, but every verb that writes it, `fmt` included, refuses and names the line to add: `timezone: "-03:00"`, or the ledger's own offset, under `style:`. Add that line once per ledger.
`qctl init` writes `style.timezone` from the new `-z/--timezone` flag, also read from `QCTL_TIMEZONE`, or from the machine's offset now.
