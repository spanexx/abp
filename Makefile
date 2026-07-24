# Agent Bridge SDK — make targets for the precommit gate.
#
# Use `make gate` to run every check the same way `git commit` would.
# Use `make gate-<name>` to run a single check.
#
# All targets honor SKIP_CHECKS and GATE_TDD environment overrides the
# same way the hook does (see scripts/precommit.sh).

# Resolve the Makefile's containing directory. Strip the trailing
# slash via $(patsubst) rather than $(dir), which collapses adjacent
# spaces and breaks on paths like "/Shared/Learn X".
RAW_MAKEFILE := $(abspath $(lastword $(MAKEFILE_LIST)))
# Drop the last "/Makefile" component.
MAKEFILE_DIR := $(patsubst %/Makefile,%,$(RAW_MAKEFILE))
ABP := $(MAKEFILE_DIR)
SCRIPTS := $(ABP)/scripts

.PHONY: gate gate-cargo gate-comments gate-tests-real gate-tdd gate-drift install-hook uninstall-hook help

help:
	@echo "make gate              — run every check (fail-closed)"
	@echo "make gate-<name>       — run a single check (cargo|comments|tests-real|tdd|drift)"
	@echo "make install-hook      — wire scripts/precommit.sh into .git/hooks/pre-commit"
	@echo "make uninstall-hook    — remove the pre-commit hook"

gate:
	@bash "$(SCRIPTS)/precommit.sh"

gate-cargo:
	@bash "$(SCRIPTS)/lib/check-cargo.sh"

gate-comments:
	@bash "$(SCRIPTS)/lib/check-comments.sh"

gate-tests-real:
	@bash "$(SCRIPTS)/lib/check-tests-real.sh"

gate-tdd:
	@bash "$(SCRIPTS)/lib/check-tdd.sh"

gate-drift:
	@bash "$(SCRIPTS)/lib/check-drift.sh"

install-hook:
	@bash "$(SCRIPTS)/install-hook.sh"

uninstall-hook:
	@bash "$(SCRIPTS)/install-hook.sh" --uninstall
