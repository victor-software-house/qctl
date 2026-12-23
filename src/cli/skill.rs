//! Progressive `SKILL.md` declaration for `qctl`.

mod topics;

use ctl_core::prelude::*;

/// Builds the three-tier progressive skill document served by `qctl skill`.
pub(crate) fn doc() -> SkillDoc {
    skill! {
        description: "Operate qctl in-repo YAML work queues: status, check, add, start, archive, park, promote, edit, show, and fmt. Use when a repository has tasks.yaml, mise run q, horizon research/evaluation rows, or when adding, parking, or editing a ledger row instead of editing tasks.yaml by hand.",
        license: "MIT",
        compatibility: "Requires a qctl binary; a repository-mounted mise `q` task may provision an exact version.",
        allowed_tools: ["Bash(qctl:*)"],

        section("Core rules") {
            ul {
                li {
                    "Treat " code("qctl") " as the policy owner for " code("tasks.yaml")
                    ". Do not reimplement validation with a copied Ajv test and do not vendor "
                    code("tasks.schema.json") "."
                }
                li {
                    "Use the repository-mounted " code("mise run q <verb>")
                    " task when present; otherwise invoke " code("qctl") " directly. Never run "
                    code("mise run q --") "."
                }
                li {
                    "Run " code("qctl status") " then " code("qctl check")
                    " before mutating a ledger."
                }
                li {
                    "Prefer verbs over hand edits: do not splice a new " code("- id:")
                    " into " code("tasks.yaml") ". " code("add") " creates queue rows, "
                    code("add --horizon") " creates horizon rows, " code("park")
                    " demotes queue to horizon, " code("archive")
                    " strips the closed id from every " code("blocked_by") ", and "
                    code("edit") " updates existing rows."
                }
                li {
                    "Stop and ask when a task has no short-term start condition (use "
                    code("horizon") "), when " code("active")
                    " would name a horizon id, or when installed " code("--help")
                    " differs from remembered syntax."
                }
            }
        }

        commands_slot;

        examples {
            "Inspect active task and queue" => "mise run q status",
            "Validate schema, graph, git trailers, and OpenSpec sync" => "mise run q check",
            "Add a queued task" => "mise run q add -t 'Document schema' -s docs -o 'Every row field is documented.' -a 'The schema page lists every row field.'",
            "Archive a finished task with evidence" => "mise run q archive QCTL-001 -e 'Shipped in PR #1.'",
        }

        topics [
            topics::lists(),
            topics::style(),
            topics::openspec(),
            topics::workflow(),
            topics::output(),
            topics::input(),
        ]
    }
}
