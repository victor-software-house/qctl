//! Topic documents served by `qctl skill <topic>`.

use ctl_core::prelude::*;
use indoc::indoc;

/// Queue, archive, and horizon semantics, IDs, schema v6, acceptance, and
/// notes.
pub(super) fn lists() -> SkillTopic {
    SkillTopic::new(
        const { TopicSlug::from_static("lists") },
        "Queue, archive, and horizon semantics, IDs, schema v6, acceptance, and timestamped notes",
        doc! {
            table {
                head { code("List"), "Meaning" }
                row {
                    "queue",
                    {
                        "Short-term work. File order is priority. "
                        code { "active" } " is " code { "queue[0]" } " or " code { "null" } "."
                    }
                }
                row {
                    "archive",
                    {
                        "Finished or dropped. Newest " code { "completed" }
                        " first. IDs are never reused and " code { "notes" } " stay."
                    }
                }
                row {
                    "horizon",
                    {
                        "Mapped work with no start condition: " code { "research" } ", "
                        code { "evaluation" } ", or " code { "deferred" }
                        ". Not priority; " code { "active" } " never names a horizon id."
                    }
                }
            }
            section("IDs and schema version 6") {
                ul {
                    li {
                        "IDs are " code { "{prefix}-NNN" }
                        " (three to six digits) and partition one corpus: every number from "
                        code { "{prefix}-001" }
                        " through the highest id exists exactly once across queue, archive, and horizon."
                    }
                    li {
                        code { "schema_version" } " is " code { "6" } ". " code { "qctl fmt" }
                        " upgrades schema 3, 4, and 5 ledgers (renaming horizon " code { "kind" }
                        " to " code { "reason" } " and splitting schema 3 scalar notes); other verbs refuse older schemas."
                    }
                    li {
                        "Horizon rows require " code { "reason" } " and " code { "open" }
                        " (what ends the wait). Promote to the queue with "
                        code { "qctl promote ID -a '...'" } " once " code { "open" }
                        " is resolved; never start a horizon id."
                    }
                }
            }
            section("Acceptance and timestamped notes") {
                ul {
                    li {
                        strong { "Acceptance" }
                        " states observable, demonstrably true end conditions written as the resulting state, not implementation steps. Put procedures in "
                        code { "plan" } " and supporting context in " code { "notes" } "."
                    }
                    li {
                        code { "notes" } " is an ordered list; each repeated " code { "-n/--note" }
                        " adds one item. Under the default " code { "style.list_items: line" }
                        ", line breaks inside one note are refused; pass separate "
                        code { "-n/--note" } " flags."
                    }
                    li {
                        code { "add" } " and " code { "edit" }
                        " prepend the current minute in " code { "style.timezone" }
                        " followed by a comma (" code { "2026-12-06 15:20, found in review" }
                        "). Do not type the date; an explicit " code { "YYYY-MM-DD HH:MM" }
                        " is preserved, while a bare date without time is refused."
                    }
                    li {
                        "Prefer commas over " code { ": " } " or " code { " #" }
                        " in new notes so YAML stays unquoted."
                    }
                }
            }
        },
    )
    .alias("notes")
    .alias("horizon")
    .keyword("acceptance")
    .keyword("schema")
}

/// Ledger style options, required `style.timezone`, and `qctl fmt` behavior.
pub(super) fn style() -> SkillTopic {
    SkillTopic::new(
        const { TopicSlug::from_static("style") },
        "Ledger style options, required style.timezone, and qctl fmt behavior",
        doc! {
            p {
                "Every option under " code { "style" } " has a default except "
                code { "timezone" }
                ". A ledger without it still reads, but every writing verb refuses until "
                code { "style.timezone" }
                " is set. Ledgers with existing archived rows should declare "
                code { r#"timezone: "+00:00""# }
                " so prior " code { "completed" }
                " stamps keep their original zone. " code { "qctl init" }
                " writes it from " code { "-z/--timezone" } " or the host offset."
            }
            table {
                head { code("Option"), code("Default"), "Meaning" }
                row {
                    "timezone",
                    "required",
                    {
                        "Fixed UTC offset (such as " code { "-03:00" }
                        ") for " code { "completed" } " and new note stamps."
                    }
                }
                row {
                    "section_order",
                    "[queue, archive, horizon]",
                    "Order of the three top-level lists."
                }
                row { "indent", "2", "Row indentation under each list key." }
                row {
                    "archive_order",
                    "newest_first",
                    { "Whether " code { "fmt" } " sorts archive rows or preserves file order." }
                }
                row {
                    "row_spacing",
                    "as_written",
                    {
                        "Keep one blank line between rows (" code { "blank_line" }
                        ") or preserve existing spacing."
                    }
                }
                row {
                    "normalize_on_write",
                    "false",
                    "Normalize the whole file on every verb or only touched lines."
                }
                row {
                    "list_items",
                    "line",
                    {
                        "Single-line items (" code { "line" }
                        ") or literal " code { "|-" } " blocks when containing newlines ("
                        code { "auto" } ")."
                    }
                }
                row {
                    "quotes",
                    "auto",
                    {
                        "Quote style when plain YAML is invalid: " code { "auto" } ", "
                        code { "single" } ", or " code { "double" } "."
                    }
                }
            }
            p {
                code { "qctl fmt" } " rewrites the ledger into its declared style without adding keys or altering values. "
                code { "qctl fmt --check" }
                " exits non-zero and prints differing lines without writing, suitable for hooks. Changing "
                code { "timezone" } " never rewrites existing timestamps."
            }
        },
    )
    .alias("fmt")
    .alias("timezone")
    .keyword("quotes")
}

/// Binding task `plan:` paths to `openspec/changes/` and running
/// `close-from-openspec`.
pub(super) fn openspec() -> SkillTopic {
    SkillTopic::new(
        const { TopicSlug::from_static("openspec") },
        "Binding task plan: paths to openspec/changes/ and running close-from-openspec",
        doc! {
            p {
                "A row names an OpenSpec change only through its " code { "plan:" }
                " path under " code { "openspec/changes/<name>/" } " or "
                code { "openspec/changes/archive/<YYYY-MM-DD>-<name>/" }
                ". Mentions in notes do not bind a change. One change may serve several rows; each row names at most one."
            }
            section("Checks beside openspec/") {
                ol {
                    li {
                        "A finished row whose change is still open, unless another queued or horizon row still names it or the row sets "
                        code { "keep_change_open" } "."
                    }
                    li {
                        "A " code { "plan:" }
                        " path pointing at a change since archived, reporting the archive folder and fix command."
                    }
                    li { "An open change that no row's " code { "plan:" } " names." }
                }
            }
            section("Archiving and syncing") {
                ul {
                    li {
                        "No flag disables OpenSpec checks. " code { "qctl archive" }
                        " refuses the last queued row of an open change unless you archive the change first or pass "
                        code { "-K/--keep-change-open REASON" } ". " code { "close-from-git" }
                        " leaves such rows queued and reports them refused."
                    }
                    li {
                        "After " code { "openspec archive" } ", run "
                        code { "qctl close-from-openspec" }
                        " to archive queued rows whose change moved (recording the archive folder as evidence) and repoint every referencing "
                        code { "plan:" } " path."
                    }
                    li {
                        code { "close-from-openspec" } " refuses while " code { "active" }
                        " names a row it would archive, leaves horizon rows and doubly-archived changes alone, and never invokes "
                        code { "openspec" } " directly."
                    }
                }
            }
        },
    )
    .alias("plans")
    .keyword("archive")
}

/// Full mutation walkthrough: add, start, archive, park, promote, edit, and
/// hooks.
pub(super) fn workflow() -> SkillTopic {
    SkillTopic::new(
        const { TopicSlug::from_static("workflow") },
        "Full mutation walkthrough: add, start, archive, park, promote, edit, hooks, and stop conditions",
        doc! {
            ol {
                li {
                    "Run " code { "qctl status" } " then " code { "qctl check" }
                    " before any mutation."
                }
                li {
                    code { "qctl add" } " appends a queued row and prints its new id. Repeatable "
                    code { "-n/--note" } ", " code { "-b/--blocked-by" } ", "
                    code { "-l/--plan" } " (must exist next to the ledger), and "
                    code { "-L/--link" } " set optional fields. " code { "-A/--after ID" }
                    " and " code { "-B/--before ID" }
                    " control placement; blockers must sit earlier in the queue. "
                    code { "-H/--horizon -r REASON -O OPEN" } " adds a horizon row instead."
                }
                li {
                    code { "qctl start ID" } " requires an unblocked queued id and makes it "
                    code { "queue[0]" } " and " code { "active" }
                    ". When the row carries " code { "patch:" }
                    ", select that forkctl patch before editing."
                }
                li {
                    code { "qctl archive ID -e EVIDENCE" }
                    " moves a queued row to archive (" code { "-d dropped" }
                    " for dropped work) and removes the id from every " code { "blocked_by" }
                    ". " code { "qctl close-from-git" } " archives rows closed by "
                    code { "Closes PREFIX-NNN" } " or " code { "Completes: PREFIX-NNN" }
                    " commit-body trailers (" code { "-r/--range" } " or "
                    code { "-u/--pre-push" }
                    "); it exits non-zero after writing so the update can be committed without amending."
                }
                li {
                    code { "qctl hook install" } " prints the "
                    code { "mise run q close-from-git" } " snippet for "
                    code { "lefthook.yml" }
                    " (exiting non-zero until configured; never edits Lefthook config), or installs "
                    code { ".git/hooks/pre-push" } " (" code { "-F/--force" }
                    " overwrites the git hook only)."
                }
                li {
                    code { "qctl park ID -r REASON -O OPEN" }
                    " demotes a queued row onto horizon (dropping " code { "acceptance" }
                    " and " code { "blocked_by" } ", refusing if another queued row depends on it, and nulling "
                    code { "active" } " if parked). " code { "qctl promote ID -a '...'" }
                    " moves a horizon row to the queue tail without making it active."
                }
                li {
                    code { "qctl edit ID" } " replaces scalars (" code { "-t/-s/-o" } ", "
                    code { "-r/-O" } ", " code { "-P/-l" } ", " code { "-U/--unset patch|plan" }
                    "), appends list entries (" code { "-a/-n/-L/-b/-e" } "), removes via "
                    code { "-x/--remove field:index|exact-text" } " (" code { "note" } ", "
                    code { "acceptance" } ", " code { "link" } ", " code { "blocked-by" } ", "
                    code { "evidence" } "), reorders notes (" code { "-R 3,1,2" }
                    "), and repositions queued rows ("
                    code { "-p front|back|before:ID|after:ID" }
                    "). Archived rows accept only plan, note, evidence, and link edits; "
                    code { "id" } " and " code { "completed" } " are immutable."
                }
            }
            p {
                "Mutating verbs edit only touched lines so comments, blank lines, folded scalars, and inline lists survive."
            }
        },
    )
    .alias("mutate")
    .keyword("hooks")
    .keyword("trailers")
}

/// Sources of truth, output formats (`pretty`, `tsv`, `json`), and `QCTL_*` env
/// vars.
pub(super) fn output() -> SkillTopic {
    SkillTopic::new(
        const { TopicSlug::from_static("output") },
        "Sources of truth, output formats (pretty, tsv, json), and QCTL_* environment bindings",
        doc! {
            section("Sources of truth") {
                ul {
                    li {
                        code { "tasks.yaml" }
                        " is the durable queue, archive, and horizon. " code { "$schema" }
                        " points to a pinned qctl release URL; do not vendor "
                        code { "tasks.schema.json" } "."
                    }
                    li {
                        code { "qctl check" }
                        " validates the embedded schema, dependency graph, git trailers (failing if git cannot run; use "
                        code { "--no-git" } " only for scratch ledgers outside a repo), and sibling "
                        code { "openspec/" } " state."
                    }
                    li {
                        code { "qctl skill" } ", " code { "qctl describe" } ", and "
                        code { "--help" } " are the installed-version contract."
                    }
                }
            }
            section("Output formats and environment") {
                ul {
                    li {
                        "Human output is " code { "pretty" } " on a TTY and " code { "tsv" }
                        " when piped; pass " code { "--format pretty" } " or "
                        code { "QCTL_FORMAT=pretty" } " to force tables when piped, and "
                        code { "--color never" } " or " code { "--no-color" } " to strip ANSI."
                    }
                    li {
                        code { "--format json" } " (or " code { "--json" }
                        ") writes one uncolored JSON report to stdout (errors write JSON to stderr and leave stdout empty). "
                        code { "status --json" } " emits full ledger state; "
                        code { "check --json" } " emits a " code { "problems" } " array."
                    }
                    li {
                        code { "--quiet" } " suppresses successful human output only. "
                        code { "-f" } " is " code { "--file" } " (format has no " code { "-f" }
                        "), and " code { "fmt -c" } " is " code { "--check" }
                        " (color has no " code { "-c" } ")."
                    }
                    li {
                        "Every long flag also reads " code { "QCTL_<LONG>" } " (such as "
                        code { "QCTL_FILE" } " or " code { "QCTL_FORMAT" }
                        "); CLI flags override environment variables, and empty variables count as unset."
                    }
                }
            }
        },
    )
    .alias("sources")
    .keyword("json")
    .keyword("env")
}

/// Passing structured YAML or JSON arguments via `--input` and
/// `--input-format`.
pub(super) fn input() -> SkillTopic {
    SkillTopic::new(
        const { TopicSlug::from_static("input") },
        "Passing structured YAML or JSON arguments via --input and --input-format",
        doc! {
            p {
                "Every command accepts " code { "--input FILE" } " (or " code { "--input -" }
                " for stdin) and " code { "--input-format yaml|json" }
                " (required for stdin; inferred from file extension otherwise). They also read "
                code { "QCTL_INPUT" } " and " code { "QCTL_INPUT_FORMAT" } "."
            }
            p {
                "Keys match long option names and positional ids (" code { "title" } ", "
                code { "acceptance" } ", " code { "note" } ", " code { "blocked-by" } ", "
                code { "id" }
                "), and YAML lists supply repeated flags. Precedence is CLI over environment over input document over default; unknown keys fail with file and line."
            }
            code("yaml") {
                indoc! {"
                    title: Document the schema
                    scope: docs
                    outcome: Readers can verify every row field.
                    acceptance:
                      - The schema page names every row field.
                    note:
                      - The type definitions are authoritative.
                "}
            }
            p {
                "Run " code { "qctl add --input row.yaml" } " to add a row, or "
                code { "qctl edit ID --input edit.yaml" } " to edit one."
            }
        },
    )
    .alias("document")
    .keyword("yaml")
}
