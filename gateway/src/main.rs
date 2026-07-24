//! ABP gateway entry point.
//!
//! Phase 0: load the registry, log every entry, exit cleanly.
//! Subsequent phases will mount the HTTP router here.
//!
//! Module relationships:
//!   - bootstrap tracing via `tracing_subscriber`
//!   - load the version registry via `gateway::Registry`
//!   - log every pack entry at info level; fail hard if `abp-protocol`
//!     itself is missing (the gateway cannot run without its own pack)

/*
 * Code Map: ABP gateway — bin entry, tracing bootstrap, registry load + log
 * - main:   init tracing, load Registry, log every entry; exit 1 on load failure or abp-protocol missing.
 *
 * CID Index:
 * CID:gateway-main-001 -> main
 *
 * Quick lookup: rg -n "CID:gateway-main-" abp/gateway/src/main.rs
 */

use gateway::Registry;
use tracing::{error, info};

// CID:gateway-main-001 - main
// Purpose: Gateway process entry. Initializes tracing, loads the embedded registry, logs each pack's current/min-supported version. Exits 1 if load fails or the gateway's own pack is missing.
// Uses: gateway::Registry::load; tracing_subscriber::fmt + EnvFilter; std::process::exit for fail-closed startup.
// Used by: The cargo bin target `abp-gateway` (per Cargo.toml [[bin]]); future phases will mount axum::Router here.
fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    match Registry::load() {
        Ok(registry) => {
            for name in ["abp-protocol", "capability-definition-schema"] {
                match registry.pack(name) {
                    Ok(range) => info!(
                        pack = %name,
                        current = %range.current_version,
                        min_supported = %range.min_supported_version,
                        "loaded registry entry"
                    ),
                    Err(_) => {
                        // Entry absent in this registry — not an error,
                        // just skip. Only fail hard if the gateway's own
                        // pack is missing.
                        if name == "abp-protocol" {
                            error!("abp-protocol pack missing from registry");
                            std::process::exit(1);
                        }
                    }
                }
            }
        }
        Err(e) => {
            error!("failed to load registry: {e}");
            std::process::exit(1);
        }
    }
}
