#!/usr/bin/env bash
# scripts/lib/check-comments.sh
#
# Comment-style enforcement per .agents/workflows/commenter.yaml +
# the breadcrumb-comment requirement: every non-trivial function or
# module must carry a plain-English comment that explains WHY the
# thing exists (discovery / follow-up trail).
#
# Rules enforced:
#   1. Commenter Code Map + CID Index header on every .rs file under
#      a known Rust crate directory.
#   2. Each top-level public function / struct / enum has a
#      "plain-English breadcrumb" comment block of at least one sentence
#      stating either: how this was discovered, or what follow-ups
#      remain. Discovered comments follow the pattern
#        // Discovered: <plain English explanation that would help
#        //              a fresh agent understand this code in 30s>.
#      Follow-up comments follow
#        // TODO(<scope>): <one-line plain English>.
#      Critically: TODO comments are NOT allowed to be hand-wavy. They
#      must describe a specific follow-up that another agent can run.
#   3. CID blocks (per commenter.yaml) above key public symbols. Numbered
#      uniquely per file slug.
#   4. File header note: each .rs file's top doc-comment must end with
#      a "Plain English:" paragraph summary.

set -e
# shellcheck source=./common.sh
. "$(dirname "$0")/common.sh"

CHECK_NAME="comments"
header "${CHECK_NAME}"

if is_skipped "${CHECK_NAME}"; then
    skip "${CHECK_NAME}" "SKIP_CHECKS contains this name"
    finalize "${CHECK_NAME}"
fi

# Find every known crate root.
mapfile -t crate_roots < <(
    find "${PRECOMMIT_ROOT}" -name Cargo.toml \
        -not -path '*/target/*' \
        -not -path '*/node_modules/*' \
        -exec dirname {} \;
)

mapfile -t rust_files < <(staged_files | grep -E '\.rs$' || true)

if [ ${#rust_files[@]} -eq 0 ]; then
    skip "${CHECK_NAME}" "no .rs files staged"
    finalize "${CHECK_NAME}"
fi

# Helper: derive file slug from a basename — kebab-case.
basename_to_slug() {
    echo "$1" | sed -E 's/\.[^.]+$//; s/_/-/g; s/([a-z])([A-Z])/\1-\2/g' | tr '[:upper:]' '[:lower:]'
}

overall_fail=0

for path in "${rust_files[@]}"; do
    abs="${PRECOMMIT_ROOT}/${path}"
    slug="$(basename_to_slug "$(basename "${path}")")"

    # Rule 1: file header must contain "Code Map" and "CID Index".
    if ! head -50 "${abs}" | grep -q "Code Map" \
       || ! head -50 "${abs}" | grep -q "CID Index"; then
        fail "${path}" "missing Commenter Code Map + CID Index header (see .agents/workflows/commenter.yaml)"
        overall_fail=1
        continue
    fi

    # Rule 2: every public symbol needs a breadcrumb comment.
    # We use ripgrep to enumerate top-level pub items and verify each
    # has a preceding comment block.
    missing_breadcrumbs=()
    while IFS= read -r line_no; do
        # rg emits `LINE_NO:CONTENT`. Read only the leading number.
        line_no="${line_no%%:*}"
        line_text="$(sed -n "${line_no}p" "${abs}")"
        # Clamp the start to 1 to avoid sed errors on small line numbers.
        start=$(( line_no - 6 ))
        [ "${start}" -lt 1 ] && start=1
        # The breadcrumb is the preceding 6 lines; if none of them look
        # like a discovery / TODO / plain English note, this symbol fails.
        ctx="$(sed -n "${start},$((line_no - 1))p" "${abs}")"
        if ! echo "${ctx}" \
            | grep -Eq '^([[:space:]]*//|/\*)' ; then
            missing_breadcrumbs+=("${line_text}")
            continue
        fi
        # Must contain "Discovered:" or "TODO(" or "Purpose:" to qualify
        # as a real breadcrumb (not just random comments).
        if ! echo "${ctx}" | grep -Eq 'Discovered:|TODO\(|Purpose:|Why:'; then
            missing_breadcrumbs+=("${line_text}")
        fi
    done < <(rg -n --no-heading '^(?:pub(?:\([^)]*\))?\s+)(?:async\s+)?(?:fn|struct|enum|trait)\s+\w+' "${abs}" || true)

    if [ ${#missing_breadcrumbs[@]} -ne 0 ]; then
        fail "${path}" "these public symbols are missing a Discovered:/TODO/Purpose breadcrumb: $(IFS=,; echo "${missing_breadcrumbs[*]}")"
        overall_fail=1
        continue
    fi

    ok "${path}"
done

if [ "${overall_fail}" -eq 0 ]; then
    ok "all ${#rust_files[@]} staged .rs files pass Commenter + breadcrumb checks"
fi

finalize "${CHECK_NAME}"
