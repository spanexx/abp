//! ABP gateway entry point.
//!
//! Boot order:
//!   1. Initialize `tracing` subscriber.
//!   2. Load the embedded `Registry` (phase 0) and `Catalog` (phase 1).
//!   3. Build shared `AppState { registry, catalog }`.
//!   4. Mount the axum router with `POST /abp/message`.
//!   5. Bind a tokio TcpListener on `ABP_GATEWAY_PORT` (default 7878)
//!      and serve.
//!
//! Module relationships:
//!   - tracing via `tracing_subscriber`
//!   - registry + catalog embedded at compile time
//!   - axum Router hosts the `POST /abp/message` handler from
//!     `transport::post_message`

/*
 * Code Map: ABP gateway — bin entry, tracing bootstrap, registry+catalog load, axum serve
 * - main: build AppState + axum router, bind TcpListener, serve until SIGINT.
 *
 * CID Index:
 * CID:gateway-main-001 -> main
 *
 * Quick lookup: rg -n "CID:gateway-main-" abp/gateway/src/main.rs
 */

use gateway::{Catalog, Registry};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_http::trace::TraceLayer;
use tracing::{error, info, warn};

use gateway::transport::{router, AppState};

// CID:gateway-main-001 - main
// Purpose: Gateway process entry. Loads registry + catalog, mounts axum router, binds TcpListener, serves /abp/message.
// Uses: gateway::Registry::load; gateway::Catalog::load; axum::Router::new().route; tokio::net::TcpListener; tracing_subscriber.
// Used by: Cargo bin `abp-gateway`; integration tests via axum-test.
#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let registry = match Registry::load() {
        Ok(r) => r,
        Err(e) => {
            error!("failed to load registry: {e}");
            std::process::exit(1);
        }
    };

    let catalog = match Catalog::load() {
        Ok(c) => c,
        Err(e) => {
            error!("failed to load catalog: {e}");
            std::process::exit(1);
        }
    };

    info!(
        registry_packs = registry_pack_count(&registry),
        catalog_types = catalog.type_names().len(),
        "loaded registry + catalog"
    );

    let state = Arc::new(AppState {
        registry: Arc::new(registry),
        catalog: Arc::new(catalog),
    });

    let router = router(state).layer(TraceLayer::new_for_http());

    let port: u16 = std::env::var("ABP_GATEWAY_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(7878);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = match TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            error!("failed to bind to {addr}: {e}");
            std::process::exit(1);
        }
    };
    info!("abp-gateway listening on http://{addr}");

    if let Err(e) = axum::serve(listener, router).await {
        error!("server error: {e}");
        std::process::exit(1);
    }
}

/// Quick count for the startup log. Both packs are required at minimum.
fn registry_pack_count(r: &Registry) -> usize {
    ["abp-protocol", "capability-definition-schema"]
        .iter()
        .filter(|name| r.pack(name).is_ok())
        .count()
}

#[allow(dead_code)]
fn _warn_unused() {
    warn!("placeholder so warn import stays");
}
