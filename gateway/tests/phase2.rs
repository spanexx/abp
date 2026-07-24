/*
 * Code Map: Phase 2 integration tests — universal error responder + missing-handler distinction.
 * - universal_error_builds_exact_wire_shape: Unit test for error_responder::universal_error — pin the exact camelCase wire keys (schemaVersion, refMsgId, code, message) and the err_ msgId prefix + type=error so the universal-error contract cannot regress.
 * - response_status_pins_every_variant_to_its_status: Unit test for error_responder::response_status — every AbpError variant maps to the right HTTP code (400/401/500/501) per TRD §2.3.
 * - route_session_link_returns_501_handler_not_registered: Integration: POST session/link (catalog-known, no handler) -> HTTP 501 + code HANDLER_NOT_REGISTERED. FLOW §Flow 6 line 1.
 * - route_browser_open_returns_501_handler_not_registered: Same as above for browser/open — proves the catalog expansion works for a non-session type.
 * - route_capability_invoke_returns_501_handler_not_registered: Same as above for capability/invoke — proves the catalog expansion works for a capability-runtime type.
 * - route_consent_request_returns_501_handler_not_registered: Same as above for consent/request — proves the catalog expansion works for the consent-gate type.
 * - route_made_up_type_returns_400_unknown_type: Catalog-unknown type stays a 400 + UNKNOWN_TYPE — proves the Phase 2 distinction (HANDLER_NOT_REGISTERED vs UNKNOWN_TYPE) holds across the catalog.
 * - flow_3a_malformed_envelope_universal_error: Integration: missing msgId -> 4xx + axum's extractor rejection (unchanged from Phase 1 but Phase 2 wants the explicit Flow 3a tag).
 * - flow_3b_unsupported_version_universal_error: Integration: schemaVersion=3.0.0 -> HTTP 400 + code VERSION_UNSUPPORTED + payload.schemaVersion at root.
 * - flow_3c_unknown_type_universal_error: Integration: type=made_up_type -> HTTP 400 + code UNKNOWN_TYPE.
 * - flow_3d_payload_validation_universal_error: Integration: session/init with invalid sdkType -> HTTP 400 + code PAYLOAD_VALIDATION_FAILED.
 * - flow_3e_handler_failed_universal_error: Direct error_responder test — synthesizing a HandlerFailed error produces HTTP 500 + code HANDLER_FAILED.
 * - catalog_phase2_contains_every_message_catalog_entry: Sanity check: after Phase 2 catalog expansion, the loaded Catalog contains every type listed in MESSAGE_CATALOG.md.
 * - all_handlers_route_through_universal_error_responder: Smoke: post_message::handle's error site goes through universal_error, not an inline builder. Proves Phase 2's "single funnel" goal.
 *
 * CID Index:
 * CID:gateway-phase2-tests-001 -> universal_error_builds_exact_wire_shape
 * CID:gateway-phase2-tests-002 -> response_status_pins_every_variant_to_its_status
 * CID:gateway-phase2-tests-003 -> route_session_link_returns_501_handler_not_registered
 * CID:gateway-phase2-tests-004 -> route_browser_open_returns_501_handler_not_registered
 * CID:gateway-phase2-tests-005 -> route_capability_invoke_returns_501_handler_not_registered
 * CID:gateway-phase2-tests-006 -> route_consent_request_returns_501_handler_not_registered
 * CID:gateway-phase2-tests-007 -> route_made_up_type_returns_400_unknown_type
 * CID:gateway-phase2-tests-008 -> flow_3a_malformed_envelope_universal_error
 * CID:gateway-phase2-tests-009 -> flow_3b_unsupported_version_universal_error
 * CID:gateway-phase2-tests-010 -> flow_3c_unknown_type_universal_error
 * CID:gateway-phase2-tests-011 -> flow_3d_payload_validation_universal_error
 * CID:gateway-phase2-tests-012 -> flow_3e_handler_failed_universal_error
 * CID:gateway-phase2-tests-013 -> catalog_phase2_contains_every_message_catalog_entry
 * CID:gateway-phase2-tests-014 -> all_handlers_route_through_universal_error_responder
 *
 * Quick lookup: rg -n "CID:gateway-phase2-tests-" abp/gateway/tests/phase2.rs
 */

// CID:gateway-phase2-tests-001 - universal_error_builds_exact_wire_shape
// Purpose: Pin the exact wire shape of the universal-error envelope. If a future refactor accidentally renames a key, drops the err_ prefix, or moves schemaVersion to envelope root, this test catches it.
// Why: The error wire shape is the contract every SDK writes a handler against. Drifting the shape silently breaks every client.
// Verifies: IMPL Phase 2 "Unit: error responder serializes to exact universal-error envelope shape".
// Discovered: assert the same key set the phase1 test #011 (error_payload_serializes_with_camel_case_wire_keys) already pins for ErrorPayload<'a> — the new error_responder goes through json!{} so the test must hit the runtime path, not just the struct.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use gateway::{
    envelope::Envelope,
    error::AbpError,
    error_responder::{error_envelope_for, response_status},
    transport::AppState,
    Catalog, Registry,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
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

/// Drive a synthetic request envelope through the universal-error
/// envelope builder directly (no axum) and return the envelope +
/// expected status. This lets unit tests assert the wire shape without
/// standing up the router for every case.
///
/// `gateway_version` is the version the gateway will stamp into the
/// response. The phase2 integration tests pull the real value from the
/// loaded Registry so they match what the route produces.
fn drive_error_envelope(
    request: &Envelope,
    err: AbpError,
    gateway_version: &str,
) -> (StatusCode, Envelope) {
    (
        response_status(&err),
        error_envelope_for(request, &err, gateway_version),
    )
}

// CID:gateway-phase2-tests-001 - universal_error_builds_exact_wire_shape
// Why: The error wire shape is the contract every SDK handler writes against. This test pins every key + prefix + type so a refactor that changes the shape fails fast.
#[test]
fn universal_error_builds_exact_wire_shape() {
    let request = Envelope {
        msg_id: "req-42".to_string(),
        msg_type: "session/init".to_string(),
        session: "sess-1".to_string(),
        payload: json!({ "schemaVersion": "3.0.0" }),
    };
    let err = AbpError::VersionUnsupported("client 3.0.0 exceeds gateway 1.x.x".into());
    let (status, env) = drive_error_envelope(&request, err, "1.0.0");

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(env.msg_id, "err_req-42");
    assert_eq!(env.msg_type, "error");
    assert_eq!(env.session, "sess-1");
    // Serialize the envelope and assert the four wire keys appear at payload root in camelCase.
    let body: Value = serde_json::to_value(&env).expect("serialize envelope");
    // FLOW §Flow 3: payload.schemaVersion carries the GATEWAY's version, not the request's.
    // The request claimed 3.0.0; the gateway reports 1.0.0 (what it actually speaks).
    assert_eq!(
        body["payload"]["schemaVersion"], "1.0.0",
        "response must echo the gateway's version, not the request's"
    );
    assert_eq!(body["payload"]["refMsgId"], "req-42");
    assert_eq!(body["payload"]["code"], "VERSION_UNSUPPORTED");
    assert!(
        body["payload"]["message"]
            .as_str()
            .unwrap()
            .contains("client 3.0.0"),
        "message should propagate the error detail"
    );
    // No snake_case keys must leak onto the wire.
    assert!(body["payload"].get("schema_version").is_none());
    assert!(body["payload"].get("ref_msg_id").is_none());
}

// CID:gateway-phase2-tests-002 - response_status_pins_every_variant_to_its_status
// Why: Phase 0 already pins the status mapping at the error.rs layer; Phase 2 pins the same mapping at the error_responder::response_status layer so the indirection through universal_error cannot shift it.
#[test]
fn response_status_pins_every_variant_to_its_status() {
    assert_eq!(
        response_status(&AbpError::MalformedEnvelope("x".into())),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        response_status(&AbpError::VersionUnsupported("x".into())),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        response_status(&AbpError::UnknownType("x".into())),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        response_status(&AbpError::PayloadValidationFailed("x".into())),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        response_status(&AbpError::AuthRequired("x".into())),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        response_status(&AbpError::HandlerFailed("x".into(), "y".into())),
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert_eq!(
        response_status(&AbpError::HandlerNotRegistered("x".into())),
        StatusCode::NOT_IMPLEMENTED
    );
    assert_eq!(
        response_status(&AbpError::InternalError("x".into())),
        StatusCode::INTERNAL_SERVER_ERROR
    );
}

// CID:gateway-phase2-tests-003 - route_session_link_returns_501_handler_not_registered
// Why: Phase 2's defining behavior — a catalog-known type without a handler returns HTTP 501 + HANDLER_NOT_REGISTERED (FLOW §Flow 6), NOT HTTP 400 + UNKNOWN_TYPE.
#[tokio::test]
async fn route_session_link_returns_501_handler_not_registered() {
    let app = build_test_app().await;
    let body = json!({
        "msgId": "sl-1",
        "type": "session/link",
        "session": "sess-1",
        "payload": { "schemaVersion": "1.0.0", "linkId": "link-abc" }
    });
    let (status, json) = post_message(app, body).await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    assert_eq!(json["type"], "error");
    assert_eq!(json["payload"]["code"], "HANDLER_NOT_REGISTERED");
    assert_eq!(json["payload"]["refMsgId"], "sl-1");
    assert!(
        json["payload"]["message"]
            .as_str()
            .unwrap()
            .contains("session/link"),
        "message should name the missing type"
    );
}

// CID:gateway-phase2-tests-004 - route_browser_open_returns_501_handler_not_registered
// Why: Same check on a non-session type — proves the Phase 2 catalog expansion didn't accidentally gate the missing-handler path to session types.
#[tokio::test]
async fn route_browser_open_returns_501_handler_not_registered() {
    let app = build_test_app().await;
    let body = json!({
        "msgId": "bo-1",
        "type": "browser/open",
        "session": "sess-1",
        "payload": { "schemaVersion": "1.0.0", "url": "https://example.com" }
    });
    let (status, json) = post_message(app, body).await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    assert_eq!(json["payload"]["code"], "HANDLER_NOT_REGISTERED");
    assert_eq!(json["payload"]["refMsgId"], "bo-1");
}

// CID:gateway-phase2-tests-005 - route_capability_invoke_returns_501_handler_not_registered
// Why: capability/invoke is the most common production type — Phase 2 must reject it with HANDLER_NOT_REGISTERED (not silently process it via some default path).
#[tokio::test]
async fn route_capability_invoke_returns_501_handler_not_registered() {
    let app = build_test_app().await;
    let body = json!({
        "msgId": "ci-1",
        "type": "capability/invoke",
        "session": "sess-1",
        "payload": {
            "schemaVersion": "1.0.0",
            "capabilityId": "read_user",
            "input": { "id": "u-1" }
        }
    });
    let (status, json) = post_message(app, body).await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    assert_eq!(json["payload"]["code"], "HANDLER_NOT_REGISTERED");
    assert_eq!(json["payload"]["refMsgId"], "ci-1");
}

// CID:gateway-phase2-tests-006 - route_consent_request_returns_501_handler_not_registered
// Why: consent/request is server-pushed in production but the wire layer must still recognize it; here we prove client-to-server consent/request (which has no handler pack yet) returns 501.
#[tokio::test]
async fn route_consent_request_returns_501_handler_not_registered() {
    let app = build_test_app().await;
    let body = json!({
        "msgId": "cr-1",
        "type": "consent/request",
        "session": "sess-1",
        "payload": {
            "schemaVersion": "1.0.0",
            "requestId": "req-1",
            "templateId": "mutate-confirm",
            "templateData": { "action": "delete", "target": "x" }
        }
    });
    let (status, json) = post_message(app, body).await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    assert_eq!(json["payload"]["code"], "HANDLER_NOT_REGISTERED");
    assert_eq!(json["payload"]["refMsgId"], "cr-1");
}

// CID:gateway-phase2-tests-007 - route_made_up_type_returns_400_unknown_type
// Why: Pairs with the 501 tests — catalog-unknown stays 400 + UNKNOWN_TYPE. The 501 vs 400 distinction is Phase 2's defining wire behavior.
#[tokio::test]
async fn route_made_up_type_returns_400_unknown_type() {
    let app = build_test_app().await;
    let body = json!({
        "msgId": "u-1",
        "type": "made_up_type",
        "session": "sess-1",
        "payload": { "schemaVersion": "1.0.0" }
    });
    let (status, json) = post_message(app, body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["payload"]["code"], "UNKNOWN_TYPE");
    assert_ne!(
        json["payload"]["code"], "HANDLER_NOT_REGISTERED",
        "a type absent from the catalog must NOT be reported as a missing handler"
    );
}

// CID:gateway-phase2-tests-008 - flow_3a_malformed_envelope_universal_error
// Why: FLOW §Flow 3a — missing msgId must reach the client as a client-error response. The exact body shape is axum's extractor rejection, not our universal envelope — but the status must be 4xx so the SDK knows it sent garbage.
#[tokio::test]
async fn flow_3a_malformed_envelope_universal_error() {
    let app = build_test_app().await;
    let body = json!({
        // No msgId — axum's Json<Envelope> extractor rejects this.
        "type": "session/init",
        "session": "",
        "payload": { "schemaVersion": "1.0.0", "sdkType": "browser", "version": "1.0.0" }
    });
    let (status, _json) = post_message(app, body).await;
    assert!(
        status.is_client_error(),
        "expected 4xx for missing msgId, got {}",
        status
    );
}

// CID:gateway-phase2-tests-009 - flow_3b_unsupported_version_universal_error
// Why: FLOW §Flow 3b — schemaVersion=3.0.0 against a 1.x gateway must surface as HTTP 400 + VERSION_UNSUPPORTED with the universal envelope's schemaVersion field present.
#[tokio::test]
async fn flow_3b_unsupported_version_universal_error() {
    let app = build_test_app().await;
    let body = json!({
        "msgId": "v-1",
        "type": "session/init",
        "session": "",
        "payload": { "schemaVersion": "3.0.0", "sdkType": "browser", "version": "1.0.0" }
    });
    let (status, json) = post_message(app, body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["type"], "error");
    assert_eq!(json["payload"]["code"], "VERSION_UNSUPPORTED");
    assert_eq!(json["payload"]["refMsgId"], "v-1");
    // Phase 2's universal_error responder writes the schemaVersion into the payload —
    // not at envelope root. Pin the placement here too.
    assert_eq!(json["payload"]["schemaVersion"], "1.0.0");
    assert!(
        json.get("schemaVersion").is_none(),
        "no schemaVersion at envelope root"
    );
}

// CID:gateway-phase2-tests-010 - flow_3c_unknown_type_universal_error
// Why: FLOW §Flow 3c — made-up type surfaces as HTTP 400 + UNKNOWN_TYPE. Same outcome as Phase 1 test #008 but the message wording may differ now that the path goes through the new error_responder.
#[tokio::test]
async fn flow_3c_unknown_type_universal_error() {
    let app = build_test_app().await;
    let body = json!({
        "msgId": "u-2",
        "type": "made_up_type_2",
        "session": "sess-1",
        "payload": { "schemaVersion": "1.0.0" }
    });
    let (status, json) = post_message(app, body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["payload"]["code"], "UNKNOWN_TYPE");
    assert_eq!(json["payload"]["refMsgId"], "u-2");
    assert!(json["payload"]["message"]
        .as_str()
        .unwrap()
        .contains("made_up_type_2"));
}

// CID:gateway-phase2-tests-011 - flow_3d_payload_validation_universal_error
// Why: FLOW §Flow 3d — a catalog-known type with a payload missing a required field surfaces as HTTP 400 + PAYLOAD_VALIDATION_FAILED.
#[tokio::test]
async fn flow_3d_payload_validation_universal_error() {
    let app = build_test_app().await;
    let body = json!({
        "msgId": "p-1",
        "type": "session/init",
        "session": "",
        "payload": { "schemaVersion": "1.0.0", "version": "1.0.0" } // missing sdkType
    });
    let (status, json) = post_message(app, body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["payload"]["code"], "PAYLOAD_VALIDATION_FAILED");
    assert_eq!(json["payload"]["refMsgId"], "p-1");
}

// CID:gateway-phase2-tests-012 - flow_3e_handler_failed_universal_error
// Why: FLOW §Flow 3e — when a registered handler throws, the wire layer reports HTTP 500 + HANDLER_FAILED. No handler pack in Phase 2 can actually throw, so this drives the envelope builder directly with a synthetic HandlerFailed error.
#[test]
fn flow_3e_handler_failed_universal_error() {
    let request = Envelope {
        msg_id: "h-1".to_string(),
        msg_type: "session/init".to_string(),
        session: "sess-1".to_string(),
        payload: json!({ "schemaVersion": "1.0.0" }),
    };
    let err = AbpError::HandlerFailed("session/init".into(), "boom".into());
    let (status, env) = drive_error_envelope(&request, err, "1.0.0");
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(env.msg_type, "error");
    let body: Value = serde_json::to_value(&env).expect("serialize");
    assert_eq!(body["payload"]["code"], "HANDLER_FAILED");
    assert!(
        body["payload"]["message"]
            .as_str()
            .unwrap()
            .contains("boom"),
        "handler exception detail must surface in the message field"
    );
}

// CID:gateway-phase2-tests-013 - catalog_phase2_contains_every_message_catalog_entry
// Why: Sanity check that the Phase 2 catalog expansion actually loaded — every type listed in MESSAGE_CATALOG.md (excluding response envelopes like session/init_ack) must be in the runtime Catalog.
#[test]
fn catalog_phase2_contains_every_message_catalog_entry() {
    let catalog = Catalog::load().expect("embedded catalog should load");
    let expected = [
        // Session lifecycle
        "session/init",
        "session/link",
        "session/unlink",
        // Browser control
        "browser/open",
        "tab/claim",
        "tab/release",
        // Consent gate
        "consent/request",
        "consent/response",
        // Capability invocation
        "capability/invoke",
        "capability/result",
        // Universal error
        "error",
    ];
    for name in expected {
        assert!(
            catalog.contains(name),
            "catalog missing entry for {} (Phase 2 expansion incomplete)",
            name
        );
    }
}

// CID:gateway-phase2-tests-014 - all_handlers_route_through_universal_error_responder
// Why: Phase 2's "single funnel" goal — a parse error and a dispatch error must both produce the universal envelope, proving the inline helper was removed and every error site funnels through universal_error.
// How: hit the route with a known-valid envelope that fails dispatch (HANDLER_NOT_REGISTERED) AND a known-invalid envelope that fails parse (UNKNOWN_TYPE) and assert the wire shape is identical.
#[tokio::test]
async fn all_handlers_route_through_universal_error_responder() {
    let app = build_test_app().await;

    // Dispatch miss — catalog-known, no handler.
    let dispatch_miss = json!({
        "msgId": "dm-1",
        "type": "session/link",
        "session": "sess-1",
        "payload": { "schemaVersion": "1.0.0", "linkId": "L1" }
    });
    let (status_dm, json_dm) = post_message(app.clone(), dispatch_miss).await;

    // Parse miss — type absent from the catalog.
    let parse_miss = json!({
        "msgId": "pm-1",
        "type": "totally_made_up",
        "session": "sess-1",
        "payload": { "schemaVersion": "1.0.0" }
    });
    let (status_pm, json_pm) = post_message(app, parse_miss).await;

    // Both responses share the universal envelope shape.
    for (status, json, label) in [
        (status_dm, &json_dm, "dispatch-miss"),
        (status_pm, &json_pm, "parse-miss"),
    ] {
        assert_eq!(json["type"], "error", "{label} type must be 'error'");
        assert_eq!(
            json["msgId"],
            Value::String(format!(
                "err_{}",
                json["payload"]["refMsgId"].as_str().unwrap()
            )),
            "{label} msgId prefix"
        );
        assert_eq!(
            json["payload"]["schemaVersion"], "1.0.0",
            "{label} schemaVersion at payload root"
        );
        assert!(json["payload"]["code"].is_string(), "{label} code present");
        assert!(
            json["payload"]["message"].is_string(),
            "{label} message present"
        );
        assert!(
            status.is_client_error()
                || status == StatusCode::NOT_IMPLEMENTED
                || status == StatusCode::INTERNAL_SERVER_ERROR,
            "{label} status {status} must be a recognized wire-layer code"
        );
    }
    // And the codes must differ (proves the parse vs dispatch distinction survives the funnel).
    assert_ne!(json_dm["payload"]["code"], json_pm["payload"]["code"]);

    // Both responses must stamp the GATEWAY's version, not the request's. Both requests
    // used 1.0.0 here so the assertion reads as 1.0.0; the test that proves the request's
    // version does NOT leak in is the wire-shape test above.
    assert_eq!(json_dm["payload"]["schemaVersion"], "1.0.0");
    assert_eq!(json_pm["payload"]["schemaVersion"], "1.0.0");

    // msgId prefix assertion must compare as a string, not a JSON value (which would
    // include the wrapping quotes when formatted with Display).
    assert_eq!(
        json_dm["msgId"],
        Value::String(format!(
            "err_{}",
            json_dm["payload"]["refMsgId"].as_str().unwrap()
        ))
    );
}
