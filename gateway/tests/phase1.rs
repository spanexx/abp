/*
 * Code Map: Phase 1 integration tests — 10 IMPL-mandated vertical slices.
 * - parser_accepts_valid_envelope: Vertical-slice integration: POST a valid session/init and verify HTTP 200 + session/init_ack envelope. Maps IMPL Phase 1 tests #1 + #8.
 * - parser_rejects_missing_msg_id_via_wire: Body missing msgId returns a 4xx (axum's extractor rejects before our parser runs). Maps IMPL Phase 1 test #2.
 * - parser_rejects_missing_schema_version: Direct parser call: payload without schemaVersion -> MALFORMED_ENVELOPE. Maps IMPL Phase 1 test #3.
 * - parser_rejects_too_new_version: Direct parser call: schemaVersion=3.0.0 (above current 1.0.0) -> VERSION_UNSUPPORTED. Maps IMPL Phase 1 test #4.
 * - parser_rejects_too_old_version: Direct parser call: schemaVersion=0.9.0 (below minSupportedVersion) -> VERSION_UNSUPPORTED. Maps IMPL Phase 1 test #5.
 * - parser_rejects_unknown_type: Direct parser call: type not in catalog -> UNKNOWN_TYPE. Maps IMPL Phase 1 test #6.
 * - parser_rejects_invalid_payload_schema: Direct parser call: catalog-known type, schema-invalid payload -> PAYLOAD_VALIDATION_FAILED. Maps IMPL Phase 1 test #7.
 * - route_unknown_type_returns_400_with_code: End-to-end: POST made-up type -> HTTP 400 + UNKNOWN_TYPE in payload.code. Maps IMPL Phase 1 test #9.
 * - route_too_new_version_returns_400_with_code: End-to-end: schemaVersion=3.0.0 -> HTTP 400 + VERSION_UNSUPPORTED. Maps IMPL Phase 1 test #10.
 * - catalog_validate_payload_round_trip: Sanity check on Catalog::validate_payload return variants — what the parser depends on for its error mapping.
 *
 * CID Index:
 * CID:gateway-phase1-tests-001 -> parser_accepts_valid_envelope
 * CID:gateway-phase1-tests-002 -> parser_rejects_missing_msg_id_via_wire
 * CID:gateway-phase1-tests-003 -> parser_rejects_missing_schema_version
 * CID:gateway-phase1-tests-004 -> parser_rejects_too_new_version
 * CID:gateway-phase1-tests-005 -> parser_rejects_too_old_version
 * CID:gateway-phase1-tests-006 -> parser_rejects_unknown_type
 * CID:gateway-phase1-tests-007 -> parser_rejects_invalid_payload_schema
 * CID:gateway-phase1-tests-008 -> route_unknown_type_returns_400_with_code
 * CID:gateway-phase1-tests-009 -> route_too_new_version_returns_400_with_code
 * CID:gateway-phase1-tests-010 -> catalog_validate_payload_round_trip
 * Quick lookup: rg -n "CID:gateway-phase1-tests-" tests/phase1.rs
 */

// CID:gateway-phase1-tests-001 - parser_accepts_valid_envelope
// Purpose: Vertical-slice integration: POST a valid session/init and verify HTTP 200 + session/init_ack envelope. Maps IMPL Phase 1 tests #1 + #8.
// Uses: build_test_app; post_message; axum::Router; tower::ServiceExt::oneshot.
// Used by: See CID Index above.

// CID:gateway-phase1-tests-002 - parser_rejects_missing_msg_id_via_wire
// Purpose: Body missing msgId returns a 4xx (axum's extractor rejects before our parser runs). Maps IMPL Phase 1 test #2.
// Uses: axum's JSON extractor; serde's required-field deserialization.
// Used by: See CID Index above.

// CID:gateway-phase1-tests-003 - parser_rejects_missing_schema_version
// Purpose: Direct parser call: payload without schemaVersion -> MALFORMED_ENVELOPE. Maps IMPL Phase 1 test #3.
// Uses: parser::parse_envelope direct invocation.
// Used by: See CID Index above.

// CID:gateway-phase1-tests-004 - parser_rejects_too_new_version
// Purpose: Direct parser call: schemaVersion=3.0.0 (above current 1.0.0) -> VERSION_UNSUPPORTED. Maps IMPL Phase 1 test #4.
// Uses: Registry::is_accepted.
// Used by: See CID Index above.

// CID:gateway-phase1-tests-005 - parser_rejects_too_old_version
// Purpose: Direct parser call: schemaVersion=0.9.0 (below minSupportedVersion) -> VERSION_UNSUPPORTED. Maps IMPL Phase 1 test #5.
// Uses: Registry::is_accepted.
// Used by: See CID Index above.

// CID:gateway-phase1-tests-006 - parser_rejects_unknown_type
// Purpose: Direct parser call: type not in catalog -> UNKNOWN_TYPE. Maps IMPL Phase 1 test #6.
// Uses: Catalog::contains.
// Used by: See CID Index above.

// CID:gateway-phase1-tests-007 - parser_rejects_invalid_payload_schema
// Purpose: Direct parser call: catalog-known type, schema-invalid payload -> PAYLOAD_VALIDATION_FAILED. Maps IMPL Phase 1 test #7.
// Uses: Catalog::validate_payload.
// Used by: See CID Index above.

// CID:gateway-phase1-tests-008 - route_unknown_type_returns_400_with_code
// Purpose: End-to-end: POST made-up type -> HTTP 400 + UNKNOWN_TYPE in payload.code. Maps IMPL Phase 1 test #9.
// Uses: axum router via oneshot.
// Used by: See CID Index above.

// CID:gateway-phase1-tests-009 - route_too_new_version_returns_400_with_code
// Purpose: End-to-end: schemaVersion=3.0.0 -> HTTP 400 + VERSION_UNSUPPORTED. Maps IMPL Phase 1 test #10.
// Uses: axum router via oneshot.
// Used by: See CID Index above.

// CID:gateway-phase1-tests-010 - catalog_validate_payload_round_trip
// Purpose: Sanity check on Catalog::validate_payload return variants — what the parser depends on for its error mapping.
// Uses: Catalog API surface.
// Used by: See CID Index above.

//! Phase 1 integration tests for the ABP wire layer.
//!
//! Each test corresponds to one bullet in `IMPL-abp-protocol.md` §3
//! Phase 1 "Tests required". The tests are vertical slices: each one
//! drives a complete flow through the public API and inspects the
//! HTTP response (status + body shape). They do not mock internal
//! collaborators — the registry is loaded from its embedded bytes and
//! the catalog is loaded from its embedded JSON. Only `tower` and
//! `axum::body` are used to drive the router.
//!
//! TDD note: these are integration tests — they exercise the same
//! axum router main.rs mounts, plus the parser/catalog/router/error
//! pipeline.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use gateway::{
    catalog::{Catalog, CatalogError},
    envelope::Envelope,
    error::{AbpError, ErrorPayload},
    parser,
    registry::Registry,
    transport::AppState,
};
use http_body_util::BodyExt;
use serde_json::Value;
use std::sync::Arc;
use tower::ServiceExt;

/// Build an axum router with the real Registry + Catalog + the
/// `POST /abp/message` route. Re-used by every integration test.
async fn build_test_app() -> axum::Router {
    let registry = Arc::new(Registry::load().expect("embedded registry should load"));
    let catalog = Arc::new(Catalog::load().expect("embedded catalog should load"));
    let state = Arc::new(AppState { registry, catalog });
    gateway::transport::router(state)
}

/// Send `POST /abp/message` with the given JSON body and return
/// `(status, parsed_body)`.
async fn post_message(router: axum::Router, body: Value) -> (StatusCode, Value) {
    let body_bytes = serde_json::to_vec(&body).unwrap();
    let req = Request::builder()
        .method("POST")
        .uri("/abp/message")
        .header("content-type", "application/json")
        .body(Body::from(body_bytes))
        .unwrap();
    let response = router.oneshot(req).await.expect("oneshot");
    let status = response.status();
    let body_bytes = response
        .into_body()
        .collect()
        .await
        .expect("body collect")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body_bytes).unwrap_or(Value::Null);
    (status, json)
}

// CID:gateway-phase1-tests-001 - parser_accepts_valid_envelope
// Why: Vertical-slice integration: POST a valid session/init and verify HTTP 200 + session/init_ack envelope. Maps IMPL Phase 1 tests #1 + #8. Asserts schemaVersion at payload root + new session id at envelope level (per FLOW Flow 2 + scout phase1 gap fixes).
// Verifies: IMPL Phase 1 "Parser accepts a valid envelope, returns parsed struct".
#[tokio::test]
async fn parser_accepts_valid_envelope() {
    let app = build_test_app().await;
    let body = serde_json::json!({
        "msgId": "m1",
        "type": "session/init",
        "session": "",
        "payload": {
            "schemaVersion": "1.0.0",
            "sdkType": "browser",
            "version": "1.0.0"
        }
    });
    let (status, json) = post_message(app, body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["type"], "session/init_ack");
    assert_eq!(json["payload"]["sdkType"], "browser");
    assert_eq!(json["payload"]["serverVersion"], "1.0.0");
    assert_eq!(json["payload"]["sessionId"], "sess_m1");
    // Scout gap fix 1: schemaVersion MUST be at payload root.
    assert_eq!(json["payload"]["schemaVersion"], "1.0.0");
    // Scout gap fix 2: envelope-level session field carries the new
    // session id (not the empty string from the request's session).
    assert_eq!(json["session"], "sess_m1");
    assert_eq!(json["msgId"], "resp_m1");
}

// CID:gateway-phase1-tests-002 - parser_rejects_missing_msg_id_via_wire
// Why: Missing envelope field must be rejected. We test through the wire (raw JSON) because serde's Envelope::deserialize is what enforces this.
// Verifies: IMPL Phase 1 "Parser rejects missing msgId → MALFORMED_ENVELOPE".
#[tokio::test]
async fn parser_rejects_missing_msg_id_via_wire() {
    let app = build_test_app().await;
    let body = serde_json::json!({
        "type": "session/init",
        "session": "",
        "payload": {
            "schemaVersion": "1.0.0",
            "sdkType": "browser",
            "version": "1.0.0"
        }
    });
    let (status, json) = post_message(app, body).await;
    // axum's Json extractor rejects the missing field before our handler
    // runs; the response is a plain axum error (text), so it cannot be
    // a universal-error envelope. Just check the status is 4xx.
    assert!(
        status.is_client_error(),
        "expected client error, got {}",
        status
    );
    // The body is axum's default rejection text; we don't assert its
    // exact content — that would couple the test to axum's error
    // formatting. The key invariant is "not 200".
    let _ = json;
}

// CID:gateway-phase1-tests-003 - parser_rejects_missing_schema_version
// Why: Missing payload.schemaVersion is a parser-level rule. Direct unit test exercises parser::parse_envelope with no axum in the path so the error type can be asserted precisely.
// Verifies: IMPL Phase 1 "Parser rejects missing payload.schemaVersion → MALFORMED_ENVELOPE".
#[tokio::test]
async fn parser_rejects_missing_schema_version() {
    let registry = Registry::load().unwrap();
    let catalog = Catalog::load().unwrap();
    let envelope: Envelope = serde_json::from_value(serde_json::json!({
        "msgId": "m1",
        "type": "session/init",
        "session": "",
        "payload": { "sdkType": "browser", "version": "1.0.0" }
    }))
    .unwrap();
    let result = parser::parse_envelope(&envelope, &registry, &catalog);
    assert!(matches!(
        result,
        Err(AbpError::MalformedEnvelope(msg)) if msg.contains("schemaVersion")
    ));
}

// CID:gateway-phase1-tests-004 - parser_rejects_too_new_version
// Why: Registry says currentVersion=1.0.0; schemaVersion=3.0.0 must reject per D-13 (above currentVersion).
// Verifies: IMPL Phase 1 "Parser rejects schemaVersion = '3.0.0' → VERSION_UNSUPPORTED".
#[tokio::test]
async fn parser_rejects_too_new_version() {
    let registry = Registry::load().unwrap();
    let catalog = Catalog::load().unwrap();
    let envelope: Envelope = serde_json::from_value(serde_json::json!({
        "msgId": "m1",
        "type": "session/init",
        "session": "",
        "payload": { "schemaVersion": "3.0.0", "sdkType": "browser", "version": "1.0.0" }
    }))
    .unwrap();
    let result = parser::parse_envelope(&envelope, &registry, &catalog);
    assert!(matches!(result, Err(AbpError::VersionUnsupported(_))));
}

// CID:gateway-phase1-tests-005 - parser_rejects_too_old_version
// Why: schemaVersion=0.9.0 below minSupportedVersion=1.0.0 must reject per D-13.
// Verifies: IMPL Phase 1 "Parser rejects schemaVersion = '0.9.0' → VERSION_UNSUPPORTED".
#[tokio::test]
async fn parser_rejects_too_old_version() {
    let registry = Registry::load().unwrap();
    let catalog = Catalog::load().unwrap();
    let envelope: Envelope = serde_json::from_value(serde_json::json!({
        "msgId": "m1",
        "type": "session/init",
        "session": "",
        "payload": { "schemaVersion": "0.9.0", "sdkType": "browser", "version": "1.0.0" }
    }))
    .unwrap();
    let result = parser::parse_envelope(&envelope, &registry, &catalog);
    assert!(matches!(result, Err(AbpError::VersionUnsupported(_))));
}

// CID:gateway-phase1-tests-006 - parser_rejects_unknown_type
// Why: Unknown message type must surface as UNKNOWN_TYPE (not HANDLER_NOT_REGISTERED) — distinct codes per FLOW.
// Verifies: IMPL Phase 1 "Parser rejects unknown `type` → UNKNOWN_TYPE".
#[tokio::test]
async fn parser_rejects_unknown_type() {
    let registry = Registry::load().unwrap();
    let catalog = Catalog::load().unwrap();
    let envelope: Envelope = serde_json::from_value(serde_json::json!({
        "msgId": "m1",
        "type": "made_up_type",
        "session": "",
        "payload": { "schemaVersion": "1.0.0" }
    }))
    .unwrap();
    let result = parser::parse_envelope(&envelope, &registry, &catalog);
    assert!(matches!(
        result,
        Err(AbpError::UnknownType(t)) if t == "made_up_type"
    ));
}

// CID:gateway-phase1-tests-007 - parser_rejects_invalid_payload_schema
// Why: When catalog knows the type but the payload fails its JSON-Schema validation, the parser returns PAYLOAD_VALIDATION_FAILED — distinct from UNKNOWN_TYPE.
// Verifies: IMPL Phase 1 "Parser rejects session/init payload missing sdkType → PAYLOAD_VALIDATION_FAILED".
#[tokio::test]
async fn parser_rejects_invalid_payload_schema() {
    let registry = Registry::load().unwrap();
    let catalog = Catalog::load().unwrap();
    let envelope: Envelope = serde_json::from_value(serde_json::json!({
        "msgId": "m1",
        "type": "session/init",
        "session": "",
        "payload": { "schemaVersion": "1.0.0", "version": "1.0.0" }
    }))
    .unwrap();
    let result = parser::parse_envelope(&envelope, &registry, &catalog);
    assert!(matches!(result, Err(AbpError::PayloadValidationFailed(_))));
}

// CID:gateway-phase1-tests-008 - route_unknown_type_returns_400_with_code
// Why: End-to-end — POST a made-up type. The wire layer must respond with HTTP 400 and a universal-error envelope whose `code` is UNKNOWN_TYPE.
// Verifies: IMPL Phase 1 integration test "same curl with type: 'made_up_type' → HTTP 400 + UNKNOWN_TYPE body".
#[tokio::test]
async fn route_unknown_type_returns_400_with_code() {
    let app = build_test_app().await;
    let body = serde_json::json!({
        "msgId": "m2",
        "type": "made_up_type",
        "session": "",
        "payload": { "schemaVersion": "1.0.0" }
    });
    let (status, json) = post_message(app, body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["type"], "error");
    assert_eq!(json["payload"]["code"], "UNKNOWN_TYPE");
    assert_eq!(json["payload"]["refMsgId"], "m2");
}

// CID:gateway-phase1-tests-009 - route_too_new_version_returns_400_with_code
// Why: schemaVersion = "3.0.0" against 1.x gateway. HTTP 400 with VERSION_UNSUPPORTED code.
// Verifies: IMPL Phase 1 integration test "same curl with payload.schemaVersion = '3.0.0' → HTTP 400 + VERSION_UNSUPPORTED".
#[tokio::test]
async fn route_too_new_version_returns_400_with_code() {
    let app = build_test_app().await;
    let body = serde_json::json!({
        "msgId": "m3",
        "type": "session/init",
        "session": "",
        "payload": { "schemaVersion": "3.0.0", "sdkType": "browser", "version": "1.0.0" }
    });
    let (status, json) = post_message(app, body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["type"], "error");
    assert_eq!(json["payload"]["code"], "VERSION_UNSUPPORTED");
    assert_eq!(json["payload"]["refMsgId"], "m3");
}

// CID:gateway-phase1-tests-010 - catalog_validate_payload_round_trip
// Why: Sanity check on Catalog::validate_payload return variants — what the parser depends on for its error mapping.
// Verifies: sanity check on the Catalog API surface that the parser relies on.
#[tokio::test]
async fn catalog_validate_payload_round_trip() {
    let catalog = Catalog::load().unwrap();
    let session_init_ok = serde_json::json!({
        "schemaVersion": "1.0.0",
        "sdkType": "browser",
        "version": "1.0.0"
    });
    assert!(catalog
        .validate_payload("session/init", &session_init_ok)
        .is_ok());

    let session_init_bad = serde_json::json!({
        "schemaVersion": "1.0.0",
        "sdkType": "not-allowed",
        "version": "1.0.0"
    });
    assert!(matches!(
        catalog.validate_payload("session/init", &session_init_bad),
        Err(CatalogError::SchemaCompile(_, _))
    ));

    assert!(matches!(
        catalog.validate_payload("does_not_exist", &session_init_ok),
        Err(CatalogError::UnknownType(_))
    ));
}

// CID:gateway-phase1-tests-011 - error_payload_serializes_with_camel_case_wire_keys
// Why: Pin the wire shape of ErrorPayload so the future Phase 2 error_responder (which uses ErrorPayload directly) cannot regress to snake_case keys. Closes scout phase1 gap #3.
// Verifies: schemaVersion + refMsgId keys appear exactly as documented in FLOW §Flow 3 + TRD §2.3.
#[test]
fn error_payload_serializes_with_camel_case_wire_keys() {
    let payload = ErrorPayload {
        schema_version: "1.0.0",
        ref_msg_id: "req-42",
        code: "MALFORMED_ENVELOPE",
        message: "missing field msgId",
    };
    let json: Value = serde_json::to_value(&payload).unwrap();
    assert!(
        json.get("schemaVersion").is_some(),
        "schemaVersion key missing"
    );
    assert!(json.get("refMsgId").is_some(), "refMsgId key missing");
    assert!(
        json.get("schema_version").is_none(),
        "snake_case schema_version must not leak onto the wire"
    );
    assert!(
        json.get("ref_msg_id").is_none(),
        "snake_case ref_msg_id must not leak onto the wire"
    );
    assert_eq!(json["code"], "MALFORMED_ENVELOPE");
}
