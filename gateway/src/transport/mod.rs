/*
 * Code Map: axum Router + shared AppState.
 * - AppState: Shared state for the HTTP routes: Arc<Registry> + Arc<Catalog>.
 * - router: Build the axum Router with /abp/message mounted + the AppState wired.
 *
 * CID Index:
 * CID:gateway-transport-001 -> AppState
 * CID:gateway-transport-002 -> router
 * Quick lookup: rg -n "CID:gateway-transport-" src/transport/mod.rs
 */

// CID:gateway-transport-001 - AppState
// Purpose: Shared state for the HTTP routes: Arc<Registry> + Arc<Catalog>.
// Uses: Arc; gateway::catalog::Catalog; gateway::registry::Registry.
// Used by: See CID Index above.

// CID:gateway-transport-002 - router
// Purpose: Build the axum Router with /abp/message mounted + the AppState wired.
// Uses: axum::Router; axum::routing::post.
// Used by: See CID Index above.

//! HTTP transport layer — axum Router + the `POST /abp/message` handler.
//!
//! Minimal Phase 1 shape:
//!   - app state carries shared `Arc<Registry>` + `Arc<Catalog>`.
//!   - the post handler parses via `parser::parse_envelope`, dispatches via
//!     `router::dispatch`, then writes the response envelope back.
//!   - on error, build a minimal universal-error envelope inline. Phase 2
//!     will split error serialization into its own module + wire to a
//!     `error_responder` helper.
pub mod post_message;

use axum::routing::post;
use axum::Router;
use std::sync::Arc;

use crate::catalog::Catalog;
use crate::registry::Registry;

/// Shared state for the gateway's HTTP routes.
#[derive(Clone)]
// Discovered: AppState: Arc<Registry> + Arc<Catalog> shared across routes.
pub struct AppState {
    pub registry: Arc<Registry>,
    pub catalog: Arc<Catalog>,
}

/// Build the axum router with every gateway route mounted.
///
/// Phase 1 only mounts `POST /abp/message`. Phase 3 adds the
/// streaming + polling endpoints.
// Discovered: router: build the axum Router with /abp/message mounted.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/abp/message", post(post_message::handle))
        .with_state(state)
}
