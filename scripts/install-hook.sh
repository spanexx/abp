#!/usr/bin/env bash
# scripts/install-hook.sh — install or remove the git pre-commit hook.
#
# Usage:
#   bash scripts/install-hook.sh            # install
#   bash scripts/install-hook.sh --uninstall # remove

set -e
PRECOMMIT_ROOT="$(git rev-parse --show-toplevel)"
HOOK="${PRECOMMIT_ROOT}/.git/hooks/pre-commit"

uninstall() {
    if [ -L "${HOOK}" ] || [ -f "${HOOK}" ]; then
        rm -f "${HOOK}"
        echo "Removed pre-commit hook at ${HOOK}"
    else
        echo "No pre-commit hook installed at ${HOOK}"
    fi
}

install() {
    if [ -e "${HOOK}" ]; then
        echo "Refusing to overwrite existing pre-commit hook at ${HOOK}"
        echo "Move it aside first or run with --uninstall."
        exit 2
    fi
    cat > "${HOOK}" <<EOF
#!/usr/bin/env bash
# Auto-installed by scripts/install-hook.sh.
# Edit scripts/precommit.sh — not this file.
exec bash "${PRECOMMIT_ROOT}/abp/scripts/precommit.sh"
EOF
    chmod +x "${HOOK}"
    echo "Installed pre-commit hook at ${HOOK}"
}

case "${1:-}" in
    --uninstall) uninstall ;;
    "") install ;;
    *) echo "Unknown flag: $1"; exit 2 ;;
esac
