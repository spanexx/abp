/*
 * Code Map: POST /abp/message handler — parse, dispatch, respond.
 * - handle:         Axum handler for POST /abp/message. Reads JSON envelope -> runs parser -> dispatches -> writes response. On error, builds a minimal universal-error envelope inline (Phase 2 replaces with error_responder).
 * - error_response: Local helper that wraps any AbpError into a universal-error response envelope with the right HTTP status. Inline until Phase 2 extracts it.
 *
 * CID Index:
 * CID:gateway-transport-post-message-001 -> handle
 * CID:gateway-transport-post-message-002 -> error_response
 *
 * Quick lookup: rg -n "CID:gateway-transport-post-message-" src/transport/post_message.rs
 */

use axum::extract::State;
use axum::response::IntoResponse;
use axum::Json;
use serde_json::json;
use std::sync::Arc;

use crate::envelope::Envelope;
use crate::error::AbpError;
use crate::parser;
use crate::router;
use crate::transport::AppState;

// CID:gateway-transport-post-message-001 - handle
// Purpose: Axum handler for POST /abp/message. Reads JSON envelope -> runs parser -> dispatches -> writes response. On error, builds a minimal universal-error envelope inline (Phase 2 replaces with error_responder).
// Uses: axum::Json; parser::parse_envelope; router::{dispatch, response_envelope}.
// Used by: transport::router::router (mount); integration tests.
// Discovered: handle: POST /abp/message axum handler (parse -> dispatch -> respond).
pub async fn handle(
    State(state): State<Arc<AppState>>,
    Json(request): Json<Envelope>,
) -> axum::response::Response {
    let parsed = match parser::parse_envelope(&request, &state.registry, &state.catalog) {
        Ok(p) => p,
        Err(e) => return error_response(&request, e),
    };

    match router::dispatch(&parsed) {
        Ok((response_type, payload, new_session_id)) => {
            let response_envelope =
                router::response_envelope(&request, response_type, payload, new_session_id);
            match serde_json::to_value(&response_envelope) {
                Ok(v) => axum::Json(v).into_response(),
                Err(e) => error_response(&request, AbpError::InternalError(e.to_string())),
            }
        }
        Err(e) => error_response(&request, e),
    }
}

// CID:gateway-transport-post-message-002 - error_response
// Purpose: Local helper that wraps any AbpError into a universal-error response envelope with the right HTTP status. Inline until Phase 2 extracts it.
// Uses: AbpError::http_status / code() / message(); Envelope struct.
// Used by: handle (Phase 1 inline).
// Discovered: error_response: wrap AbpError into universal-error response.
fn error_response(request: &Envelope, err: AbpError) -> axum::response::Response {
    let status = err.http_status();
    // Phase 1 minimal universal-error envelope. Phase 2's
    // error_responder will move this into a module-level helper.
    let payload = json!({
        "schemaVersion": request.schema_version_str().unwrap_or("1.0.0"),
        "refMsgId": request.msg_id,
        "code": err.code().as_str(),
        "message": err.message(),
    });
    let env = Envelope {
        msg_id: format!("err_{}", request.msg_id),
        msg_type: "error".to_string(),
        session: request.session.clone(),
        payload,
    };
    match serde_json::to_value(&env) {
        Ok(v) => (status, Json(v)).into_response(),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "INTERNAL_ERROR", "message": e.to_string() })),
        )
            .into_response(),
    }
}
