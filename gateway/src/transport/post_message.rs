/*
 * Code Map: POST /abp/message handler — parse, dispatch, respond.
 * - handle: Axum handler for POST /abp/message. Reads JSON envelope -> runs parser -> dispatches -> writes response. On error, funnels through universal_error (Phase 2 — replaces the Phase 1 inline helper).
 *
 * CID Index:
 * CID:gateway-transport-post-message-001 -> handle
 *
 * Quick lookup: rg -n "CID:gateway-transport-post-message-" src/transport/post_message.rs
 */

// CID:gateway-transport-post-message-001 - handle
// Purpose: Axum handler for POST /abp/message. Reads JSON envelope -> runs parser -> dispatches -> writes response. On error, funnels through universal_error (Phase 2) so every failure site shares the universal-error wire shape.
// Uses: axum::Json; parser::parse_envelope; router::{dispatch, response_envelope}; error_responder::universal_error.
// Used by: transport::router (mount); integration tests.
// Discovered: keeping this handler a thin orchestrator (parse -> dispatch -> respond) and pushing every error path into universal_error means a future change to the error wire shape (e.g., adding a correlationId for streaming) lands in one place instead of every handler.

use axum::extract::State;
use axum::response::IntoResponse;
use axum::Json;
use std::sync::Arc;

use crate::envelope::Envelope;
use crate::error::AbpError;
use crate::error_responder::universal_error;
use crate::parser;
use crate::router;
use crate::transport::AppState;

// CID:gateway-transport-post-message-001 - handle
// Purpose: Axum handler for POST /abp/message. Thin orchestrator (parse -> dispatch -> respond); every error path funnels through universal_error so the wire shape stays consistent.
// Uses: axum::Json; parser::parse_envelope; router::{dispatch, response_envelope}; error_responder::universal_error.
// Used by: transport::router (mount); integration tests.
// Discovered: keeping the handler a thin orchestrator and pushing every error path into universal_error means a future change to the error wire shape (e.g., adding a correlationId for streaming) lands in one place instead of every handler.
pub async fn handle(
    State(state): State<Arc<AppState>>,
    Json(request): Json<Envelope>,
) -> axum::response::Response {
    let gateway_version = state.registry.current_version();
    let parsed = match parser::parse_envelope(&request, &state.registry, &state.catalog) {
        Ok(p) => p,
        Err(e) => return universal_error(&request, e, gateway_version),
    };

    match router::dispatch(&parsed) {
        Ok((response_type, payload, new_session_id)) => {
            let response_envelope =
                router::response_envelope(&request, response_type, payload, new_session_id);
            match serde_json::to_value(&response_envelope) {
                Ok(v) => Json(v).into_response(),
                Err(e) => universal_error(
                    &request,
                    AbpError::InternalError(e.to_string()),
                    gateway_version,
                ),
            }
        }
        Err(e) => universal_error(&request, e, gateway_version),
    }
}
