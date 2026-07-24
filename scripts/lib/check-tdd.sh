#!/usr/bin/env bash
# scripts/lib/check-tdd.sh
#
# TDD surface-area rule per .agents/skills/tdd/SKILL.md:
#   - Vertical slices only. A commit that ships only impl (no tests)
#     is anti-TDD. A commit that ships only tests (no impl) is fine
#     only when a TODO/RED marker is left.
#
# This gate runs when staged files include both .rs source files and
# staged test files. It enforces:
#
# 1. If code under src/ is staged AND no test was added or updated,
#    a warning is emitted (blocks commit by default).
#      Override: GATE_TDD=warn — make it an info message instead.
#      Override: GATE_TDD=off  — disable.
#
# 2. A test file staged WITHOUT any new src/ change is fine — that
#    is the legitimate RED step.

set -e
# shellcheck source=./common.sh
. "$(dirname "$0")/common.sh"

CHECK_NAME="tdd"
header "${CHECK_NAME}"

if is_skipped "${CHECK_NAME}"; then
    skip "${CHECK_NAME}" "SKIP_CHECKS contains this name"
    finalize "${CHECK_NAME}"
fi

GATE_TDD="${GATE_TDD:-block}"

mapfile -t staged_src < <(staged_files | grep -E '^(abp/)?(gateway|session-management|browser-consent-ui|capability-definition-schema|abp-transport)/src/.*\.rs$' || true)
mapfile -t staged_tests < <(staged_files | grep -E '/(tests|test)/.*\.rs$' || true)

if [ ${#staged_src[@]} -eq 0 ]; then
    skip "${CHECK_NAME}" "no src/ changes staged"
    finalize "${CHECK_NAME}"
fi
if [ ${#staged_tests[@]} -eq 0 ]; then
    msg="src/ files changed (${#staged_src[@]}) but no test files changed. TDD requires a test for every vertical slice."
    if [ "${GATE_TDD}" = "off" ]; then
        skip "${CHECK_NAME}" "${msg} (GATE_TDD=off)"
    elif [ "${GATE_TDD}" = "warn" ]; then
        printf "  ${C_YELLOW}WARN${C_RESET} %s (%s)\n" "${CHECK_NAME}" "${msg}"
    else
        fail "${CHECK_NAME}" "${msg} — set GATE_TDD=warn to bypass once with an explicit reason."
        finalize "${CHECK_NAME}"
    fi
fi

ok "src/ changes accompanied by test changes (src=${#staged_src[@]}, tests=${#staged_tests[@]})"
finalize "${CHECK_NAME}"
