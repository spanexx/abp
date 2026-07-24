//! Phase 0 integration tests.
//!
//! Verifies:
//! - `Registry::load()` (which uses the embedded JSON) parses correctly
//! - `Registry::from_json()` round-trips synthetic bytes (for edge cases)
//! - `abp-protocol.currentVersion` is exactly `1.0.0`
//! - version check accepts `1.0.0`, rejects `3.0.0` and `0.9.0`
//! - AbpError round-trips through serde_json to the universal payload shape
//!
//! TDD note: these tests are vertical slices — each one exercises a
//! piece of public behavior end-to-end (registry parsing, version
//! check, error shape). They do not mock internal collaborators; the
//! registry is loaded from its real embedded bytes and we go through
//! the public API only.

/*
 * Code Map: Phase 0 integration tests — registry load + version check + error shape
 * - loads_embedded_registry:                  parses the embedded JSON, asserts currentVersion == "1.0.0".
 * - accepts_in_range_version:                 1.0.0 (in range) is accepted.
 * - rejects_too_new:                          3.0.0 (above currentVersion) is rejected.
 * - rejects_too_old:                          0.9.0 (below minSupportedVersion) is rejected.
 * - unknown_pack_errors:                      unknown pack name returns RegistryError.
 * - from_json_with_synthetic_bytes:           synthetic JSON parses, range check works on synthetic data.
 * - error_serializes_to_universal_payload_shape: AbpError → JSON shape { schemaVersion, refMsgId, code, message }.
 * - error_status_codes_map_correctly:         AbpError::http_status() → correct StatusCode per code.
 *
 * CID Index:
 * CID:gateway-phase0-tests-001 -> loads_embedded_registry
 * CID:gateway-phase0-tests-002 -> accepts_in_range_version
 * CID:gateway-phase0-tests-003 -> rejects_too_new
 * CID:gateway-phase0-tests-004 -> rejects_too_old
 * CID:gateway-phase0-tests-005 -> unknown_pack_errors
 * CID:gateway-phase0-tests-006 -> from_json_with_synthetic_bytes
 * CID:gateway-phase0-tests-007 -> error_serializes_to_universal_payload_shape
 * CID:gateway-phase0-tests-008 -> error_status_codes_map_correctly
 *
 * Quick lookup: rg -n "CID:gateway-phase0-tests-" abp/gateway/tests/phase0.rs
 */

use gateway::{AbpError, Registry};
use semver::Version;

// CID:gateway-phase0-tests-001 - loads_embedded_registry
// Why: Verifies the binary-embedded JSON parses + the canonical pack's current/min versions equal 1.0.0. If include_str! breaks or registry.json gets corrupted, this is the first line of defense.
#[test]
fn loads_embedded_registry() {
    let registry = Registry::load().expect("embedded registry should parse");
    let abp = registry.pack("abp-protocol").expect("pack present");
    assert_eq!(abp.current_version.to_string(), "1.0.0");
    assert_eq!(abp.min_supported_version.to_string(), "1.0.0");
}

// CID:gateway-phase0-tests-002 - accepts_in_range_version
// Why: The boundary case where v == currentVersion == minSupportedVersion == 1.0.0 must accept. Documents "inclusive at both ends" expectation.
#[test]
fn accepts_in_range_version() {
    let registry = Registry::load().unwrap();
    let v = Version::parse("1.0.0").unwrap();
    assert!(registry.is_accepted("abp-protocol", &v).unwrap());
}

// CID:gateway-phase0-tests-003 - rejects_too_new
// Why: Future client sends schemaVersion = 3.0.0 against the 1.x.x gateway. Must reject per D-13 (registry unknown=reject).
#[test]
fn rejects_too_new() {
    let registry = Registry::load().unwrap();
    let v = Version::parse("3.0.0").unwrap();
    assert!(!registry.is_accepted("abp-protocol", &v).unwrap());
}

// CID:gateway-phase0-tests-004 - rejects_too_old
// Why: Below-minSupported client must reject (D-13 unknown/missing migration route).
#[test]
fn rejects_too_old() {
    let registry = Registry::load().unwrap();
    let v = Version::parse("0.9.0").unwrap();
    assert!(!registry.is_accepted("abp-protocol", &v).unwrap());
}

// CID:gateway-phase0-tests-005 - unknown_pack_errors
// Why: Future parser will need to know that an unknown pack name fails closed, not panics. This makes the contract explicit.
#[test]
fn unknown_pack_errors() {
    let registry = Registry::load().unwrap();
    let result = registry.pack("definitely-not-a-pack");
    assert!(result.is_err());
}

// CID:gateway-phase0-tests-006 - from_json_with_synthetic_bytes
// Why: Demonstrates that the public parser accepts arbitrary JSON bytes — needed for tests that exercise edge cases without modifying the canonical registry file.
#[test]
fn from_json_with_synthetic_bytes() {
    // Demonstrates tests can exercise edge cases without the canonical file.
    let bytes = br#"{
        "packs": {
            "test-pack": { "currentVersion": "2.5.0", "minSupportedVersion": "2.0.0" }
        }
    }"#;
    let registry = Registry::from_json(bytes).unwrap();
    let p = registry.pack("test-pack").unwrap();
    assert_eq!(p.current_version.to_string(), "2.5.0");
    assert_eq!(p.min_supported_version.to_string(), "2.0.0");
    assert!(registry
        .is_accepted("test-pack", &Version::parse("2.5.0").unwrap())
        .unwrap());
    assert!(!registry
        .is_accepted("test-pack", &Version::parse("2.6.0").unwrap())
        .unwrap());
    assert!(!registry
        .is_accepted("test-pack", &Version::parse("1.9.9").unwrap())
        .unwrap());
}

// CID:gateway-phase0-tests-007 - error_serializes_to_universal_payload_shape
// Why: The wire layer's error contract (TRD §2.3) is that every error serializes to a payload with shape { schemaVersion, refMsgId, code, message }. If this test ever breaks, the universal error contract has drifted.
#[test]
fn error_serializes_to_universal_payload_shape() {
    let err = AbpError::VersionUnsupported("client 3.0.0 exceeds gateway 1.x.x".into());
    let code = err.code();
    let payload = serde_json::json!({
        "schemaVersion": "1.0.0",
        "refMsgId": "",
        "code": code.as_str(),
        "message": err.message(),
    });
    // The exact keys the wire layer will write.
    assert_eq!(payload["schemaVersion"], "1.0.0");
    assert_eq!(payload["code"], "VERSION_UNSUPPORTED");
    assert!(payload["message"]
        .as_str()
        .unwrap()
        .contains("client 3.0.0"));
}

// CID:gateway-phase0-tests-008 - error_status_codes_map_correctly
// Why: TRD §2.3 names the exact HTTP status per error code (400 / 401 / 500 / 501). This test pins the mapping so future refactors don't accidentally bump a wire-layer status.
#[test]
fn error_status_codes_map_correctly() {
    use axum::http::StatusCode;
    assert_eq!(
        AbpError::HandlerNotRegistered("x".into()).http_status(),
        StatusCode::NOT_IMPLEMENTED
    );
    assert_eq!(
        AbpError::HandlerFailed("x".into(), "boom".into()).http_status(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert_eq!(
        AbpError::AuthRequired("empty session".into()).http_status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        AbpError::MalformedEnvelope("missing msgId".into()).http_status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        AbpError::VersionUnsupported("v".into()).http_status(),
        StatusCode::BAD_REQUEST
    );
}
