/*
 * Code Map: ABP gateway — crate root & public surface
 * - pub mod catalog|error|registry|router|transport|envelope|parser|handlers:        module surface (one per logical area)
 * - pub use error::{AbpError, ErrorCode}:                                           re-exports of error type + stable code enum
 * - pub use registry::{Registry, RegistryError, VersionRange}:                      re-exports of registry reader + per-pack version range
 * - pub use error_responder::universal_error:                                      re-exports of the single wire-layer error funnel
 *
 * CID Index:
 * CID:gateway-lib-001 -> pub use error::{AbpError, ErrorCode}
 * CID:gateway-lib-002 -> pub use catalog::Catalog
 * CID:gateway-lib-003 -> pub use registry::{Registry, RegistryError, VersionRange}
 * CID:gateway-lib-004 -> pub use error_responder::universal_error
 *
 * Quick lookup: rg -n "CID:gateway-lib-" abp/gateway/src/lib.rs
 */

//! ABP gateway wire layer.
//!
//! Public surface re-exports so future handler packs (`session-management`,
//! `browser-consent-ui`, ...) can `use gateway::{AbpError, Registry}`.
//!
//! Module layout:
//!   - `error`:           AbpError + ErrorCode + ErrorPayload (universal error shape)
//!   - `error_responder`: universal_error() — single funnel for every wire-layer failure
//!   - `registry`:        Registry + RegistryError + VersionRange (version-of-truth)

pub mod catalog;
pub mod envelope;
pub mod error;
pub mod error_responder;
pub mod handlers;
pub mod parser;
pub mod registry;
pub mod router;
pub mod transport;

// CID:gateway-lib-001 - pub use error::{AbpError, ErrorCode}
// Purpose: Re-export the wire-layer error type and its stable code enum so handler packs can `use gateway::AbpError`.
// Uses: gateway::error module.
// Used by: downstream handler-pack code (`session-management`, `browser-consent-ui`) once they land.
// Discovered: re-exporting both at the crate root means handler-pack code reads `gateway::AbpError` — no need to know the internal module path.
pub use error::{AbpError, ErrorCode};

// CID:gateway-lib-002 - pub use catalog::Catalog
// Purpose: Re-export the message-type catalog so consumers (this crate's main + downstream handler packs) can `use gateway::Catalog`.
// Uses: gateway::catalog module.
// Used by: gateway::main (load at startup); this crate's parser; handler packs that want to check type names.
// Discovered: every consumer of the catalog reaches through the same one path, so a future rename of the catalog crate-internally stays a single edit.
pub use catalog::Catalog;

// CID:gateway-lib-003 - pub use registry::{Registry, RegistryError, VersionRange}
// Purpose: Re-export the registry reader + per-pack VersionRange + RegistryError so handler packs can do `use gateway::Registry`.
// Uses: gateway::registry module.
// Used by: this crate's parser (per-message schemaVersion check); handler packs that need to resolve pack names.
// Discovered: grouping the three under one pub use line keeps the crate's public surface compact — a future refactor of the registry module that moves VersionRange into its own file lands as one edit here.
pub use registry::{Registry, RegistryError, VersionRange};

// CID:gateway-lib-004 - pub use error_responder::universal_error
// Purpose: Re-export the universal error responder so transport + future handler packs funnel every error through the same one function.
// Uses: gateway::error_responder module.
// Used by: transport::post_message (Phase 2); future handler-pack catch paths (Phase 4+).
// Discovered: re-exporting the function (not just the module) makes the call site read `gateway::universal_error(req, err)` — the import line documents the intent without a `use` deep-path.
pub use error_responder::universal_error;
