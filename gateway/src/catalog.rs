/*
 * Code Map: Message-type catalog for the wire layer — embedded JSON, jsonschema validation.
 * - CatalogError: Load + validate failure modes for the wire catalog.
 * - Catalog: In-memory HashMap of type name to compiled Validator; sole authority on payload shape per type.
 * - Catalog::load: Production entry — parses the embedded JSON catalog.
 * - Catalog::from_json: Bytes-in / Catalog-out for tests.
 * - Catalog::contains / type_names: Public inspection helpers.
 * - Catalog::validate_payload: Validate an incoming payload. Returns CatalogError::UnknownType if the type is not in the catalog, otherwise propagates the first schema error.
 *
 * CID Index:
 * CID:gateway-catalog-001 -> CatalogError
 * CID:gateway-catalog-002 -> Catalog
 * CID:gateway-catalog-003 -> Catalog::load
 * CID:gateway-catalog-004 -> Catalog::from_json
 * CID:gateway-catalog-005 -> Catalog::contains / type_names
 * CID:gateway-catalog-006 -> Catalog::validate_payload
 * Quick lookup: rg -n "CID:gateway-catalog-" src/catalog.rs
 */

// CID:gateway-catalog-001 - CatalogError
// Purpose: Load + validate failure modes for the wire catalog.
// Uses: thiserror::Error derive; serde_json::Error as a source variant.
// Used by: See CID Index above.

// CID:gateway-catalog-002 - Catalog
// Purpose: In-memory HashMap of type name to compiled Validator; sole authority on payload shape per type.
// Uses: HashMap; Validator from jsonschema; embedded JSON at compile time.
// Used by: See CID Index above.

// CID:gateway-catalog-003 - Catalog::load
// Purpose: Production entry — parses the embedded JSON catalog.
// Uses: EMBEDDED_CATALOG constant; Catalog::from_json.
// Used by: See CID Index above.

// CID:gateway-catalog-004 - Catalog::from_json
// Purpose: Bytes-in / Catalog-out for tests.
// Uses: serde_json::from_slice; HashMap insertion.
// Used by: See CID Index above.

// CID:gateway-catalog-005 - Catalog::contains / type_names
// Purpose: Public inspection helpers.
// Uses: HashMap access.
// Used by: See CID Index above.

// CID:gateway-catalog-006 - Catalog::validate_payload
// Purpose: Validate an incoming payload. Returns CatalogError::UnknownType if the type is not in the catalog, otherwise propagates the first schema error.
// Uses: HashMap lookup; Validator::iter_errors iterator.
// Used by: See CID Index above.

//! Message-type catalog for the ABP wire layer.
//!
//! Loads `gateway/catalog/catalog.json` at compile time via `include_str!`
//! (same self-contained-bytes pattern as `registry.rs`) and exposes per-type
//! payload schemas keyed by message `type`.
//!
//! Phase 1 ships two entries: `session/init` (the only type with a real
//! handler stub) and `error` (the universal error shape). Phase 2 adds
//! the rest of the catalog from MESSAGE_CATALOG.md.
//!
//! Validation uses `jsonschema::validator_for` per the call pattern in
//! IMPL §8 opensrc evidence.

use jsonschema::{validator_for, ValidationError, Validator};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use thiserror::Error;

/// The wire catalog embedded into the binary at build time.
const EMBEDDED_CATALOG: &str =
    include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/catalog/catalog.json"));

#[derive(Debug, Deserialize)]
struct RawCatalog {
    types: HashMap<String, RawEntry>,
}

#[derive(Debug, Deserialize)]
struct RawEntry {
    #[serde(rename = "payloadSchema")]
    payload_schema: Value,
}

/// Reasons the catalog may fail to load or evaluate a payload.
#[derive(Debug, Error)]
// Discovered: CatalogError: failure modes for catalog load/parse/validate.
pub enum CatalogError {
    #[error("catalog JSON malformed: {0}")]
    Json(#[from] serde_json::Error),

    #[error("catalog schema compilation failed for type '{0}': {1}")]
    SchemaCompile(String, String),

    #[error("message type '{0}' is not in the catalog")]
    UnknownType(String),
}

/// A loaded catalog: type name → compiled JSON Schema validator.
#[derive(Debug)]
// Discovered: Catalog: in-memory HashMap of type -> compiled Validator.
pub struct Catalog {
    by_type: HashMap<String, Validator>,
}

impl Catalog {
    /// Load the catalog from the JSON embedded into the binary.
    pub fn load() -> Result<Self, CatalogError> {
        Self::from_json(EMBEDDED_CATALOG.as_bytes())
    }

    /// Construct a catalog from arbitrary JSON bytes. Used by tests.
    pub fn from_json(bytes: &[u8]) -> Result<Self, CatalogError> {
        let raw: RawCatalog = serde_json::from_slice(bytes)?;
        let mut by_type = HashMap::new();
        for (name, entry) in raw.types {
            let schema = compile(&entry.payload_schema)
                .map_err(|e| CatalogError::SchemaCompile(name.clone(), e.to_string()))?;
            by_type.insert(name, schema);
        }
        Ok(Self { by_type })
    }

    /// True if `type_name` has a catalog entry (regardless of whether
    /// a handler is registered for it).
    pub fn contains(&self, type_name: &str) -> bool {
        self.by_type.contains_key(type_name)
    }

    /// All known type names. Used by tests + Phase 2 catalog expansion.
    pub fn type_names(&self) -> Vec<String> {
        self.by_type.keys().cloned().collect()
    }

    /// Validate `payload` against the catalog's schema for `type_name`.
    /// Returns `Err(CatalogError::UnknownType)` if no entry exists; the
    /// caller is expected to convert that to `UNKNOWN_TYPE` upstream.
    ///
    /// On schema mismatch, returns a single string error message
    /// constructed from the iterator's first failure (jsonschema's
    /// `ValidationError` implements `Display`).
    pub fn validate_payload(&self, type_name: &str, payload: &Value) -> Result<(), CatalogError> {
        let schema = self
            .by_type
            .get(type_name)
            .ok_or_else(|| CatalogError::UnknownType(type_name.to_string()))?;
        if let Some(err) = schema.iter_errors(payload).next() {
            return Err(CatalogError::SchemaCompile(
                type_name.to_string(),
                err.to_string(),
            ));
        }
        Ok(())
    }
}

/// Compile a JSON Schema. Thin wrapper so the `map_err` type is
/// explicit and the call site reads cleanly. Returns `Box<ValidationError>`
/// to satisfy `clippy::result_large_err` (`ValidationError` itself is
/// >180 bytes due to the path/instance references it carries).
fn compile(schema: &Value) -> Result<Validator, Box<ValidationError<'static>>> {
    validator_for(schema).map_err(Box::new)
}
