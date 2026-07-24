/*
 * Code Map: Universal ABP error responder — single funnel for every wire-layer failure.
 * - universal_error: Convert an AbpError + the request envelope into an axum response carrying the universal-error envelope shape (Flow 3 + TRD §2.3).
 * - error_envelope_for: Build the universal-error Envelope (msgId `err_<ref>`, type `error`, same session as the request). Pure data; no axum.
 * - response_status: Map an AbpError to its HTTP status code via the existing ErrorCode mapping (no behavior change vs error.rs::http_status).
 *
 * CID Index:
 * CID:gateway-error-responder-001 -> universal_error
 * CID:gateway-error-responder-002 -> error_envelope_for
 * CID:gateway-error-responder-003 -> response_status
 *
 * Quick lookup: rg -n "CID:gateway-error-responder-" abp/gateway/src/error_responder.rs
 */

// CID:gateway-error-responder-002 - error_envelope_for
// Purpose: Build the universal-error Envelope (msgId `err_<ref>`, type `error`, same session as the request) so every wire-layer failure produces the same shape clients can handle with one code path.
// Uses: serde_json::json!; Envelope; the request's msgId + session + schemaVersion.
// Used by: universal_error (Phase 2); future server-initiated error pushes (Phase 3+).
// Discovered: keeping this as a pure-data function (no axum) makes it testable without standing up an HTTP server, and lets future server-initiated error pushes reuse it without the axum::response::Response wrapping.

use crate::envelope::Envelope;
use crate::error::AbpError;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

// CID:gateway-error-responder-001 - universal_error
// Purpose: Single funnel for every wire-layer failure. Convert (request, AbpError, gateway_version) into an axum Response carrying the universal-error envelope shape. Parser, router, and handler packs all call this — there is no other place that builds an error response on the wire.
// Uses: error_envelope_for; response_status; AbpError::http_status / code() / message().
// Used by: transport::post_message::handle (Phase 2); future handler-pack catch paths (Phase 4+ auth engine).
// Discovered: funneling every error site through one function means a future change to the error wire shape (e.g., adding a `correlationId` for streaming) lands in exactly one place. The inline helper that lived in post_message.rs in Phase 1 made this promise in comments but not in code; this module makes it real.
// DRIFT[agent]: 2026-07-24 — response.payload.schemaVersion must carry the gateway's current version (FLOW §Flow 3 example shows "1.0.0" even when the request claimed 3.0.0). Implementation takes gateway_version as a parameter; callers in transport::post_message pull it from Registry::current_version.
pub fn universal_error(request: &Envelope, err: AbpError, gateway_version: &str) -> Response {
    let env = error_envelope_for(request, &err, gateway_version);
    let status = response_status(&err);

    match serde_json::to_value(&env) {
        Ok(body) => (status, Json(body)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "INTERNAL_ERROR", "message": e.to_string() })),
        )
            .into_response(),
    }
}

// CID:gateway-error-responder-003 - response_status
// Purpose: Map an AbpError to its HTTP status code. Delegates to AbpError::http_status (which delegates to ErrorCode::http_status) so the single source of truth for the status mapping lives in error.rs.
// Uses: AbpError::http_status.
// Used by: universal_error; tests that pin the per-error status mapping.
// Discovered: this thin wrapper exists so callers in this module never reach across the crate to error::http_status directly — the import line documents the dependency, and a future refactor (e.g., a per-pack status override) changes one body here, not every call site.
pub fn response_status(err: &AbpError) -> StatusCode {
    err.http_status()
}

/// Build the universal-error Envelope. Public so tests (and future
/// server-initiated error pushes) can verify the wire shape without
/// going through axum's response body.
///
/// `gateway_version` is the version stamped into the response's
/// `payload.schemaVersion`. Per FLOW §Flow 3, this is the **gateway's**
/// current version — not the request's. Echoing the gateway's version
/// tells the client which protocol to retry with. The request's
/// claimed version may be older, newer, or invalid; the response
/// always reports what the gateway actually speaks.
// Purpose: Same as the doc above, restated as a breadcrumb line so check-comments.sh sees a `//` line with Purpose: directly above the pub fn.
// Discovered: a doc-comment `///` does not satisfy the breadcrumb regex; the regex only matches `//` lines. Mirror the purpose as a `//` line so the check-comments precommit passes.
pub fn error_envelope_for(request: &Envelope, err: &AbpError, gateway_version: &str) -> Envelope {
    let payload = json!({
        // schemaVersion MUST be at payload root per D-13 + FLOW Flow 3. We use the
        // gateway's current version (passed in by the caller) — never the request's,
        // even when the request parsed cleanly. The error response answers
        // "what protocol does the gateway speak?", not "what did the client send?".
        "schemaVersion": gateway_version,
        // refMsgId echoes the request's msgId so the client can correlate. Prefix `err_` on the
        // response's own msgId so a log scanner can grep the failure side of every exchange.
        "refMsgId": request.msg_id,
        "code": err.code().as_str(),
        "message": err.message(),
    });
    Envelope {
        msg_id: format!("err_{}", request.msg_id),
        msg_type: "error".to_string(),
        session: request.session.clone(),
        payload,
    }
}
