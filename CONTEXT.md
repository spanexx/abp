# Agent Bridge SDK — Glossary

## ABP (Agent Bridge Protocol)

The native wire protocol of Agent Bridge. Built-in message types for session linking, consent gates, and tab ownership — every ABP implementation understands these without custom code. Application-specific logic (capability invocation) is the "empty tool tray" that each app fills.

## ABP built-in messages

Infrastructure messages every ABP implementation supports: `session/link`, `session/unlink`, `consent/request`, `consent/response`, `tab/claim`, `tab/release`. These are first-class protocol message types, not hacks on top of tool calls.

## Capability

An application-facing function an AI agent can invoke. Declares `name`, `description`, `permissions`, `mutate`, `humanRequired`, `inputSchema`, `outputSchema`. Custom to each application (like a tool in MCP's empty tool tray).

## Consent gate

A built-in ABP message flow. When an agent invokes a `humanRequired` capability, the gateway sends `consent/request` to the browser SDK, which prompts the user. The agent cannot bypass this — it's enforced at the protocol level.

## MCP (Model Context Protocol)

An open protocol for connecting LLM applications to tools, data sources, and services. Uses JSON-RPC 2.0. ABP's peer — the MCP adapter translates MCP calls into ABP messages so standard MCP clients can connect.

## Protocol engine

Per `docs/philosophy.md`: protocol, auth, and permissions are pluggable engines selected by config. ABP is the default protocol engine. MCP and WebMCP adapters implement the same `ProtocolEngine` interface.

## Session linking

The act of connecting an AI agent session to a browser session under the same user. Requires user consent. Built into ABP as a first-class message — no custom code needed.

## Tab ownership

Each AI agent owns exactly one browser tab. Two agents cannot share a tab. Enforced by the gateway via built-in `tab/claim` and `tab/release` messages.

## Deployment model

The gateway runs on the user's machine as a local daemon (like Playwright MCP). It opens browsers natively, enforces the security boundary, and connects to remote Node SDKs outbound. No cloud infrastructure required. Install via `npx @agentbridge/gateway` or MCP config.

## Session lifecycle

The gateway is an MCP server — it spawns when the agent starts, dies when the agent stops. No persistent session state across restarts. Each agent start = fresh gateway = fresh session state. The browser SDK survives gateway restarts (it's the user's tab). On reconnect, orphaned sessions are detected and can be reused by default.

## User authentication

When the gateway starts for the first time, it opens a browser tab to the app's login page. The user logs in once. The app returns an access token. The gateway stores it locally and uses it for all calls to the Node SDK. This is an OAuth-like flow — the gateway is an authenticated client, not an anonymous service.

- Token persists across gateway restarts (encrypted local storage).
- Expired tokens refresh automatically via refresh token (standard OAuth).
- CLI/headless commands work using the stored token — no browser needed after first login.
- Node SDK sees the real user identity ("Victor"), not a generic "gateway" identity.

## Error message

A universal ABP message type for all failures. Every ABP message can trigger it. Shape: `{ msgId, type: "error", session, payload: { schemaVersion, refMsgId, code, message } }`. One `error` type, one way to deliver bad news — keeps the protocol lean and stable regardless of how many capability types exist.

## Capability invocation flow

1. Agent discovers capabilities via MCP `tools/list` (no ABP-native discovery message).
2. Agent calls a capability (MCP `tools/call`) → gateway translates to ABP `capability/invoke`.
3. Gateway runs: Identify Agent → Check Permission → Validate Input → Check consent.
4. If `humanRequired` → gateway sends `consent/request` to browser SDK → user approves → consent token issued.
5. Gateway forwards `capability/invoke` to Node SDK (remote, over Streamable HTTP).
6. Node SDK executes the handler, returns result.
7. Result goes back to agent via MCP tool response (synchronous) or ABP `capability/result` (async).

## Capability registration

The Node SDK runs on the app's backend server. The browser SDK passes the Node SDK URL
to the gateway on `session/init` as `nodeSdkUrl`. The gateway stores it and uses it
to register capabilities and invoke handlers directly via Streamable HTTP. The gateway
authenticates to the Node SDK using the user's OAuth token (obtained via one-time login flow),
not a shared API key. The Node SDK sees the real user identity on every capability call.

## Browser opening

- **`browser/open`** is a built-in ABP message. Agent sends it explicitly with a target URL.
- Gateway checks existing sessions: agent owns a tab → navigate it. Orphaned session exists → reuse by default (user can opt out). No session → open a new browser tab.
- The browser SDK is the discovery mechanism. No SDK connected = no browser known to gateway. Gateway opens a fresh browser; SDK connects and registers.
- URL comes from the agent's own knowledge (not necessarily user input).

## Message envelope

Every ABP message has the same outer shape:
- **`msgId`** — unique message ID. Links replies to requests, links audit trail.
- **`type`** — message type: `session/init`, `capability/invoke`, `consent/request`, etc.
- **`session`** — the sender's session ID (agent or browser). Empty on first message (handshake), populated after init.
- **`payload`** — type-specific fields. Structure depends on `type`. Payload root carries `schemaVersion`; no version field lives at the envelope root.

## Version registry

Single source of truth for per-pack versions: `docs/protocol/registry.json`. Each pack entry pins `currentVersion` and `minSupportedVersion` (semver). The gateway and every SDK read these through a generated client (TS + Rust) — never hand-copied. Policy locked at `docs/protocol/SCHEMA_VERSIONING.md`: unknown → reject, out-of-range → reject, missing schemaVersion → reject as malformed.

## schemaVersion

Semver `MAJOR.MINOR.PATCH` carried in payload root, not in a header. Travels with the JSON. Survives caching and forwarding. Bumped with the same rules as any schema: MAJOR = breaking wire, MINOR = additive, PATCH = clarification.

## session/init payload

First message a client sends on connect. Tells the gateway who it is and what it supports.
- **`sdkType`** — `"browser"` or `"node"`. Identifies the connecting SDK.
- **`nodeSdkUrl`** — the Node SDK's URL. Only present when the browser SDK knows the backend location (typically on `sdkType: "browser"`).
- **`version`** — the ABP protocol version the SDK supports (e.g., `"1.0.0"`). Gateway compares against its own version for handshake negotiation.

## capability/invoke payload

Sent by agent to gateway; gateway enriches and forwards to Node SDK.
- **`capabilityId`** — which capability to invoke (e.g., `"read_customer"`).
- **`args`** — the input arguments, matching the capability's `inputSchema`.
- **`consentToken`** — issued by the consent gate if the capability requires user approval.
- **`session`** — enriched by gateway before forwarding: `{ agentId, userId }`. Node SDK sees who called.
- **`metadata`** — enriched by gateway: `{ timestamp, source: "cli" | "mcp" }`.

## consent/request payload

Gateway asks the browser to show a consent prompt. Template-driven — the app author defines the prompt UX, the browser SDK renders it.
- **`requestId`** — unique ID linking request to response.
- **`templateId`** — which consent template to render (e.g., `"mutate-confirm"`, `"read-info"`).
- **`templateData`** — structured data the template fills in (e.g., `{ action: "delete", target: "customer #42" }`).

## consent/response payload

User's answer to a consent prompt.
- **`requestId`** — links back to the `consent/request`.
- **`approved`** — boolean. User said yes or no.
- **`consentToken`** — issued on approval. Required in subsequent `capability/invoke` for the same capability call.

## capability/result payload

Node SDK's response after executing a capability. Status wrapper — every result has `success`.
- **`refMsgId`** — links back to the `capability/invoke` that triggered this execution.
- **`success`** — boolean. `true` = capability ran; `false` = capability ran but failed gracefully.
- **`data`** — the output data on success, matching `outputSchema`. On partial success, may include warnings alongside partial data.
- **`error`** — present when `success: false`. Contains `{ code, message }`.

## Transport

ABP uses three transport paths:
- **Streamable HTTP** — for browser SDK and node SDK. Single POST endpoint for messages (`POST /abp/message`). Long-lived `POST /events/stream` for push events. Polling fallback at `GET /events/poll?since=<eventId>`.
- **stdio** — for CLI SDK (stdin/stdout, one-shot commands)
- **In-process** — for the MCP adapter (implements `ProtocolEngine` interface directly)

### Push reliability

Two mechanisms ensure no lost consent prompts:
1. **Reconnect catch-up** — every push event carries a monotonic `eventId`. Browser SDK tracks the last seen ID and sends `lastSeenEventId` on reconnect. Gateway replays missed events.
2. **Polling fallback** — if streaming connection cannot be established, browser falls back to `GET /events/poll?since=<lastEventId>` at 5s intervals.

### Reconnect endpoints

`POST /events/stream` — opens streaming response. Optional header `last-seen-event-id` for catch-up replay.
`GET /events/poll?since=<eventId>` — polling fallback, returns array of unseen events.

Both protected by the same API key auth as capability calls.

## Version negotiation

On `session/init`, client sends its ABP version. Gateway applies reject-or-proceed:
- Client major ≤ gateway major → proceed. Gateway responds in the client's version.
- Client major > gateway major → reject. Client is too new for this gateway.
- Unknown version → reject.
