# Implementation Review: abp-protocol Phase 1 (Round 1)

## Summary

- Status: ✗ Gaps Found
- Gaps: 3 (open-code scout round 1)
- Phases validated: 1/5 (Phase 1)
- Build: `cargo build` clean. Tests: 18/18 pass (8 Phase 0 + 10 Phase 1). Clippy: `--all-targets -D warnings` clean.

## Detailed Findings

### Gap 1: [Medium] — Missing `schemaVersion` in session/init_ack payload

**Expected (from docs):**

> FLOW-abp-protocol.md Flow 2 step 9:
> `Gateway returns envelope: { msgId: "<response>", type: "session/init_ack", session: "<new-session-id>", payload: { schemaVersion: "1.0.0", sessionId: "<new-session-id>", serverVersion: "1.x.x" } }`

> PRD-abp-protocol.md AC-1:
> "Every ABP message (sent or received) conforms to the envelope shape { msgId, type, session, payload } with `schemaVersion` at payload root."

**Found (in code):**

`gateway/src/handlers.rs:53-57`:
```rust
json!({
    "sessionId": format!("sess_{}", parsed.envelope.msg_id),
    "serverVersion": parsed.schema_version.to_string(),
    "sdkType": sdk_type,
})
```

The response payload is `{ sessionId, serverVersion, sdkType }` — no `schemaVersion` field.

**Why this matters:**

Every ABP message must carry `schemaVersion` at payload root per the PRD's acceptance criteria (AC-1). The `session/init_ack` envelope is the very first response the gateway sends; omitting `schemaVersion` here sets a precedent that the ack types are exempt from the versioning contract. The FLOW doc explicitly shows `schemaVersion` in the ack payload. The test (`parser_accepts_valid_envelope`) does not assert on `payload.schemaVersion`, so this gap was missed.

---

### Gap 2: [Medium] — Empty `session` envelope field in session/init_ack response

**Expected (from docs):**

> FLOW-abp-protocol.md Flow 2 step 9:
> `session: "<new-session-id>"` in the response envelope — the newly generated session ID.

**Found (in code):**

`gateway/src/router.rs:66-71`:
```rust
pub fn response_envelope(request: &Envelope, response_type: String, payload: Value) -> Envelope {
    Envelope {
        msg_id: format!("resp_{}", request.msg_id),
        msg_type: response_type,
        session: request.session.clone(),  // <-- copies empty "" from the request
        payload,
    }
}
```

The response envelope carries `session: ""` (copied verbatim from the inbound request whose `session` field is empty on handshake), rather than the generated session ID.

**Why this matters:**

The `session` envelope field is how the client identifies itself on subsequent messages. If the `session/init_ack` does not populate this field, the client has no way to learn its assigned session ID from the envelope header — it must extract it from `payload.sessionId` and set it on every subsequent request envelope. The FLOW doc explicitly uses `session: "<new-session-id>"` in the response, indicating the envelope-level session field should be populated. This is both a protocol-contract violation and a usability problem for SDK authors.

---

### Gap 3: [Low] — `ErrorPayload` struct lacks serde renames for camelCase wire keys

**Expected (from docs):**

> PRD-abp-protocol.md: "Every ABP message has the same outer shape... payload root carries `schemaVersion`"
> TRD §2.2: universal error payload fields are `schemaVersion`, `refMsgId`, `code`, `message` (camelCase on wire)

**Found (in code):**

`gateway/src/error.rs:155-163`:
```rust
pub struct ErrorPayload<'a> {
    pub schema_version: &'a str,
    pub ref_msg_id: &'a str,
    pub code: &'a str,
    pub message: &'a str,
}
```

Missing `#[serde(rename = "schemaVersion")]` and `#[serde(rename = "refMsgId")]`. If serialized directly, produces `schema_version` and `ref_msg_id` on the wire.

**Current escape hatch:** The `error_response` function in `post_message.rs` bypasses `ErrorPayload` entirely, constructing the error payload manually via `serde_json::json!({"schemaVersion": ..., "refMsgId": ...})` — so Phase 1 produces correct wire output. But `ErrorPayload` is documented (in CID annotations) as the type the future Phase 2 `error_responder` will use, and it will produce wrong wire format unless renames are added.

**Why this matters:**

The struct is pre-broken for Phase 2. When `error_responder.rs` wires in, it will likely `Serialize` an `ErrorPayload` directly, producing snake_case keys on the wire that no SDK client can parse. Fixing this in Phase 1 avoids a silent breakage in Phase 2.

## Aligned Items (no gaps found)

1. **Envelope shape** — ✅ `Envelope` maps `msgId` ↔ `msg_id`, `type` ↔ `msg_type`, `session` ↔ `session`, `payload` ↔ `payload` with correct serde renames. `schemaVersion` lives inside `payload`, per D-13 and `SCHEMA_VERSIONING.md`.

2. **8 error codes** — ✅ All eight from TRD §2.3 (`VERSION_UNSUPPORTED`, `MALFORMED_ENVELOPE`, `UNKNOWN_TYPE`, `PAYLOAD_VALIDATION_FAILED`, `AUTH_REQUIRED`, `HANDLER_FAILED`, `HANDLER_NOT_REGISTERED`, `INTERNAL_ERROR`) present in `error.rs` `ErrorCode` enum. HTTP status mappings: 400 for client‑side, 401 for auth, 500 for handler/internal, 501 for handler-not-registered. All correct per TRD §2.3.

3. **Catalog coverage** — ✅ Phase 1 catalog (`catalog.json`) ships `session/init` + `error`. Sufficient for the first working endpoint: `session/init` is the only registered handler, `error` is the universal error shape that the parser references during validation. The catalog is not too thin — it exactly covers IMPL Phase 1 scope.

4. **Parser chain order** — ✅ 5 steps in correct order: (1) payload is object, (2) `schemaVersion` present, (3) registry range check, (4) type in catalog, (5) payload schema validation. Matches IMPL Phase 1 backend tasks exactly.

5. **Router dispatch distinction** — ✅ Parser returns `UNKNOWN_TYPE` (HTTP 400) when type is not in catalog. Router returns `HANDLER_NOT_REGISTERED` (HTTP 501) when type IS in catalog but no handler registered (`"error"` type exercises this path). Fully end-to-end testable via `route_unknown_type_returns_400_with_code` and a hypothetical `route_handler_not_registered_for_error_type` test.

6. **Tests** — ✅ All 10 IMPL-mandated tests present and passing. Each tests real behavior (HTTP response codes + envelope shape + error codes) rather than internal implementation details.

7. **File headers** — ✅ All new files carry CID‑style Code Map headers with CID Index sections, consistent with project conventions.

## Recommendation

**Fix three gaps before Phase 2 begins:**

1. **Add `schemaVersion` to `session_init_ack` payload** in `gateway/src/handlers.rs`. Include the sender's `schema_version` as `schemaVersion` in the JSON response.

2. **Populate the response envelope's `session` field** with the generated session ID (`payload.sessionId`) in `gateway/src/router.rs` `response_envelope` or the `dispatch` -> `session/init` match arm, so the ack envelope carries the session at both the envelope level and the payload level.

3. **Add `#[serde(rename)]` attributes** to `ErrorPayload` fields `schema_version` → `"schemaVersion"` and `ref_msg_id` → `"refMsgId"` in `gateway/src/error.rs`, so the struct produces correct wire format when Phase 2's `error_responder` starts using it.

These are localized, single-file changes with no structural refactoring required. After these three fixes, the code is ready for Phase 2.
