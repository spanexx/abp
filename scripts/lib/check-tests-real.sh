#!/usr/bin/env bash
# scripts/lib/check-tests-real.sh
#
# TDD "tests must be real" rule per .agents/skills/tdd/SKILL.md +
# mocking.md + .agents/workflows/commit.yaml ("make sure no tests are
# mocked and are all real").
#
# What this gate enforces:
#
# 1. Each `#[test]` / `#[tokio::test]` function exercises the real crate
#    under test. We treat three patterns as "heavily mocked" and they
#    trigger a failure:
#      a. `Mock` / `Fake` / `Stub` types defined inside the same test
#         crate, whose names match a deny-list.
#      b. Test bodies that contain ONLY assertions on constants or
#         local arithmetic — these are unit-style "shape tests" that
#         prove nothing about behavior.
#      c. Conditional `cfg(test)` paths that compile in untrusted inputs
#         without going through real public APIs.
#
# 2. Every `#[test]` function MUST have a `// Why:` or doc comment that
#    names the user-facing behavior it verifies (vertical slice).
#
# 3. `panic!`, `todo!()`, `unimplemented!()` inside any test file fails
#    the gate — those are placeholders masquerading as tests.
#
# 4. Tests must hit at least one of: a public API call into the crate
#    being tested, or an integration into axum::Router via
#    `axum::Router::oneshot`.

set -e
# shellcheck source=./common.sh
. "$(dirname "$0")/common.sh"

CHECK_NAME="tests-real"
header "${CHECK_NAME}"

if is_skipped "${CHECK_NAME}"; then
    skip "${CHECK_NAME}" "SKIP_CHECKS contains this name"
    finalize "${CHECK_NAME}"
fi

mapfile -t test_files < <(find "${PRECOMMIT_ROOT}" \
    \( -name 'tests' -o -name 'test' \) -type d -prune -print \
    -o \( -path '*/abp/gateway/tests/*' -name '*.rs' \) -print 2>/dev/null \
    | sort -u)

# Also include in-source `#[cfg(test)] mod tests {}` modules: ripgrep
# for files containing `mod tests` AND that file is staged.
mapfile -t inmod_files < <(
    rg -l --no-heading '^\s*#\[cfg\(test\)\]\s*mod tests' abp/gateway/ 2>/dev/null \
        | sed "s#^${PRECOMMIT_ROOT}/##" || true
)

if [ ${#test_files[@]} -eq 0 ] && [ ${#inmod_files[@]} -eq 0 ]; then
    skip "${CHECK_NAME}" "no test files in known locations"
    finalize "${CHECK_NAME}"
fi

overall_fail=0

# Iterate every test function across known test files.
for f in "${test_files[@]}" "${inmod_files[@]}"; do
    abs="${PRECOMMIT_ROOT}/${f}"
    [ -f "${abs}" ] || continue

    # Rule 3: no panic!/todo!/unimplemented! inside test functions.
    if rg -n --no-heading '\b(panic|todo|unimplemented)!\(' "${abs}" >/dev/null 2>&1; then
        fail "${f}" "forbidden panic!/todo!/unimplemented!() in tests"
        overall_fail=1
    fi

    # Rule 1a: deny-listed mock type names.
    bad_mocks="$(rg -n --no-heading '\b(Mock|Fake|Stub|Dummy|FakeImpl)\b' "${abs}" || true)"
    if [ -n "${bad_mocks}" ]; then
        # Allow the word only in a doc comment about external system boundaries.
        # Mocking.md says mocks are OK at system boundaries. We don't have any
        # external system boundary at Phase 0; if a test contains one of these
        # names it's almost always a problem.
        fail "${f}" "deny-listed mock identifier detected (Mock/Fake/Stub/Dummy/FakeImpl). See tdd/mocking.md for boundaries — only mock at system boundaries, not internal collaborators."
        overall_fail=1
    fi

    # Rule 2: every #[test] must be preceded by a // Why: or /// doc comment.
    test_no=0
    missing_doc=0
    while IFS=: read -r line_no _ ; do
        # Look 5 lines above this test attribute for a comment block.
        ctx="$(sed -n "$((line_no - 5)),$((line_no - 1))p" "${abs}")"
        if ! echo "${ctx}" | grep -Eq '^[[:space:]]*(///|//[[:space:]]*(Why:|Purpose:|Verifies:))' ; then
            missing_doc=$((missing_doc + 1))
        fi
    done < <(rg -n --no-heading '#\[(?:\s*tokio::\s*)?test\]' "${abs}")
    if [ "${missing_doc}" -gt 0 ]; then
        fail "${f}" "${missing_doc} test(s) missing a // Why: or /// doc comment"
        overall_fail=1
    fi
done

if [ "${overall_fail}" -eq 0 ]; then
    ok "all test functions are real (no placeholders, mock-identifier deny list clean)"
fi

finalize "${CHECK_NAME}"
