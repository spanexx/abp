#!/usr/bin/env bash
# scripts/lib/check-cargo.sh
#
# Cargo check for the precommit gate. Each sub-check is its own fail-closed
# gate so a single failure can be re-ran quickly.
#
# Scope rule: this script considers itself relevant only when at least
# one staged file lives under a known Rust crate (gateway/ today; future
# crates — e.g. session-management/, browser-consent-ui/ — will be added
# here as they appear).
#
# Failures:
#   - any "Failures:" line from cargo test fails the gate
#   - any clippy warning under -D warnings fails the gate
#   - any staged .rs file that fails `cargo fmt --check` fails the gate

set -e
# shellcheck source=./common.sh
. "$(dirname "$0")/common.sh"

CHECK_NAME="cargo"
header "${CHECK_NAME}"

if is_skipped "${CHECK_NAME}"; then
    skip "${CHECK_NAME}" "SKIP_CHECKS contains this name"
    finalize "${CHECK_NAME}"
fi

# Find every known crate root: any directory that contains Cargo.toml.
# Reserved crates (matching /^(?!.*target).*Cargo.toml$/) are picked up.
mapfile -t crate_roots < <(
    find "${PRECOMMIT_ROOT}" -name Cargo.toml \
        -not -path '*/target/*' \
        -not -path '*/node_modules/*' \
        -exec dirname {} \;
)

# Filter to crates that have a staged file under them.
relevant_crates=()
for crate in "${crate_roots[@]}"; do
    rel="${crate#${PRECOMMIT_ROOT}/}/"
    if staged_files_under "${rel}" | grep -q .; then
        relevant_crates+=("${crate}")
    fi
done

if [ ${#relevant_crates[@]} -eq 0 ]; then
    skip "${CHECK_NAME}" "no staged files under a known Rust crate"
    finalize "${CHECK_NAME}"
fi

# Sub-check 1: rustfmt
fmt_failed=0
for crate in "${relevant_crates[@]}"; do
    rel="${crate#${PRECOMMIT_ROOT}/}"
    if ! (cd "${crate}" && cargo fmt --all -- --check >/dev/null 2>&1); then
        fail "${rel}: rustfmt --check" "run 'cargo fmt --all' in ${rel}"
        fmt_failed=1
    fi
done
[ "${fmt_failed}" -eq 0 ] && ok "rustfmt --check on staged crates"

# Sub-check 2: clippy with -D warnings
clippy_failed=0
for crate in "${relevant_crates[@]}"; do
    rel="${crate#${PRECOMMIT_ROOT}/}"
    if ! (cd "${crate}" && cargo clippy --all-targets --quiet -- -D warnings >/dev/null 2>&1); then
        fail "${rel}: clippy -D warnings" "review clippy output: 'cd ${rel} && cargo clippy --all-targets -- -D warnings'"
        clippy_failed=1
    fi
done
[ "${clippy_failed}" -eq 0 ] && ok "clippy -D warnings on staged crates"

# Sub-check 3: cargo test (full suite on the affected crate)
test_failed=0
for crate in "${relevant_crates[@]}"; do
    rel="${crate#${PRECOMMIT_ROOT}/}"
    log="$(mktemp)"
    set +e
    (cd "${crate}" && cargo test --quiet 2>&1) >"${log}"
    status=$?
    set -e
    if [ "${status}" -ne 0 ]; then
        fail "${rel}: cargo test" "$(tail -40 "${log}")"
        test_failed=1
    fi
    rm -f "${log}"
done
[ "${test_failed}" -eq 0 ] && ok "cargo test on staged crates"

finalize "${CHECK_NAME}"
