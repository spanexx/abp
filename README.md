# abp/

The Agent Bridge Protocol (ABP) implementation. Everything in this
folder ships together as the P0 pack per `docs/repomap/feature-pack.html`.

## Layout

```
abp/
├── gateway/           — Rust crate on Axum (wire layer)
│   ├── src/                  lib.rs, main.rs, error.rs, registry.rs
│   ├── tests/                phase0.rs (8 integration tests)
│   └── Cargo.toml / Cargo.lock
├── scripts/           — precommit gate (orchestrator + 5 checks)
├── .githooks/         — git hook template installed by scripts/install-hook.sh
├── Makefile           — make gate / make gate-<name> / make install-hook
└── CONTEXT.md         — ABP glossary (single source of canonical terms)
```

## Out-of-scope directories

- `.agents/`  — agent tooling (gitignored)
- `docs/`     — protocol planning docs (referenced by /docs/protocol/registry.json)

## Running the gate

```
make gate              # every check
make gate-cargo        # rustfmt + clippy -D warnings + cargo test
make install-hook      # wire precommit.sh into .git/hooks/pre-commit
```
