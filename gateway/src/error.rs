//! Universal ABP error type.
//!
//! One enum covers every wire-layer failure mode. Each variant maps to:
//!   - a stable error `code` string (serialized into the response envelope
//!     as `payload.code`),
//!   - an HTTP status code (returned to the caller).
//!
//! The codes are spelled in `SCREAMING_SNAKE_CASE` and match the catalog
//! in TRD §2.3 verbatim.

/*
 * Code Map: Universal ABP error — types, codes, status mapping, payload shape
 * - ErrorCode:     stable SCREAMING_SNAKE_CASE string identifier per AbpError variant; maps to StatusCode via http_status().
 * - AbpError:      top-level error enum; one variant per wire-layer failure mode from TRD §2.3.
 * - ErrorPayload:  the serializable shape of the universal error envelope's `payload` field.
 *
 * CID Index:
 * CID:gateway-error-001 -> ErrorCode
 * CID:gateway-error-002 -> AbpError
 * CID:gateway-error-003 -> ErrorPayload
 *
 * Quick lookup: rg -n "CID:gateway-error-" abp/gateway/src/error.rs
 */

use axum::http::StatusCode;
use serde::Serialize;
use thiserror::Error;

// CID:gateway-error-001 - ErrorCode
// Purpose: Stable string identifier per AbpError variant. Surfaces in the universal error payload's `code` field.
// Uses: None — pure enum, no derives.
// Used by: AbpError::code(); ErrorPayload.code field; future error_responder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    /// `payload.schemaVersion` is out of range or unknown.
    VersionUnsupported,
    /// Required envelope/payload fields missing or wrong-typed.
    MalformedEnvelope,
    /// Message `type` is not in the catalog.
    UnknownType,
    /// Payload failed catalog-driven JSON-Schema validation.
    PayloadValidationFailed,
    /// Auth engine rejected the request.
    AuthRequired,
    /// Registered handler pack threw or timed out.
    HandlerFailed,
    /// Type is in catalog but no handler is registered (distinct from UnknownType).
    HandlerNotRegistered,
    /// Gateway caught an unexpected exception.
    InternalError,
}

impl ErrorCode {
    /// String form serialized into the universal error payload.
    pub fn as_str(&self) -> &'static str {
        match self {
            ErrorCode::VersionUnsupported => "VERSION_UNSUPPORTED",
            ErrorCode::MalformedEnvelope => "MALFORMED_ENVELOPE",
            ErrorCode::UnknownType => "UNKNOWN_TYPE",
            ErrorCode::PayloadValidationFailed => "PAYLOAD_VALIDATION_FAILED",
            ErrorCode::AuthRequired => "AUTH_REQUIRED",
            ErrorCode::HandlerFailed => "HANDLER_FAILED",
            ErrorCode::HandlerNotRegistered => "HANDLER_NOT_REGISTERED",
            ErrorCode::InternalError => "INTERNAL_ERROR",
        }
    }

    /// HTTP status code mapped per TRD §2.3.
    pub fn http_status(&self) -> StatusCode {
        match self {
            // Unknown handler for a known type — 501: gateway does not implement.
            ErrorCode::HandlerNotRegistered => StatusCode::NOT_IMPLEMENTED,
            // Handler caught an exception — 500.
            ErrorCode::HandlerFailed | ErrorCode::InternalError => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            // Auth-required — 401.
            ErrorCode::AuthRequired => StatusCode::UNAUTHORIZED,
            // Everything else is a client-side validation error — 400.
            ErrorCode::VersionUnsupported
            | ErrorCode::MalformedEnvelope
            | ErrorCode::UnknownType
            | ErrorCode::PayloadValidationFailed => StatusCode::BAD_REQUEST,
        }
    }
}

/// Top-level error type for the wire layer.
// CID:gateway-error-002 - AbpError
// Purpose: Top-level error type for every wire-layer failure mode. Maps 1:1 to ErrorCode and through ErrorCode to HTTP status.
// Uses: thiserror::Error derive; Display from #[error("...")] attributes.
// Used by: future parser/validator/dispatcher in Phase 1+; main.rs logs and exits non-zero on startup failures.
#[derive(Debug, Error)]
pub enum AbpError {
    #[error("protocol version not supported: {0}")]
    VersionUnsupported(String),

    #[error("malformed envelope: {0}")]
    MalformedEnvelope(String),

    #[error("unknown message type: {0}")]
    UnknownType(String),

    #[error("payload validation failed: {0}")]
    PayloadValidationFailed(String),

    #[error("auth required: {0}")]
    AuthRequired(String),

    #[error("handler for message type {0} threw: {1}")]
    HandlerFailed(String, String),

    #[error("no handler registered for catalog-known type: {0}")]
    HandlerNotRegistered(String),

    #[error("internal gateway error: {0}")]
    InternalError(String),
}

impl AbpError {
    /// Stable error code for this variant.
    pub fn code(&self) -> ErrorCode {
        match self {
            AbpError::VersionUnsupported(_) => ErrorCode::VersionUnsupported,
            AbpError::MalformedEnvelope(_) => ErrorCode::MalformedEnvelope,
            AbpError::UnknownType(_) => ErrorCode::UnknownType,
            AbpError::PayloadValidationFailed(_) => ErrorCode::PayloadValidationFailed,
            AbpError::AuthRequired(_) => ErrorCode::AuthRequired,
            AbpError::HandlerFailed(_, _) => ErrorCode::HandlerFailed,
            AbpError::HandlerNotRegistered(_) => ErrorCode::HandlerNotRegistered,
            AbpError::InternalError(_) => ErrorCode::InternalError,
        }
    }

    /// HTTP status for this variant.
    pub fn http_status(&self) -> StatusCode {
        self.code().http_status()
    }

    /// Human-readable message suitable for the universal error payload.
    pub fn message(&self) -> String {
        self.to_string()
    }
}

/// The shape of the `payload` inside a universal error response envelope.
///
/// Serializes only the wire-relevant fields. The envelope itself adds
/// `msgId`, `type: "error"`, and `session`.
// CID:gateway-error-003 - ErrorPayload
// Purpose: Serializable shape of the universal error response envelope's `payload` field (schemaVersion + refMsgId + code + message).
// Uses: serde::Serialize derive.
// Used by: future error_responder module (Phase 1+).
// Discovered: ErrorPayload: serialize schemaVersion (not schema_version) and refMsgId (not ref_msg_id) on the wire — they MUST carry the wire-level camelCase names exactly.
#[derive(Debug, Serialize)]
pub struct ErrorPayload<'a> {
    /// Always present in the wire layer's response.
    #[serde(rename = "schemaVersion")]
    pub schema_version: &'a str,
    /// Echoes the failed message's `msgId`. Empty string if unknown.
    #[serde(rename = "refMsgId")]
    pub ref_msg_id: &'a str,
    /// Stable error code.
    pub code: &'a str,
    /// Human-readable detail.
    pub message: &'a str,
}
