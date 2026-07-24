/*
 * Code Map: Envelope + ParsedEnvelope wire types.
 * - Envelope: Raw envelope shape — { msgId, type, session, payload } — as it arrives on the wire. schemaVersion lives inside payload, per D-13.
 * - ParsedEnvelope: Envelope + parsed semver::Version extracted from payload.schemaVersion. What handlers receive after the parser passes.
 * - Envelope::schema_version_str: Read payload.schemaVersion as Option<&str>.
 * - Envelope::is_initial_handshake: True if session is empty. Used in Flow 7 auth-required enforcement (Phase 4).
 *
 * CID Index:
 * CID:gateway-envelope-001 -> Envelope
 * CID:gateway-envelope-002 -> ParsedEnvelope
 * CID:gateway-envelope-003 -> Envelope::schema_version_str
 * CID:gateway-envelope-004 -> Envelope::is_initial_handshake
 * Quick lookup: rg -n "CID:gateway-envelope-" src/envelope.rs
 */

// CID:gateway-envelope-001 - Envelope
// Purpose: Raw envelope shape — { msgId, type, session, payload } — as it arrives on the wire. schemaVersion lives inside payload, per D-13.
// Uses: serde::Serialize + Deserialize derives; serde_json::Value for payload.
// Used by: See CID Index above.

// CID:gateway-envelope-002 - ParsedEnvelope
// Purpose: Envelope + parsed semver::Version extracted from payload.schemaVersion. What handlers receive after the parser passes.
// Uses: semver::Version; existing Envelope.
// Used by: See CID Index above.

// CID:gateway-envelope-003 - Envelope::schema_version_str
// Purpose: Read payload.schemaVersion as Option<&str>.
// Uses: serde_json::Value::get + Value::as_str.
// Used by: See CID Index above.

// CID:gateway-envelope-004 - Envelope::is_initial_handshake
// Purpose: True if session is empty. Used in Flow 7 auth-required enforcement (Phase 4).
// Uses: String::is_empty.
// Used by: See CID Index above.

//! ABP envelope + payload wire types.
//!
//! Per TRD §2.2, an ABP envelope is the outer shape every message
//! takes. Envelope carries only wire-management fields (msgId,
//! msgType, session). The schema-bearing `schemaVersion` lives inside
//! `payload`, not at envelope root (D-13).
//!
//! Parser layer: `Envelope` is what comes off the wire (via the axum
//! Json extractor). After validation the parser produces `ParsedEnvelope`
//! carrying the same shape plus a parsed `schemaVersion` extracted
//! from payload. Handlers receive `ParsedEnvelope`.

use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Raw envelope as it arrives on the wire.
///
/// All fields are required by the wire format. Missing or wrong-typed
/// fields cause `MALFORMED_ENVELOPE` at parse time.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Discovered: Envelope: raw wire shape (msgId, type, session, payload).
pub struct Envelope {
    #[serde(rename = "msgId")]
    pub msg_id: String,
    #[serde(rename = "type")]
    pub msg_type: String,
    pub session: String,
    pub payload: Value,
}

/// Envelope + parsed schemaVersion, produced by the parser layer.
///
/// `schema_version` is extracted from `payload.schemaVersion` and
/// parsed as semver. Handlers + the version check both consume this.
#[derive(Debug, Clone, PartialEq)]
// Discovered: ParsedEnvelope: envelope + parsed semver schemaVersion.
pub struct ParsedEnvelope {
    pub envelope: Envelope,
    /// Already-converted semver; missing or invalid field means the
    /// parser rejects before reaching this point.
    pub schema_version: semver::Version,
    /// The full payload (still has `schemaVersion` key inside it).
    /// Handlers may use `envelope.payload` directly.
    pub payload: Value,
}

impl Envelope {
    /// Extract the `payload.schemaVersion` string if present.
    pub fn schema_version_str(&self) -> Option<&str> {
        self.payload.get("schemaVersion").and_then(Value::as_str)
    }

    /// Convenience: true if `session` field is empty (used to enforce
    /// the handshake-only-allowed-empty-session rule from Flow 7).
    pub fn is_initial_handshake(&self) -> bool {
        self.session.is_empty()
    }
}

/// HTTP status code for a successful ABP response.
///
/// Currently a type alias; will become an enum when the universal
/// error responder (Phase 2) wires per-error code mapping here.
pub type ResponseStatus = StatusCode;
