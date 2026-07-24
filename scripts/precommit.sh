#!/usr/bin/env bash
# scripts/precommit.sh — the orchestrator.
#
# Run from .git/hooks/pre-commit (installed via scripts/install-hook.sh)
# or directly: `bash scripts/precommit.sh`.
#
# Each check is its own script under scripts/lib/. Failures from any
# check fail the orchestrator (fail-closed per AGENTS.md axiom).
#
# Override behavior:
#   SKIP_CHECKS=cargo,docs   — skip those checks by name
#   GATE_TDD=warn|off        — relax the TDD vertical-slice rule
#
# Exit codes:
#   0  — clean
#   1  — at least one check failed (commit is blocked)
#   2  — orchestrator error (missing dependency, etc.)

set -e

PRECOMMIT_ROOT="$(git rev-parse --show-toplevel)"
SCRIPTS_DIR="${PRECOMMIT_ROOT}/abp/scripts"

# Reset the run-report.
mkdir -p "${PRECOMMIT_ROOT}/.precommit"
: > "${PRECOMMIT_ROOT}/.precommit/last-run.log"

CHECKS=(
    "check-cargo.sh"
    "check-comments.sh"
    "check-tests-real.sh"
    "check-tdd.sh"
    "check-drift.sh"
)

overall_status=0
for check in "${CHECKS[@]}"; do
    set +e
    bash "${SCRIPTS_DIR}/lib/${check}"
    status=$?
    set -e
    [ "${status}" -eq 0 ] && continue
    overall_status=${status}
done

if [ "${overall_status}" -ne 0 ]; then
    printf "\nprecommit FAILED. See %s/.precommit/last-run.log for details.\n" "${PRECOMMIT_ROOT}"
fi
exit "${overall_status}"
