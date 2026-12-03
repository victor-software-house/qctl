#!/usr/bin/env bash
#MISE description="Build qctl for a target and attach the ledger schema; verctl's asset job runs it"
#MISE dir="{{config_root}}"
#USAGE arg "<triple>" help="The Rust target triple verctl builds"
# assets.build in .ctl/ver.yaml: the stock build, and the ledger schema
# attached to the Release from the linux-x64 build only, so one job uploads it.
# A rerun replaces it.
set -euo pipefail
triple="${usage_triple:?}"
cargo build --release --locked --target "${triple}"
if [ "${VERCTL_UPLOAD:-}" = true ]; then
  if [ "${triple}" = x86_64-unknown-linux-gnu ]; then
    gh release upload "${VERCTL_TAG}" schema/tasks.schema.json --clobber --repo "${GITHUB_REPOSITORY}"
  fi
fi
