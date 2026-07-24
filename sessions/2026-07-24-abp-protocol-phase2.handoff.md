/*

## Handoff: abp-protocol Phase 2 — 2026-07-24

### What landed

- `gateway/src/error_responder.rs` (new): single universal_error() funnel; status mapping; envelope builder.
- `gateway/src/registry.rs`: new `Registry::current_version()` returning the abp-protocol pack's current_version.
- `gateway/src/transport/post_message.rs`: uses universal_error on every error site.
- `gateway/src/lib.rs`: re-export `error_responder::universal_error`; Code Map + CID Index header at top.
- `gateway/catalog/catalog.json`: 9 new types from MESSAGE_CATALOG.md.
- `gateway/tests/phase2.rs` (new): 14 tests.
- `docs/features/abp-protocol/IMPL-abp-protocol.md`: Phase 0/1/2 all marked DONE.
- `docs/drift.md`: D-15 added + resolved (response.schemaVersion semantic).

### What did not land (deferred)

None. Phase 2 scope complete.

### Inline notes left for the next agent

- `error_responder.rs::universal_error` has a `DRIFT[agent]: 2026-07-24` comment. The fix is already in; the comment documents why the function takes `gateway_version: &str` rather than reading it from the request.

### Phase status (IMPL markers)

- Phase 0: DONE
- Phase 1: DONE
- Phase 2: DONE
- Phase 3 (next): Streaming + Polling Endpoints

### Precommit

5/5 checks PASS (cargo, comments, tests-real, tdd, drift).

### Tests

33/33 pass: 8 phase0 + 11 phase1 + 14 phase2.

### Next pack

`abp-protocol` Phase 3 (Streaming + Polling Endpoints). Blocks: none (Phase 2 is the gate).

### Pre-existing items to clean up

- `D gateway/.reviews/phase1-review.md` (untracked deletion, was 12 KiB). This is the Phase 1 scout review from a previous turn that was deleted from the working tree but still in the git index. Either `git restore` or `git rm` as part of the commit. The execute-pack protocol would normally have removed it as part of the Phase 1 phase commit; it appears to have been a manual deletion. The user should decide.

### Recommended commit (manual, per user preference)

```
feat(gateway): Phase 2 — universal error responder + missing-handler distinction

- error_responder: extract single universal_error() funnel from the
  Phase 1 inline helper in transport::post_message. Every wire-layer
  error site now flows through one function.
- response.payload.schemaVersion: carry the gateway's current version
  (not the request's). DRIFT D-15: clients use this field to decide
  which protocol to retry with, so echoing the request's version is
  useless. Test pins request=3.0.0 -> response=1.0.0.
- registry.current_version(): new public method on Registry returning
  the abp-protocol pack's current_version, with a "1.0.0" fallback.
- catalog: add 9 new types from MESSAGE_CATALOG.md (session/link,
  session/unlink, browser/open, tab/claim, tab/release, consent/request,
  consent/response, capability/invoke, capability/result). Router now
  returns HANDLER_NOT_REGISTERED (HTTP 501) for these types instead of
  UNKNOWN_TYPE.
- lib.rs: re-export error_responder::universal_error.
- tests/phase2.rs: 14 new tests covering the universal error wire
  shape, every AbpError variant -> status mapping, every Flow 3 path
  (3a-3e), and HANDLER_NOT_REGISTERED for 4 catalog types.
- drift: D-15 logged in docs/drift.md (response schemaVersion source).

Tests: 33/33 pass (8 phase0 + 11 phase1 + 14 phase2). Lint clean.
Precommit: 5/5 PASS.
```

### Gate

User replies with:
- **Continue** -> execute-pack starts Phase 3 (Streaming + Polling).
- **Pause** -> stop, this handoff persists.
- **Revert Phase 2** -> `git restore gateway/src/lib.rs gateway/src/registry.rs gateway/src/transport/post_message.rs && rm gateway/src/error_responder.rs gateway/tests/phase2.rs && git checkout gateway/catalog/catalog.json && git checkout docs/features/abp-protocol/IMPL-abp-protocol.md docs/drift.md`. Then redo Phase 2.
*/
