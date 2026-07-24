#!/usr/bin/env bash
# scripts/lib/common.sh — helpers shared by every precommit check.

# Resolve the workspace root (parent of `scripts/`).
# Uses git so the script works regardless of where it's invoked from.
PRECOMMIT_ROOT="$(git rev-parse --show-toplevel)"

# Where failures are recorded as a unified report.
PRECOMMIT_REPORT_DIR="${PRECOMMIT_ROOT}/.precommit"
mkdir -p "${PRECOMMIT_REPORT_DIR}"

# Colors (only when output is a tty).
if [ -t 1 ]; then
    C_RED=$'\033[0;31m'
    C_GREEN=$'\033[0;32m'
    C_YELLOW=$'\033[0;33m'
    C_BOLD=$'\033[1m'
    C_RESET=$'\033[0m'
else
    C_RED=""; C_GREEN=""; C_YELLOW=""; C_BOLD=""; C_RESET=""
fi

# Counters.
PRECOMMIT_FAILS=0
PRECOMMIT_PASSES=0
PRECOMMIT_SKIPS=0

# Log a check's header.
# Args: <name>
header() {
    printf "\n${C_BOLD}== precommit: %s ==${C_RESET}\n" "$1"
}

# Log a passing sub-check.
# Args: <name>
ok() {
    printf "  ${C_GREEN}OK${C_RESET}   %s\n" "$1"
    PRECOMMIT_PASSES=$((PRECOMMIT_PASSES + 1))
}

# Log a failing sub-check. Increments failure counter and appends to report.
# Args: <name>  <message>
fail() {
    printf "  ${C_RED}FAIL${C_RESET} %s\n" "$1"
    printf "       %s\n" "$2"
    echo "[$(date -u +%H:%M:%SZ)] FAIL $1 — $2" >> "${PRECOMMIT_REPORT_DIR}/last-run.log"
    PRECOMMIT_FAILS=$((PRECOMMIT_FAILS + 1))
}

# Log a skipped sub-check.
# Args: <name>  <reason>
skip() {
    printf "  ${C_YELLOW}SKIP${C_RESET} %s (%s)\n" "$1" "$2"
    PRECOMMIT_SKIPS=$((PRECOMMIT_SKIPS + 1))
}

# Print a final summary and exit non-zero if any check failed.
# Args: <check-name>
finalize() {
    printf "\n${C_BOLD}== summary: %s ==${C_RESET}\n" "$1"
    printf "  pass: %d   fail: %d   skip: %d\n" \
        "${PRECOMMIT_PASSES}" "${PRECOMMIT_FAILS}" "${PRECOMMIT_SKIPS}"
    if [ "${PRECOMMIT_FAILS}" -gt 0 ]; then
        printf "${C_RED}FAIL-CLOSED — commit blocked.${C_RESET}\n"
        exit 1
    fi
    printf "${C_GREEN}PASS — commit may proceed.${C_RESET}\n"
    exit 0
}

# Determine whether the current invocation should skip a given check.
# Honors SKIP_CHECKS env (comma-separated list).
# Args: <check-name>
is_skipped() {
    if [ -z "${SKIP_CHECKS:-}" ]; then
        return 1
    fi
    case ",${SKIP_CHECKS}," in
        *",$1,"*) return 0 ;;
        *) return 1 ;;
    esac
}

# List every file currently staged in git (porcelain v1, names only).
staged_files() {
    git diff --cached --name-only --diff-filter=ACMRT 2>/dev/null
}

# Filter a staged-file list to those matching a path prefix.
# Args: <prefix>
staged_files_under() {
    staged_files | grep -E "^${1}" || true
}

# Filter a staged-file list to those ending in a suffix.
# Args: <suffix>
staged_files_with_suffix() {
    staged_files | grep -E "\\.${1}\$" || true
}
