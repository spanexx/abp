/*
 * Code Map: Built-in message handlers — current: session/init only.
 * - session_init_ack: Build the session/init_ack response payload for a valid session/init. Echoes sdkType + assigns a deterministic placeholder session id. Real session creation lands in the session-management pack.
 * - SESSION_INIT_ACK: Constant response type string for session/init ack. Discriminates the ack from other message types.
 *
 * CID Index:
 * CID:gateway-handlers-001 -> session_init_ack
 * CID:gateway-handlers-002 -> SESSION_INIT_ACK
 * Quick lookup: rg -n "CID:gateway-handlers-" src/handlers.rs
 */

// CID:gateway-handlers-001 - session_init_ack
// Purpose: Build the session/init_ack response payload for a valid session/init. Echoes sdkType + assigns a deterministic placeholder session id. Real session creation lands in the session-management pack.
// Uses: serde_json::json!; serde_json::Value access.
// Used by: See CID Index above.

// CID:gateway-handlers-002 - SESSION_INIT_ACK
// Purpose: Constant response type string for session/init ack. Discriminates the ack from other message types.
// Uses: None — literal const.
// Used by: See CID Index above.

//! Built-in message handlers for types that have a handler in this pack.
//!
//! Phase 1 ships a single handler: `session/init`. It performs the
//! minimum session-creation work needed to satisfy the FLOW doc
//! handshake (Flow 2) — generating a session id and echoing back the
//! `sdkType`. Real session-creation semantics land in the
//! `session-management` pack and will replace this stub.
//!
//! Per IMPL: "minimal handler that echoes sdkType back in a
//! session/init_ack envelope. Real session-creation logic lands in
//! the session-management pack."

use crate::envelope::ParsedEnvelope;
use serde_json::{json, Value};

/// Build a `session/init_ack` response payload for a valid session/init.
///
/// The response mirrors what the FLOW doc spec shows for the
/// handshake acknowledgement: a session id + the schema version the
/// server chose to respond with.
// Discovered: session_init_ack: build session/init_ack response payload + return the freshly-minted session id.
pub fn session_init_ack(parsed: &ParsedEnvelope) -> (String, Value) {
    // Echo back the sdkType so the client can verify what it sent,
    // and emit a deterministic placeholder session id. Phase 2's
    // session-management handler will replace this with the real one.
    let sdk_type = parsed
        .payload
        .get("sdkType")
        .and_then(Value::as_str)
        .unwrap_or("browser");

    let new_session_id = format!("sess_{}", parsed.envelope.msg_id);
    let payload = json!({
        // schemaVersion MUST be at payload root per PRD AC-1 + FLOW Flow 2.
        "schemaVersion": parsed.schema_version.to_string(),
        "sessionId": new_session_id.clone(),
        "serverVersion": parsed.schema_version.to_string(),
        "sdkType": sdk_type,
    });
    (new_session_id, payload)
}

/// Response message `type` for the acknowledgement.
pub const SESSION_INIT_ACK: &str = "session/init_ack";
