//! ABP gateway wire layer.
//!
//! Public surface re-exports so future handler packs (`session-management`,
//! `browser-consent-ui`, ...) can `use gateway::{AbpError, Registry}`.
//!
//! Module layout:
//!   - `error`:    AbpError + ErrorCode + ErrorPayload (universal error shape)
//!   - `registry`: Registry + RegistryError + VersionRange (version-of-truth)

pub mod catalog;
pub mod envelope;
pub mod error;
pub mod handlers;
pub mod parser;
pub mod registry;
pub mod router;
pub mod transport;

// CID:gateway-lib-001 - pub use error::{AbpError, ErrorCode}
// Purpose: Re-export the wire-layer error type and its stable code enum so handler packs can `use gateway::AbpError`.
// Uses: gateway::error module.
// Used by: downstream handler-pack code (`session-management`, `browser-consent-ui`) once they land.
pub use error::{AbpError, ErrorCode};

// CID:gateway-lib-002 - pub use catalog::Catalog
// Purpose: Re-export the message-type catalog so consumers (this crate's main + downstream handler packs) can `use gateway::Catalog`.
// Uses: gateway::catalog module.
// Used by: gateway::main (load at startup); this crate's parser; handler packs that want to check type names.
pub use catalog::Catalog;

// CID:gateway-lib-003 - pub use registry::{Registry, RegistryError, VersionRange}
// Purpose: Re-export the registry reader + per-pack VersionRange + RegistryError so handler packs can do `use gateway::Registry`.
// Uses: gateway::registry module.
// Used by: this crate's parser (per-message schemaVersion check); handler packs that need to resolve pack names.
pub use registry::{Registry, RegistryError, VersionRange};

/*
 * Code Map: ABP gateway — crate root & public surface
 * - pub use error::{AbpError, ErrorCode}:           re-exports of error type + stable code enum
 * - pub use registry::{Registry, ...}:              re-exports of registry reader + per-pack version range
 *
 * CID Index:
 * CID:gateway-lib-001 -> pub use error::{AbpError, ErrorCode}
 * CID:gateway-lib-002 -> pub use registry::{Registry, RegistryError, VersionRange}
 *
 * Quick lookup: rg -n "CID:gateway-lib-" abp/gateway/src/lib.rs
 */
