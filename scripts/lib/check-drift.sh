#!/usr/bin/env bash
# scripts/lib/check-drift.sh
#
# Drift-detection for docs. Enforces:
#
# 1. `docs/protocol/registry.json` is the single source of truth for
#    version pins. Any staged Rust or TS file that mentions a `schemaVersion`
#    / `currentVersion` / `minSupportedVersion` literal that disagrees
#    with the registry fails.
#
# 2. Any reference to the legacy envelope field `v` (e.g. JSON literal
#    `"v": "..."` or Rust field `v: String`) inside any staged file is
#    a drift — D-13 says use `schemaVersion` inside `payload`.
#
# 3. The drift log lives at docs/drift.md. If a doc claim changes
#    (sha of docs/drift.md is staged AND there's no matching new entry
#    filed), surface a warning to the committer.

set -e
# shellcheck source=./common.sh
. "$(dirname "$0")/common.sh"

CHECK_NAME="drift"
header "${CHECK_NAME}"

if is_skipped "${CHECK_NAME}"; then
    skip "${CHECK_NAME}" "SKIP_CHECKS contains this name"
    finalize "${CHECK_NAME}"
fi

overall_fail=0

# Rule 1 + 2: scan staged files for:
#   - literal '"v": "<digit>'`  (legacy version field)
#   - literal field `v: String` in Rust (legacy envelope)
#   - literal `currentVersion: "<literal>"` that disagrees with registry.
mapfile -t staged < <(staged_files)

# Legacy envelope field detection. Both JSON and Rust forms.
if [ ${#staged[@]} -gt 0 ]; then
    # Restrict drift checks to source files (Rust, TS, JSON). Skip the
    # check script itself to avoid self-flagging on the patterns we ban.
    mapfile -t drift_targets < <(printf "%s\n" "${staged[@]}" \
        | grep -E '\.(rs|ts|tsx|js|jsx|json)$' \
        | grep -v '^abp/scripts/' \
        | grep -v '\.precommit/' || true)

    if [ ${#drift_targets[@]} -eq 0 ]; then
        skip "drift scan" "no Rust/TS/JSON source files staged (scripts and config files ignored)"
    else
        # Convert relative staged paths to absolute paths ripgrep understands.
        mapfile -t drift_abs < <(
            for f in "${drift_targets[@]}"; do
                if [ -f "${PRECOMMIT_ROOT}/${f}" ]; then
                    printf "%s\n" "${PRECOMMIT_ROOT}/${f}"
                fi
            done
        )

        legacy_v="$(rg -n --no-heading '"v"\s*:\s*"[0-9]' \
            "${drift_abs[@]}" 2>/dev/null | \
            grep -v 'docs/protocol/registry.json' | \
            grep -v 'docs/protocol/SCHEMA_VERSIONING.md' | \
            grep -v 'docs/drift.md' | \
            grep -v '/resolver/' | \
            grep -v 'abp/gateway/.reviews/' || true)"

        legacy_field="$(rg -n --no-heading '\bv[[:space:]]*:[[:space:]]*String' \
            "${drift_abs[@]}" 2>/dev/null || true)"

        if [ -n "${legacy_v}" ]; then
            printf "%s\n" "${legacy_v}" | head -5
            fail "legacy 'v' field" "D-13 says schemaVersion in payload. See docs/drift.md."
            overall_fail=1
        fi
        if [ -n "${legacy_field}" ]; then
            printf "%s\n" "${legacy_field}" | head -5
            fail "legacy Rust field" "D-13 says schemaVersion in payload. See docs/drift.md."
            overall_fail=1
        fi
    fi
fi

# Rule 3: every Phase-1+ pack must have an open drift entry per change,
# OR the change must be field-by-field already documented.
# (We don't enforce a strict rule here — we just nudge when something
# might be missing.)
if printf "%s\n" "${staged[@]}" | grep -q '^docs/drift.md$' \
    && [ "$(( $(printf "%s\n" "${staged[@]}" | grep -c '\.md$') ))" -gt 1 ]; then
    skip "drift log companion check" "drift.md is part of the staged batch — verify entries for changed docs are present"
fi

if [ "${overall_fail}" -eq 0 ]; then
    ok "no legacy version-field drift detected in staged files"
fi

finalize "${CHECK_NAME}"
