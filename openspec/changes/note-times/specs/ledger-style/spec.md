# Spec Delta

## ADDED Requirements

### Requirement: Every verb that writes needs the ledger's zone

`style.timezone` SHALL be a fixed UTC offset, `^[+-][0-9]{2}:[0-9]{2}$`, with no default.
A ledger without it SHALL pass `qctl status`, `qctl check`, and `qctl show`.
Every verb that writes the ledger, `fmt` included, SHALL refuse a ledger without it, SHALL name `style.timezone` and the line to add, and SHALL write nothing.
`qctl fmt --check` writes nothing, so it SHALL NOT ask for it.

#### Scenario: A read passes without the zone

- **WHEN** a `tasks.yaml` has no `style.timezone`
- **THEN** `qctl status`, `qctl check --no-git`, and `qctl show QCTL-001` succeed

#### Scenario: A write is refused without the zone

- **WHEN** a `tasks.yaml` has no `style.timezone`
- **AND** `qctl add -t t -s s -o o -a a` runs
- **THEN** it exits non-zero, the error names `style.timezone` and the line `timezone: "<offset>"` to add under `style:`
- **AND** `tasks.yaml` is unchanged

#### Scenario: An IANA name is refused

- **WHEN** a `tasks.yaml` declares `style: {timezone: America/Sao_Paulo}`
- **THEN** `qctl check --no-git` fails and names `timezone`

### Requirement: The refusal names the offset existing stamps were written in

When a writing verb refuses a ledger without `style.timezone` whose archive holds rows, the line it names SHALL be `timezone: "+00:00"`, the offset those `completed` stamps were written in, and the error SHALL say that another offset reinterprets them.
When the archive is empty, the line SHALL carry the machine's offset when the system reports one, and otherwise an example offset that the error does not present as the machine's.

#### Scenario: A ledger with archived rows is told to keep +00:00

- **WHEN** a `tasks.yaml` has no `style.timezone` and its archive holds a row with `completed: 2026-12-06T18:00:00`
- **AND** `qctl add -t t -s s -o o -a a` runs
- **THEN** it exits non-zero, the error names the line `timezone: "+00:00"`, and says another offset reinterprets every completed stamp
- **AND** `tasks.yaml` is unchanged

### Requirement: init writes the zone

`qctl init` SHALL write `style.timezone`, from `-z/--timezone` (`QCTL_TIMEZONE`) when given, and otherwise from the machine's UTC offset at that moment.
It SHALL refuse a `--timezone` value that is not an offset and write nothing.

#### Scenario: init writes the offset it is given

- **WHEN** `qctl init -p FRK -z +05:30` runs
- **THEN** `tasks.yaml` holds `style:` with `timezone: "+05:30"`

#### Scenario: init writes the machine's offset

- **WHEN** `qctl init -p FRK` runs on a machine whose offset is `-03:00`
- **THEN** `tasks.yaml` holds `timezone: "-03:00"` under `style:`

#### Scenario: init refuses a zone name

- **WHEN** `qctl init -p FRK -z America/Sao_Paulo` runs
- **THEN** it exits non-zero, the error says `America/Sao_Paulo is not an offset from UTC`, and no `tasks.yaml` is written
