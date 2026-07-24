/*
 * Code Map: Type-match dispatch + response envelope builder.
 * - dispatch: Type-match dispatch from a ParsedEnvelope to a registered handler. Returns the response (msg_type, payload) or AbpError::HandlerNotRegistered for catalog-known types whose handler pack has not shipped.
 * - response_envelope: Build the Envelope-shaped response that wraps a (msg_type, payload) tuple. msgId is prefixed with `resp_` so clients can correlate.
 *
 * CID Index:
 * CID:gateway-router-001 -> dispatch
 * CID:gateway-router-002 -> response_envelope
 * Quick lookup: rg -n "CID:gateway-router-" src/router.rs
 */

// CID:gateway-router-001 - dispatch
// Purpose: Type-match dispatch from a ParsedEnvelope to a registered handler. Returns the response (msg_type, payload) or AbpError::HandlerNotRegistered for catalog-known types whose handler pack has not shipped.
// Uses: handlers module; ParsedEnvelope from envelope.
// Used by: See CID Index above.

// CID:gateway-router-002 - response_envelope
// Purpose: Build the Envelope-shaped response that wraps a (msg_type, payload) tuple. msgId is prefixed with `resp_` so clients can correlate.
// Uses: Envelope struct from envelope.
// Used by: See CID Index above.

//! Type-based dispatch for parsed envelopes.
//!
//! Phase 1 ships one handler (`session/init`). Phase 2 will add the
//! rest from MESSAGE_CATALOG.md. Each match arm either calls the
//! handler and wraps its response into a response envelope, or
//! surfaces `HANDLER_NOT_REGISTERED` for catalog-known types whose
//! handler pack hasn't shipped yet.
//!
//! Future extension path: when more handlers land, swap this match
//! for a `HashMap<String, Box<dyn Handler>>` (with `async-trait`).
//! For a single handler, the match is the thinnest possible code.

use crate::envelope::Envelope;
use crate::error::AbpError;
use crate::handlers;
use serde_json::Value;

/// Dispatch a parsed envelope to its handler and return the response
/// envelope's payload plus the new session id (when a handler
/// mints one). The session id is `Some` only for handlers that issue
/// a session (currently just `session/init`); other handlers return
/// `None` and the caller's existing session (if any) is preserved.
///
/// Errors:
/// - `HANDLER_NOT_REGISTERED` — `type` is in the catalog but no handler
///   is registered. Phase 2's universal error responder wraps this.
// Discovered: dispatch: type-match dispatch from ParsedEnvelope to handler.
pub fn dispatch(
    parsed: &crate::envelope::ParsedEnvelope,
) -> Result<(String, Value, Option<String>), AbpError> {
    let msg_type = &parsed.envelope.msg_type;

    if msg_type == "session/init" {
        let (new_session_id, payload) = handlers::session_init_ack(parsed);
        let response_type = handlers::SESSION_INIT_ACK;
        return Ok((response_type.to_string(), payload, Some(new_session_id)));
    }

    // Catalog-known type with no handler yet. Phase 2 grows the
    // catalog and the catalog-driven HANDLER_NOT_REGISTERED path
    // widens here.
    Err(AbpError::HandlerNotRegistered(msg_type.clone()))
}

/// Wrap a handler result into the response envelope shape: every
/// response uses the same outer envelope. msgId is taken from the
/// request so the client can correlate replies.
///
/// `new_session_id` is `Some` for handshakes; when present, it
/// overrides the request's session on the response envelope so the
/// client learns its freshly-minted session id at envelope level
/// (per FLOW Flow 2 step 9).
// Discovered: response_envelope: wrap (msg_type, payload) into Envelope.
pub fn response_envelope(
    request: &Envelope,
    response_type: String,
    payload: Value,
    new_session_id: Option<String>,
) -> Envelope {
    let session = new_session_id.unwrap_or_else(|| request.session.clone());
    Envelope {
        msg_id: format!("resp_{}", request.msg_id),
        msg_type: response_type,
        session,
        payload,
    }
}
