/*
 * Code Map: AbpError + ErrorCode public-surface tests — pin every variant's mapping.
 * - abp_error_code_returns_matching_error_code_per_variant: Pin AbpError::code() for every variant. The mapping is 1:1 with the enum arms; pin so a future variant addition cannot silently drop the mapping.
 * - abp_error_http_status_per_variant: Pin AbpError::http_status() directly. phase2 already pins the same mapping through error_responder; this is the layer below it.
 * - abp_error_message_carries_variant_data: Pin that AbpError::message() (the universal-error payload's `message` field source) propagates the variant's data — without this, a refactor that swaps message() for a hardcoded string would lose handler-exception detail.
 * - error_code_as_str_pins_wire_strings: Pin ErrorCode::as_str() — the stable string the wire sees as `payload.code`. TRD §2.3 lists these verbatim; a typo here breaks every SDK.
 * - error_code_http_status_pins_per_variant: Pin ErrorCode::http_status() directly. Companion to the AbpError-level pin above; defends the indirection layer in case error.rs is refactored.
 *
 * CID Index:
 * CID:gateway-error-surface-tests-001 -> abp_error_code_returns_matching_error_code_per_variant
 * CID:gateway-error-surface-tests-002 -> abp_error_http_status_per_variant
 * CID:gateway-error-surface-tests-003 -> abp_error_message_carries_variant_data
 * CID:gateway-error-surface-tests-004 -> error_code_as_str_pins_wire_strings
 * CID:gateway-error-surface-tests-005 -> error_code_http_status_pins_per_variant
 *
 * Quick lookup: rg -n "CID:gateway-error-surface-tests-" abp/gateway/tests/error_surface.rs
 */

// CID:gateway-error-surface-tests-001 - abp_error_code_returns_matching_error_code_per_variant
// Purpose: Pin AbpError::code() for every variant. A new variant added to AbpError without a matching arm in code() would compile (exhaustive match only covers used variants) and silently map to whatever the missing arm returns — pin the full set.

// CID:gateway-error-surface-tests-002 - abp_error_http_status_per_variant
// Purpose: Pin AbpError::http_status() at the source. phase2 pins the same mapping through error_responder::response_status; this is the layer underneath.

// CID:gateway-error-surface-tests-003 - abp_error_message_carries_variant_data
// Purpose: Pin that the `message` field of the universal-error envelope carries the variant data. Handler exception detail, version string, type name — all must propagate.

// CID:gateway-error-surface-tests-004 - error_code_as_str_pins_wire_strings
// Purpose: Pin the SCREAMING_SNAKE_CASE wire strings. TRD §2.3 lists these verbatim; an SDK written against one name cannot survive a typo in another.

// CID:gateway-error-surface-tests-005 - error_code_http_status_pins_per_variant
// Purpose: Companion to test #002 — pin at the ErrorCode layer in case error.rs is refactored to compute status from code rather than re-declaring the mapping.

use axum::http::StatusCode;
use gateway::error::{AbpError, ErrorCode};

// CID:gateway-error-surface-tests-001 - abp_error_code_returns_matching_error_code_per_variant
#[test]
fn abp_error_code_returns_matching_error_code_per_variant() {
    assert_eq!(
        AbpError::VersionUnsupported("v".into()).code(),
        ErrorCode::VersionUnsupported
    );
    assert_eq!(
        AbpError::MalformedEnvelope("e".into()).code(),
        ErrorCode::MalformedEnvelope
    );
    assert_eq!(
        AbpError::UnknownType("t".into()).code(),
        ErrorCode::UnknownType
    );
    assert_eq!(
        AbpError::PayloadValidationFailed("p".into()).code(),
        ErrorCode::PayloadValidationFailed
    );
    assert_eq!(
        AbpError::AuthRequired("a".into()).code(),
        ErrorCode::AuthRequired
    );
    assert_eq!(
        AbpError::HandlerFailed("t".into(), "boom".into()).code(),
        ErrorCode::HandlerFailed
    );
    assert_eq!(
        AbpError::HandlerNotRegistered("t".into()).code(),
        ErrorCode::HandlerNotRegistered
    );
    assert_eq!(
        AbpError::InternalError("i".into()).code(),
        ErrorCode::InternalError
    );
}

// CID:gateway-error-surface-tests-002 - abp_error_http_status_per_variant
#[test]
fn abp_error_http_status_per_variant() {
    assert_eq!(
        AbpError::VersionUnsupported("v".into()).http_status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        AbpError::MalformedEnvelope("e".into()).http_status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        AbpError::UnknownType("t".into()).http_status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        AbpError::PayloadValidationFailed("p".into()).http_status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        AbpError::AuthRequired("a".into()).http_status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        AbpError::HandlerFailed("t".into(), "boom".into()).http_status(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert_eq!(
        AbpError::HandlerNotRegistered("t".into()).http_status(),
        StatusCode::NOT_IMPLEMENTED
    );
    assert_eq!(
        AbpError::InternalError("i".into()).http_status(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
}

// CID:gateway-error-surface-tests-003 - abp_error_message_carries_variant_data
#[test]
fn abp_error_message_carries_variant_data() {
    // VersionUnsupported carries the offending version string.
    let msg = AbpError::VersionUnsupported("3.0.0".into()).message();
    assert!(
        msg.contains("3.0.0"),
        "version string must propagate: {msg}"
    );

    // UnknownType carries the offending type name.
    let msg = AbpError::UnknownType("made_up".into()).message();
    assert!(msg.contains("made_up"), "type name must propagate: {msg}");

    // HandlerFailed carries BOTH the type name and the exception detail — the SDK
    // needs the detail to diagnose what the handler threw.
    let msg = AbpError::HandlerFailed("session/init".into(), "boom".into()).message();
    assert!(msg.contains("session/init"), "type must propagate: {msg}");
    assert!(
        msg.contains("boom"),
        "exception detail must propagate: {msg}"
    );
}

// CID:gateway-error-surface-tests-004 - error_code_as_str_pins_wire_strings
#[test]
fn error_code_as_str_pins_wire_strings() {
    assert_eq!(
        ErrorCode::VersionUnsupported.as_str(),
        "VERSION_UNSUPPORTED"
    );
    assert_eq!(ErrorCode::MalformedEnvelope.as_str(), "MALFORMED_ENVELOPE");
    assert_eq!(ErrorCode::UnknownType.as_str(), "UNKNOWN_TYPE");
    assert_eq!(
        ErrorCode::PayloadValidationFailed.as_str(),
        "PAYLOAD_VALIDATION_FAILED"
    );
    assert_eq!(ErrorCode::AuthRequired.as_str(), "AUTH_REQUIRED");
    assert_eq!(ErrorCode::HandlerFailed.as_str(), "HANDLER_FAILED");
    assert_eq!(
        ErrorCode::HandlerNotRegistered.as_str(),
        "HANDLER_NOT_REGISTERED"
    );
    assert_eq!(ErrorCode::InternalError.as_str(), "INTERNAL_ERROR");
}

// CID:gateway-error-surface-tests-005 - error_code_http_status_pins_per_variant
#[test]
fn error_code_http_status_pins_per_variant() {
    assert_eq!(
        ErrorCode::VersionUnsupported.http_status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        ErrorCode::MalformedEnvelope.http_status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        ErrorCode::UnknownType.http_status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        ErrorCode::PayloadValidationFailed.http_status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        ErrorCode::AuthRequired.http_status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        ErrorCode::HandlerFailed.http_status(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert_eq!(
        ErrorCode::HandlerNotRegistered.http_status(),
        StatusCode::NOT_IMPLEMENTED
    );
    assert_eq!(
        ErrorCode::InternalError.http_status(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
}
