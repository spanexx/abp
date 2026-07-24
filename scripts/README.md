# Precommit gate

Fail-closed commit hook per AGENTS.md axiom "Precommit Fail-Closed. Doc drift + missing TSDoc/types fail the commit."

## Layout

```
scripts/
├── precommit.sh          — orchestrator (runs every check, fails if any fails)
├── install-hook.sh       — wires precommit.sh into .git/hooks/pre-commit
└── lib/
    ├── common.sh              — shared helpers (header/ok/fail/skip, staged-file utils)
    ├── check-cargo.sh         — cargo fmt, clippy -D warnings, cargo test for staged crates
    ├── check-comments.sh      — Commenter Code Map + CID Index + breadcrumb comments
    ├── check-tests-real.sh    — deny-list (Mock/Fake/Stub), no panic!/todo! in tests
    ├── check-tdd.sh           — src/ changes must accompany test changes
    └── check-drift.sh         — legacy `v` field, doc-drift detection
```

## Quick start

```bash
# Install the git hook (one-time, per clone):
bash scripts/install-hook.sh

# Run the whole gate manually:
make gate

# Run a single check:
make gate-cargo
make gate-comments

# Uninstall:
bash scripts/install-hook.sh --uninstall
```

## Overrides

```bash
# Skip specific checks (comma-separated names):
SKIP_CHECKS=cargo make gate

# Relax the TDD vertical-slice rule:
GATE_TDD=warn make gate       # warn but allow
GATE_TDD=off  make gate       # silent
```

## Failure report

Every run writes to `.precommit/last-run.log` (gitignored). Each failed
check appends a line with a UTC timestamp + the failure reason. The
final summary line shows `pass / fail / skip` counts.

## Adding a new check

1. Write `scripts/lib/check-<name>.sh`. Source `common.sh`. Define a
   `CHECK_NAME` variable. Call `header`, `ok` / `fail` / `skip`, then
   `finalize "$CHECK_NAME"`.
2. Add the new file to the `CHECKS=( ... )` array in `precommit.sh`.
3. Add a `gate-<name>` target in `Makefile`.

## Comments check — know this before committing

The comments gate enforces `.agents/workflows/commenter.yaml` — every
public symbol in staged `.rs` files must have a "Discovered:" /
"TODO(" / "Purpose:" breadcrumb comment, and each file must start
with a Code Map + CID Index header.

**Existing committed files do not have these yet** (Phase 0 shipped
before this gate existed). They will fail the check on next
modification. Fix paths:

- Add the headers to existing files (`Commenter` pass on the gateway
  crate), then commit the header retrofit as a single batch.
- Or scope the rule to only flag *new* public symbols (file-scoped
  CID allocation already preserves this — see commenter.yaml
  `cid_numbering.stability`).

The current gate does the strict version. If it blocks legitimate
work, prefer the retrofit option so subsequent commits stay clean.
