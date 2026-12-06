# Spec Delta

## ADDED Requirements

### Requirement: A verb opens each note it adds with the minute it was added

`qctl add` and `qctl edit` SHALL write each `-n/--note` as `YYYY-MM-DD HH:MM, <text>`, with the minute the verb ran in the offset the ledger's `style.timezone` names.
The stamp SHALL carry no offset of its own.

#### Scenario: A note is stamped in the ledger's zone

- **WHEN** a `tasks.yaml` declares `style: {timezone: "-03:00"}`
- **AND** `qctl edit QCTL-001 -n "The nightly job failed."` runs at 18:20 UTC on 2026-12-06
- **THEN** the row's last note is `2026-12-06 15:20, The nightly job failed.`

#### Scenario: add stamps its notes the same way

- **WHEN** `qctl add -t t -s s -o o -a a -n "First."` runs on a ledger that declares `style: {timezone: "+05:30"}`
- **THEN** the new row's note opens with the minute the verb ran in `+05:30`, followed by `, First.`

### Requirement: An empty note is refused

`qctl add` and `qctl edit` SHALL refuse a note whose text is empty or only whitespace, before stamping it, and SHALL write nothing.

#### Scenario: An empty note is refused

- **WHEN** `qctl edit QCTL-001 -n ""` runs
- **THEN** it exits non-zero, and the error says the note is empty
- **AND** `tasks.yaml` is unchanged

### Requirement: A note that opens with its own minute keeps it

A note text that opens with a full `YYYY-MM-DD HH:MM` that exists, followed by anything but a digit, SHALL be written as given.
A zone word after that minute SHALL stay as written.

#### Scenario: A reading taken earlier keeps its minute

- **WHEN** `qctl edit QCTL-001 -n "2026-11-30 09:05 BRT, measured before the upgrade"` runs
- **THEN** the row's last note is `2026-11-30 09:05 BRT, measured before the upgrade`

### Requirement: A note that opens with a date and no time is refused

`qctl add` and `qctl edit` SHALL refuse a note text that opens with a `YYYY-MM-DD` date that exists and is not followed by a space and a minute that exists, SHALL name the `YYYY-MM-DD HH:MM` rule, and SHALL write nothing.
A day joined to its time by `T`, as `completed` is written, SHALL be refused the same way.

#### Scenario: A bare date is refused

- **WHEN** `qctl edit QCTL-001 -n "2026-12-06, the nightly job failed"` runs
- **THEN** it exits non-zero, and the error says the note opens with a date but not with `YYYY-MM-DD HH:MM`
- **AND** `tasks.yaml` is unchanged

#### Scenario: A stamp in the shape of completed is refused

- **WHEN** `qctl edit QCTL-001 -n "2026-12-06T15:20, the nightly job failed"` runs
- **THEN** it exits non-zero, and the error says a space goes between the day and the time
- **AND** `tasks.yaml` is unchanged

### Requirement: Notes already in a ledger are left alone

No verb SHALL rewrite a note already in a ledger to add a stamp, and `qctl check` SHALL NOT report a note for its stamp.

#### Scenario: An old note without a time passes check

- **WHEN** a row in `tasks.yaml` holds the note `2026-10-15, found in review`
- **THEN** `qctl check --no-git` passes
