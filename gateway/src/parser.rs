/*
 * Code Map: Wire validation chain — version + payload + type.
 * - ABP_PACK: Constant pack name used for the version check. Wire layer centralizes version acceptance on the registry's `abp-protocol` entry.
 * - parse_envelope: Validation chain: payload-is-object -> schemaVersion-present -> registry-accepted -> catalog-contains-type -> catalog-validates-payload. Each step returns a different AbpError variant mapped to its HTTP status by error.rs.
 *
 * CID Index:
 * CID:gateway-parser-001 -> ABP_PACK
 * CID:gateway-parser-002 -> parse_envelope
 * Quick lookup: rg -n "CID:gateway-parser-" src/parser.rs
 */

// CID:gateway-parser-001 - ABP_PACK
// Purpose: Constant pack name used for the version check. Wire layer centralizes version acceptance on the registry's `abp-protocol` entry.
// Uses: None.
// Used by: See CID Index above.

// CID:gateway-parser-002 - parse_envelope
// Purpose: Validation chain: payload-is-object -> schemaVersion-present -> registry-accepted -> catalog-contains-type -> catalog-validates-payload. Each step returns a different AbpError variant mapped to its HTTP status by error.rs.
// Uses: semver::Version::parse; Registry::is_accepted; Catalog::contains + validate_payload.
// Used by: See CID Index above.

//! Validation chain for an ABP envelope arriving on the wire.
//!
//! Per IMPL §3 Phase 1 Backend tasks: parse envelope fields, reject
//! missing ones (`MALFORMED_ENVELOPE`), require `payload.schemaVersion`,
//! reject out-of-range or unknown versions (`VERSION_UNSUPPORTED`),
//! look up `type` in the catalog (`UNKNOWN_TYPE`), and validate the
//! payload against the catalog's schema (`PAYLOAD_VALIDATION_FAILED`).
//!
//! Output is either `ParsedEnvelope` (success) or `AbpError` (one of
//! the codes above, with HTTP status mapping inherited from the
//! variant).

use crate::catalog::Catalog;
use crate::envelope::ParsedEnvelope;
use crate::error::AbpError;
use crate::registry::Registry;

/// Default pack used for the version check. The wire layer
/// centralizes version acceptance on the registry's `abp-protocol`
/// entry — every payload's `schemaVersion` is checked against it.
const ABP_PACK: &str = "abp-protocol";

/// Apply the validation chain to a raw Envelope.
///
/// Order matters:
/// 1. Required wire fields present (already enforced by serde_json
///    when Envelope is deserialized — we re-check payload explicitly
///    here because Envelope accepts arbitrary JSON in payload).
/// 2. `payload.schemaVersion` is a string.
/// 3. Version is parseable + within the registry's range.
/// 4. Catalog knows the message `type`.
/// 5. Payload validates against the catalog's schema.
// Discovered: parse_envelope: validation chain (5 steps) -> Result.
pub fn parse_envelope(
    envelope: &crate::envelope::Envelope,
    registry: &Registry,
    catalog: &Catalog,
) -> Result<ParsedEnvelope, AbpError> {
    // Step 1: payload must exist with the required shape. Envelope
    // already requires `payload` to be present (Object), but we also
    // need to confirm it's an object (not null / array / etc.).
    let payload = &envelope.payload;
    if !payload.is_object() {
        return Err(AbpError::MalformedEnvelope(
            "payload must be a JSON object".into(),
        ));
    }

    // Step 2: schemaVersion must be present as a string.
    let version_str = envelope.schema_version_str().ok_or_else(|| {
        AbpError::MalformedEnvelope("payload.schemaVersion is missing or not a string".into())
    })?;

    // Step 3: parse + range check via the registry.
    let version = semver::Version::parse(version_str).map_err(|_| {
        AbpError::MalformedEnvelope(format!(
            "payload.schemaVersion '{}' is not a valid semver string",
            version_str
        ))
    })?;

    let accepted = registry
        .is_accepted(ABP_PACK, &version)
        .map_err(|e| AbpError::InternalError(format!("registry lookup failed: {e}")))?;
    if !accepted {
        return Err(AbpError::VersionUnsupported(format!(
            "schemaVersion {} not accepted by pack '{}'",
            version, ABP_PACK
        )));
    }

    // Step 4: type must be in the catalog.
    if !catalog.contains(&envelope.msg_type) {
        return Err(AbpError::UnknownType(envelope.msg_type.clone()));
    }

    // Step 5: validate payload against the catalog's JSON Schema.
    catalog
        .validate_payload(&envelope.msg_type, payload)
        .map_err(|e| match e {
            crate::catalog::CatalogError::UnknownType(_) => {
                AbpError::UnknownType(envelope.msg_type.clone())
            }
            other => AbpError::PayloadValidationFailed(other.to_string()),
        })?;

    // Strip the schemaVersion out of the payload before handing it to
    // the handler? No — handlers may need to inspect it for
    // capability-invoke shapes later. Pass the full payload.
    Ok(ParsedEnvelope {
        envelope: envelope.clone(),
        schema_version: version,
        payload: payload.clone(),
    })
}
