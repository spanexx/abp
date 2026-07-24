//! Version registry reader.
//!
//! Loads `docs/protocol/registry.json` — embedded into the binary at
//! compile time via `include_str!` so the gateway is self-contained —
//! and exposes typed `currentVersion` / `minSupportedVersion` lookups
//! keyed by pack name.
//!
//! Tests can override the source bytes via [`Registry::from_json`] to
//! exercise edge cases without touching the canonical file.
//!
//! Policy lives at `docs/protocol/SCHEMA_VERSIONING.md`. This module is
//! the single authority for the gateway's view of "what versions do I
//! accept" — handlers MUST NOT carry hand-rolled constants.

/*
 * Code Map: Version registry reader — embedded JSON, per-pack version ranges, accept/reject logic
 * - EMBEDDED_REGISTRY:      compile-time include_str! of docs/protocol/registry.json
 * - RegistryError:          load/parse failures (JSON malformed, unknown pack, bad version string)
 * - VersionRange:           per-pack currentVersion + minSupportedVersion as String fields (schemars/ts-rs friendly)
 * - Registry:               in-memory HashMap<pack, VersionRange> with lookup + accept methods
 *
 * CID Index:
 * CID:gateway-registry-001 -> RegistryError
 * CID:gateway-registry-002 -> VersionRange
 * CID:gateway-registry-003 -> VersionRange::accepts
 * CID:gateway-registry-004 -> EMBEDDED_REGISTRY
 * CID:gateway-registry-005 -> Registry
 * CID:gateway-registry-006 -> Registry::load
 * CID:gateway-registry-007 -> Registry::from_json
 * CID:gateway-registry-008 -> Registry::pack
 * CID:gateway-registry-009 -> Registry::is_accepted
 *
 * Quick lookup: rg -n "CID:gateway-registry-" abp/gateway/src/registry.rs
 */

use schemars::JsonSchema;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;
use ts_rs::TS;

/// The canonical registry JSON embedded into the binary at build time.
///
/// Resolved relative to `CARGO_MANIFEST_DIR` so the build picks up the
/// repo-root `docs/protocol/registry.json` regardless of where `cargo`
/// is invoked from. If the gateway ever ships inside a different repo
/// layout, change this path.
// CID:gateway-registry-004 - EMBEDDED_REGISTRY
// Purpose: Embeds docs/protocol/registry.json into the binary at compile time so the gateway is self-contained.
// Uses: include_str! + concat!(env!("CARGO_MANIFEST_DIR")) compile-time path resolution.
// Used by: Registry::load.
const EMBEDDED_REGISTRY: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../docs/protocol/registry.json"
));

/// Reasons the registry may fail to load or to evaluate a version.
// CID:gateway-registry-001 - RegistryError
// Purpose: Failure modes for registry load + per-pack lookup + per-version evaluation.
// Uses: thiserror::Error derive; serde_json::Error source for the Json variant.
// Used by: Registry::load / from_json / pack / is_accepted via `?`; main.rs logs and exits non-zero.
#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("registry JSON malformed: {0}")]
    Json(#[from] serde_json::Error),

    #[error("pack '{0}' not present in registry")]
    UnknownPack(String),

    #[error("registry entry for '{pack}' is missing required field '{field}'")]
    MissingField { pack: String, field: String },
}

/// Per-pack version range as it appears in `docs/protocol/registry.json`.
///
/// - `current_version`: upper bound (inclusive, semver). Anything above → reject.
/// - `min_supported_version`: lower bound (inclusive, semver). Anything
///   below → reject unless a migration exists (out of scope for v1).
///
/// Stored as raw `String` to match the registry's wire shape (and to
/// keep `schemars` + `ts-rs` happy — `semver::Version` does not
/// implement either derive). Conversion to `semver::Version` happens
/// at lookup time inside [`VersionRange::accepts`].
///
/// Derives `JsonSchema` (schemars) and `TS` (ts-rs) so the Rust and
/// TS SDK code generators share a single source of truth for this
/// type. The generated artifacts live in the build output and are
/// consumed by future handler packs.
// CID:gateway-registry-002 - VersionRange
// Purpose: Per-pack currentVersion + minSupportedVersion. Stored as String so schemars + ts-rs derives work (semver::Version does not implement either).
// Uses: schemars::JsonSchema + ts_rs::TS derives for cross-language codegen; serde::Serialize/Deserialize for storage.
// Used by: Registry internal map; future schema-version negotiation in the parser (Phase 1+).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
pub struct VersionRange {
    pub current_version: String,
    pub min_supported_version: String,
}

impl VersionRange {
    /// `true` when `v` is within the accepted range.
    // CID:gateway-registry-003 - VersionRange::accepts
    // Purpose: Range check — `min_supported_version <= v <= current_version`. Parses the stored strings back into semver::Version; returns false (does not panic) if either string is malformed.
    // Uses: semver::Version::parse.
    // Used by: Registry::is_accepted; future parser's per-payload schemaVersion check.
    pub fn accepts(&self, v: &Version) -> bool {
        let current = match Version::parse(&self.current_version) {
            Ok(v) => v,
            Err(_) => return false,
        };
        let min = match Version::parse(&self.min_supported_version) {
            Ok(v) => v,
            Err(_) => return false,
        };
        v <= &current && v >= &min
    }
}

/// In-process view of the registry.
///
/// Built once at startup via [`Registry::load`].
// CID:gateway-registry-005 - Registry
// Purpose: In-process HashMap<String, VersionRange> with lookup by pack name. The gateway's sole authority on which protocol versions it accepts.
// Uses: HashMap; VersionRange stored as the value type; semver::Version only at lookup time.
// Used by: gateway::main (logs entries at startup); future parser (per-pack schemaVersion validation); handler packs.
#[derive(Debug, Clone)]
pub struct Registry {
    packs: HashMap<String, VersionRange>,
}

impl Registry {
    /// Load the registry from the JSON embedded into the binary.
    // CID:gateway-registry-006 - Registry::load
    // Purpose: Single production entry point — parses the compile-time-embedded registry JSON.
    // Uses: EMBEDDED_REGISTRY constant.
    // Used by: gateway::main at startup.
    pub fn load() -> Result<Self, RegistryError> {
        Self::from_json(EMBEDDED_REGISTRY.as_bytes())
    }

    /// Parse already-loaded bytes. Useful for tests with synthetic data.
    // CID:gateway-registry-007 - Registry::from_json
    // Purpose: Bytes-in / Registry-out parser; verifies every version string parses cleanly before committing the map.
    // Uses: serde_json::from_slice; HashMap insertion.
    // Used by: tests (synthetic bytes); Registry::load (via EMBEDDED_REGISTRY).
    pub fn from_json(bytes: &[u8]) -> Result<Self, RegistryError> {
        #[derive(serde::Deserialize)]
        struct Raw {
            packs: HashMap<String, RawPack>,
        }
        #[derive(serde::Deserialize)]
        struct RawPack {
            #[serde(rename = "currentVersion")]
            current_version: String,
            #[serde(rename = "minSupportedVersion")]
            min_supported_version: String,
        }

        let raw: Raw = serde_json::from_slice(bytes)?;

        // Verify every version string parses cleanly. Surface as a
        // MissingField error so the developer sees exactly which pack
        // has a bad version.
        for (name, p) in &raw.packs {
            parse_semver(name, "currentVersion", &p.current_version)?;
            parse_semver(name, "minSupportedVersion", &p.min_supported_version)?;
        }

        let packs: HashMap<String, VersionRange> = raw
            .packs
            .into_iter()
            .map(|(name, p)| {
                (
                    name,
                    VersionRange {
                        current_version: p.current_version,
                        min_supported_version: p.min_supported_version,
                    },
                )
            })
            .collect();

        Ok(Self { packs })
    }

    /// Look up a pack's version range.
    // CID:gateway-registry-008 - Registry::pack
    // Purpose: HashMap lookup by pack name; RegistryError::UnknownPack if absent.
    // Uses: HashMap::get.
    // Used by: Registry::is_accepted; future parser; main.rs startup logging.
    pub fn pack(&self, name: &str) -> Result<&VersionRange, RegistryError> {
        self.packs
            .get(name)
            .ok_or_else(|| RegistryError::UnknownPack(name.to_string()))
    }

    /// Test whether `pack` accepts `version`.
    // CID:gateway-registry-009 - Registry::is_accepted
    // Purpose: Convenience wrapper — Registry::pack followed by VersionRange::accepts.
    // Uses: Registry::pack; VersionRange::accepts.
    // Used by: tests; future per-payload schemaVersion check.
    pub fn is_accepted(&self, pack: &str, version: &Version) -> Result<bool, RegistryError> {
        Ok(self.pack(pack)?.accepts(version))
    }

    /// The version of the `abp-protocol` pack the gateway currently speaks.
    /// This is the value the wire layer stamps into the `payload.schemaVersion`
    /// field of every universal-error response (FLOW §Flow 3). Returns
    /// the hardcoded fallback `"1.0.0"` if the abp-protocol pack is not
    /// in the registry — a development setup error, not a runtime case.
    // CID:gateway-registry-010 - Registry::current_version
    // Purpose: Single source of truth for the gateway's wire-level protocol version. Stamped into every error response and into future server-initiated envelopes so the client knows which protocol to use.
    // Uses: Registry::pack; VersionRange::current_version.
    // Used by: error_responder::universal_error (Phase 2); future server-pushed envelopes.
    // Discovered: returning a &str (not String) keeps the call site zero-allocation; the fallback is the hardcoded literal so the borrow lasts for 'static.
    pub fn current_version(&self) -> &str {
        self.pack("abp-protocol")
            .map(|r| r.current_version.as_str())
            .unwrap_or("1.0.0")
    }
}

fn parse_semver(pack: &str, field: &str, raw: &str) -> Result<Version, RegistryError> {
    Version::parse(raw).map_err(|e| RegistryError::MissingField {
        pack: pack.to_string(),
        field: format!("{field} (parse failed: {e})"),
    })
}
