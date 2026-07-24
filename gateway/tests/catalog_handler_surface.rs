/*
 * Code Map: Catalog + post_message::handle public-surface tests — load, failure paths, and direct handler call.
 * - catalog_load_returns_embedded_types: Catalog::load() succeeds and contains every entry listed in MESSAGE_CATALOG.md (Phase 2 set). The phase2 test pins the same set; this one exercises the load entry point itself.
 * - catalog_type_names_returns_complete_set: Pin Catalog::type_names() returns the full set the loader saw. Defends a future refactor that switches to a sorted view or filters hidden types.
 * - catalog_from_json_rejects_malformed_json: Bytes that are not valid JSON must surface as CatalogError::Json. Defends against a refactor that uses a tolerant parser and silently loads an empty catalog.
 * - catalog_from_json_rejects_invalid_schema: A schema that jsonschema cannot compile must surface as CatalogError::SchemaCompile carrying the type name. Defends against silent failure-to-load.
 * - catalog_validate_payload_propagates_schema_mismatch: A valid type, invalid payload must produce a SchemaCompile error carrying the type name. Companion to phase1 #010.
 * - handle_returns_session_init_ack_for_valid_init: Direct call to post_message::handle with a known-good AppState + Envelope returns 200 + session/init_ack envelope with schemaVersion at payload root and the new session id on the envelope. This is the only test that drives `handle` as a function rather than through the router; it pins the type signature so a refactor that changes extractors fails here, not in some downstream integration test.
 *
 * CID Index:
 * CID:gateway-catalog-handler-surface-tests-001 -> catalog_load_returns_embedded_types
 * CID:gateway-catalog-handler-surface-tests-002 -> catalog_type_names_returns_complete_set
 * CID:gateway-catalog-handler-surface-tests-003 -> catalog_from_json_rejects_malformed_json
 * CID:gateway-catalog-handler-surface-tests-004 -> catalog_from_json_rejects_invalid_schema
 * CID:gateway-catalog-handler-surface-tests-005 -> catalog_validate_payload_propagates_schema_mismatch
 * CID:gateway-catalog-handler-surface-tests-006 -> handle_returns_session_init_ack_for_valid_init
 *
 * Quick lookup: rg -n "CID:gateway-catalog-handler-surface-tests-" abp/gateway/tests/catalog_handler_surface.rs
 */

// CID:gateway-catalog-handler-surface-tests-001 - catalog_load_returns_embedded_types
// Purpose: Catalog::load() (the production entry point) succeeds and contains the full Phase 2 type set. Defends against a future build-script change that silently breaks the include_str! path.

// CID:gateway-catalog-handler-surface-tests-002 - catalog_type_names_returns_complete_set
// Purpose: Pin Catalog::type_names() returns the full set. Defends a future refactor that filters internal/hidden types from the public listing.

// CID:gateway-catalog-handler-surface-tests-003 - catalog_from_json_rejects_malformed_json
// Purpose: Bad bytes must surface as CatalogError::Json. Defends against a tolerant parser change that would silently produce an empty catalog.

// CID:gateway-catalog-handler-surface-tests-004 - catalog_from_json_rejects_invalid_schema
// Purpose: A schema that jsonschema cannot compile must surface as CatalogError::SchemaCompile. Defends against silent load-with-fallback that would let bad schemas into production.

// CID:gateway-catalog-handler-surface-tests-005 - catalog_validate_payload_propagates_schema_mismatch
// Purpose: Catalog-level payload validation propagates the type name in the error. Companion to phase1 #010; this one asserts the carried type name, not just the variant.

// CID:gateway-catalog-handler-surface-tests-006 - handle_returns_session_init_ack_for_valid_init
// Purpose: Drive `handle` directly as a function (not through the router) and pin the success path: 200, session/init_ack, schemaVersion at payload root, new session id at envelope level. This is the only test that pins the handler's type signature.

use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use gateway::{
    catalog::CatalogError,
    envelope::Envelope,
    transport::{post_message, AppState},
    Catalog, Registry,
};
use serde_json::{json, Value};
use std::sync::Arc;

// CID:gateway-catalog-handler-surface-tests-001 - catalog_load_returns_embedded_types
#[test]
fn catalog_load_returns_embedded_types() {
    let catalog = Catalog::load().expect("embedded catalog should load");
    // Every entry listed in MESSAGE_CATALOG.md (Phase 2 set) must be in the loaded catalog.
    for name in [
        "session/init",
        "session/link",
        "session/unlink",
        "browser/open",
        "tab/claim",
        "tab/release",
        "consent/request",
        "consent/response",
        "capability/invoke",
        "capability/result",
        "error",
    ] {
        assert!(
            catalog.contains(name),
            "embedded catalog missing entry {name}"
        );
    }
}

// CID:gateway-catalog-handler-surface-tests-002 - catalog_type_names_returns_complete_set
#[test]
fn catalog_type_names_returns_complete_set() {
    let catalog = Catalog::load().expect("embedded catalog should load");
    let names = catalog.type_names();
    for name in [
        "session/init",
        "session/link",
        "session/unlink",
        "browser/open",
        "tab/claim",
        "tab/release",
        "consent/request",
        "consent/response",
        "capability/invoke",
        "capability/result",
        "error",
    ] {
        assert!(
            names.iter().any(|n| n == name),
            "type_names() missing {name}; got {names:?}"
        );
    }
    // contains() and type_names() must agree — if a future refactor splits the
    // backing storage, the public listing could drift from the lookup table.
    let lookup_set: std::collections::HashSet<String> = names.into_iter().collect();
    for name in &lookup_set {
        assert!(
            catalog.contains(name),
            "type_names() lists {name} but contains() disagrees"
        );
    }
}

// CID:gateway-catalog-handler-surface-tests-003 - catalog_from_json_rejects_malformed_json
#[test]
fn catalog_from_json_rejects_malformed_json() {
    let result = Catalog::from_json(b"this is not json");
    assert!(
        matches!(result, Err(CatalogError::Json(_))),
        "expected CatalogError::Json, got {result:?}"
    );
}

// CID:gateway-catalog-handler-surface-tests-004 - catalog_from_json_rejects_invalid_schema
#[test]
fn catalog_from_json_rejects_invalid_schema() {
    // The embedded json-schema crate rejects "type": "not-a-real-type" at compile time.
    let bytes = br#"{
        "types": {
            "bad/type": { "payloadSchema": { "type": "not-a-real-type" } }
        }
    }"#;
    let result = Catalog::from_json(bytes);
    assert!(
        matches!(
            result,
            Err(CatalogError::SchemaCompile(ref t, _)) if t == "bad/type"
        ),
        "expected SchemaCompile(\"bad/type\", _), got {result:?}"
    );
}

// CID:gateway-catalog-handler-surface-tests-005 - catalog_validate_payload_propagates_schema_mismatch
#[test]
fn catalog_validate_payload_propagates_schema_mismatch() {
    let catalog = Catalog::load().expect("embedded catalog should load");
    // session/init requires sdkType + version + schemaVersion; omit sdkType to fail validation.
    let bad_payload: Value = json!({
        "schemaVersion": "1.0.0",
        "version": "1.0.0"
    });
    let result = catalog.validate_payload("session/init", &bad_payload);
    assert!(
        matches!(
            result,
            Err(CatalogError::SchemaCompile(ref t, _)) if t == "session/init"
        ),
        "expected SchemaCompile(\"session/init\", _), got {result:?}"
    );

    // And the type name MUST be carried even for types not in the catalog.
    let result = catalog.validate_payload("nope", &json!({}));
    assert!(
        matches!(
            result,
            Err(CatalogError::UnknownType(ref t)) if t == "nope"
        ),
        "expected UnknownType(\"nope\"), got {result:?}"
    );
}

// CID:gateway-catalog-handler-surface-tests-006 - handle_returns_session_init_ack_for_valid_init
#[tokio::test]
async fn handle_returns_session_init_ack_for_valid_init() {
    let registry = Arc::new(Registry::load().expect("registry should load"));
    let catalog = Arc::new(Catalog::load().expect("catalog should load"));
    let state = Arc::new(AppState { registry, catalog });

    let envelope = Envelope {
        msg_id: "m1".to_string(),
        msg_type: "session/init".to_string(),
        session: String::new(),
        payload: json!({
            "schemaVersion": "1.0.0",
            "sdkType": "browser",
            "version": "1.0.0"
        }),
    };

    let response = post_message::handle(State(state), Json(envelope)).await;
    assert_eq!(response.status(), StatusCode::OK);

    // The response body must be a JSON envelope — extract and inspect.
    let body_bytes = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .expect("body should collect");
    let body: Value = serde_json::from_slice(&body_bytes).expect("body should be JSON");

    assert_eq!(body["type"], "session/init_ack");
    assert_eq!(body["msgId"], "resp_m1");
    assert_eq!(body["session"], "sess_m1");
    assert_eq!(body["payload"]["schemaVersion"], "1.0.0");
    assert_eq!(body["payload"]["sdkType"], "browser");
    assert_eq!(body["payload"]["sessionId"], "sess_m1");
}
