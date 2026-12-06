# Tasks

The build host for every check below is the pull request's CI.

## 1. Stamps

- [x] 1.1 Add `src/mutate/stamp.rs` with `zone`, `notes`, and `completed`, each taking the moment it writes, and stamp the notes of `add` and `edit`. Verify the `stamp` unit tests and `a_note_opens_with_the_minute_it_was_added_in_the_ledgers_zone` pass in CI.
  Evidence, 2026-12-06 2026-12-06 15:41 BRT: shipped with the pull request that adds this change.
- [x] 1.2 Keep a note's own full minute and refuse a note that opens with a day alone. Verify `a_note_keeps_its_own_minute_and_a_day_alone_is_refused` passes in CI.
  Evidence, 2026-12-06 2026-12-06 15:41 BRT: shipped with the pull request that adds this change.

## 2. Zone

- [x] 2.1 Make `style.timezone` optional with no default, refuse it in `mutate::write` and `fmt`, and regenerate `schema/tasks.schema.json` with `mise run schema`. Verify `a_ledger_without_a_zone_reads_and_refuses_every_write` and `the_committed_schema_is_what_the_types_say` pass in CI.
  Evidence, 2026-12-06 2026-12-06 15:41 BRT: shipped with the pull request that adds this change.
- [x] 2.2 Write `style.timezone` in `init` from `-z/--timezone` or the machine's offset. Verify the three `init_` timezone tests pass in CI.
  Evidence, 2026-12-06 2026-12-06 15:41 BRT: shipped with the pull request that adds this change.
- [x] 2.3 Add the key to every test ledger that a verb writes, and accept the changed mutation and usage snapshots. Verify the mutation snapshots pass in CI.
  Evidence, 2026-12-06 2026-12-06 15:41 BRT: every changed snapshot adds the `style` lines or holds a verb's own note stamp as `[NOW]`.

## 3. Contracts

- [x] 3.1 Update `src/instructions.md`, `skills/qctl/SKILL.md`, the `.ctl/operator/` templates, `AGENTS.md`, and the help text. Verify `operator_docs` passes in CI.
  Evidence, 2026-12-06 2026-12-06 15:41 BRT: shipped with the pull request that adds this change.
- [ ] 3.2 Verify `openspec validate --all --strict` passes through the `specs` task in CI.

## 4. Rollout

- [ ] 4.1 After the release, add `style.timezone` to each consumer ledger that lacks it and move its pin. Verify `qctl check` passes in each consumer.
- [ ] 4.2 After the release, archive this change and archive its row with `qctl close-from-openspec`. Verify `qctl check` passes on this repository.
