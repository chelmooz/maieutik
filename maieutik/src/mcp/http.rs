//! Transport MCP over HTTP — Streamable HTTP (POST /mcp) et legacy SSE
//! (GET /sse + POST /messages).
//!
//! Ce module expose le protocole MCP *standard* (`initialize`, `tools/list`,
//! `tools/call`) attendu par LibreChat, Cherry Studio et les autres clients
//! MCP. Les méthodes internes de Maieutik (`search.semantic`, `chat.complete`,
//! …) restent accessibles et servent d'implémentation aux outils.
//!
//! Activé par la feature `mcp-http` et le drapeau `--mcp-http <ADDR>`.

use super::framed::{RpcRequest, RpcResponse};
use super::McpServer;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, Mutex};
use tokio_stream::wrappers::ReceiverStream;
use tracing::info;

/// Version du protocole MCP annoncée au client.
const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

/// État partagé par les routes HTTP.
#[derive(Clone)]
struct HttpState {
    server: Arc<McpServer>,
    /// Sessions SSE legacy : identifiant -> canal de réponses.
    sessions: Arc<Mutex<HashMap<String, mpsc::Sender<String>>>>,
}

/// Démarre le serveur MCP over HTTP sur `addr` (ex. `127.0.0.1:8787`).
pub async fn serve_http(server: Arc<McpServer>, addr: &str) -> anyhow::Result<()> {
    let addr: SocketAddr = addr
        .parse()
        .map_err(|e| anyhow::anyhow!("adresse MCP HTTP invalide « {addr} » : {e}"))?;

    let state = HttpState {
        server,
        sessions: Arc::new(Mutex::new(HashMap::new())),
    };

    let app = Router::new()
        .route("/health", get(health))
        .route("/mcp", post(streamable_http))
        .route("/sse", get(sse_handshake))
        .route("/messages", post(sse_message))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    info!("MCP HTTP listening on http://{addr} (POST /mcp, GET /sse)");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health() -> impl IntoResponse {
    Json(json!({
        "status": "ok",
        "service": "maieutik-mcp",
        "version": env!("CARGO_PKG_VERSION"),
        "transport": ["streamable-http", "sse"],
    }))
}

/// Streamable HTTP : une requête JSON-RPC par POST, réponse JSON directe.
async fn streamable_http(State(state): State<HttpState>, Json(message): Json<Value>) -> Response {
    match handle_jsonrpc_message(&state.server, &message).await {
        Some(response) => (StatusCode::OK, Json(response)).into_response(),
        // Notification : pas de corps de réponse.
        None => StatusCode::ACCEPTED.into_response(),
    }
}

/// Legacy SSE : le client ouvre un flux, reçoit l'endpoint POST, puis poste
/// ses requêtes sur `/messages?sessionId=…`.
async fn sse_handshake(
    State(state): State<HttpState>,
) -> Sse<impl futures::Stream<Item = Result<Event, Infallible>>> {
    use futures::StreamExt;

    let session_id = uuid::Uuid::new_v4().to_string();
    let (tx, rx) = mpsc::channel::<String>(16);
    state.sessions.lock().await.insert(session_id.clone(), tx);

    let endpoint = format!("/messages?sessionId={session_id}");
    let endpoint_event = futures::stream::once(async move {
        Ok::<Event, Infallible>(Event::default().event("endpoint").data(endpoint))
    });
    let messages = ReceiverStream::new(rx)
        .map(|payload| Ok::<Event, Infallible>(Event::default().event("message").data(payload)));

    Sse::new(futures::stream::select(endpoint_event, messages))
        .keep_alive(axum::response::sse::KeepAlive::new().interval(Duration::from_secs(15)))
}

#[derive(Debug, Deserialize)]
struct SessionQuery {
    #[serde(rename = "sessionId")]
    session_id: Option<String>,
}

async fn sse_message(
    State(state): State<HttpState>,
    Query(query): Query<SessionQuery>,
    Json(message): Json<Value>,
) -> Response {
    let Some(session_id) = query.session_id else {
        return (StatusCode::BAD_REQUEST, "sessionId manquant").into_response();
    };

    let Some(response) = handle_jsonrpc_message(&state.server, &message).await else {
        return StatusCode::ACCEPTED.into_response();
    };

    let sender = {
        let sessions = state.sessions.lock().await;
        sessions.get(&session_id).cloned()
    };
    let Some(sender) = sender else {
        return (StatusCode::NOT_FOUND, "session SSE inconnue").into_response();
    };

    let payload = match serde_json::to_string(&response) {
        Ok(p) => p,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };
    if sender.send(payload).await.is_err() {
        return (StatusCode::GONE, "session SSE fermée").into_response();
    }
    StatusCode::ACCEPTED.into_response()
}

/// Traite un message JSON-RPC. Renvoie `None` pour une notification.
///
/// Public pour les tests d'intégration et les adaptateurs (ex. passerelle
/// WebSocket) qui veulent réutiliser la logique sans passer par HTTP.
pub async fn handle_jsonrpc_message(server: &McpServer, message: &Value) -> Option<Value> {
    let method = message.get("method")?.as_str()?;
    let id = message.get("id").cloned();
    let params = message.get("params").cloned().unwrap_or_else(|| json!({}));
    let is_notification = id.is_none();

    let outcome: Result<Value, String> = match method {
        "initialize" => Ok(json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": {
                "name": "maieutik",
                "version": env!("CARGO_PKG_VERSION"),
            },
            "instructions": "Maieutik — notes locales avec IA. Outils : \
                search_semantic, search_keyword, search_hybrid, chat_complete, health_check."
        })),
        "notifications/initialized" | "initialized" | "notifications/cancelled" => {
            return None;
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let method = normalize_tool_name(&name);
            let request = RpcRequest {
                method: method.to_string(),
                params: arguments,
                id: id.clone(),
            };
            let response = server.dispatch(request).await;
            Ok(tool_call_result(response))
        }
        // Compatibilité : un client peut appeler directement les méthodes
        // internes (`search.semantic`, `chat.complete`, `health.check`).
        other => {
            let request = RpcRequest {
                method: other.to_string(),
                params,
                id: id.clone(),
            };
            let response = server.dispatch(request).await;
            match (response.ok, response.result, response.error) {
                (true, Some(result), _) => Ok(result),
                (_, _, Some(error)) => Err(error),
                _ => Err("réponse MCP vide".to_string()),
            }
        }
    };

    if is_notification {
        return None;
    }

    Some(match outcome {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(error) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32000, "message": error },
        }),
    })
}

/// Convertit une `RpcResponse` interne en résultat `tools/call` MCP.
fn tool_call_result(response: RpcResponse) -> Value {
    if response.ok {
        let result = response.result.unwrap_or(Value::Null);
        let text = serde_json::to_string_pretty(&result).unwrap_or_default();
        json!({
            "content": [{ "type": "text", "text": text }],
            "structuredContent": result,
            "isError": false,
        })
    } else {
        json!({
            "content": [{
                "type": "text",
                "text": response.error.unwrap_or_else(|| "erreur inconnue".to_string()),
            }],
            "isError": true,
        })
    }
}

fn normalize_tool_name(name: &str) -> &str {
    match name {
        "search_semantic" | "search.semantic" => "search.semantic",
        "search_keyword" | "search.keyword" => "search.keyword",
        "search_hybrid" | "search.hybrid" => "search.hybrid",
        "chat_complete" | "chat.complete" => "chat.complete",
        "health_check" | "health.check" => "health.check",
        other => other,
    }
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "search_semantic",
            "description": "Recherche sémantique (dense) dans l'index local Maieutik.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Requête en langage naturel." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 10 },
                    "folders": { "type": "array", "items": { "type": "string" } },
                    "min_score": { "type": "number", "minimum": 0, "maximum": 1 }
                },
                "required": ["query"]
            }
        },
        {
            "name": "search_keyword",
            "description": "Recherche lexicale BM25 dans l'index local Maieutik.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 10 },
                    "folders": { "type": "array", "items": { "type": "string" } }
                },
                "required": ["query"]
            }
        },
        {
            "name": "search_hybrid",
            "description": "Recherche hybride (dense + BM25 fusionnés).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 10 },
                    "folders": { "type": "array", "items": { "type": "string" } },
                    "min_score": { "type": "number", "minimum": 0, "maximum": 1 }
                },
                "required": ["query"]
            }
        },
        {
            "name": "chat_complete",
            "description": "Génère une réponse via le LLM configuré (Ollama).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "message": { "type": "string" }
                },
                "required": ["message"]
            }
        },
        {
            "name": "health_check",
            "description": "Vérifie que le pont MCP est vivant.",
            "inputSchema": { "type": "object", "properties": {} }
        }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_have_unique_names() {
        let tools = tool_definitions();
        let mut names: Vec<String> = tools
            .as_array()
            .expect("array")
            .iter()
            .map(|t| t["name"].as_str().unwrap_or_default().to_string())
            .collect();
        let count = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), count, "noms d'outils dupliqués");
    }

    #[test]
    fn tool_name_normalization() {
        assert_eq!(normalize_tool_name("search_hybrid"), "search.hybrid");
        assert_eq!(normalize_tool_name("search.semantic"), "search.semantic");
        assert_eq!(normalize_tool_name("health_check"), "health.check");
        assert_eq!(normalize_tool_name("inconnu"), "inconnu");
    }

    #[tokio::test]
    async fn initialize_is_mcp_shaped() {
        let server = McpServer::new();
        let request = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": MCP_PROTOCOL_VERSION }
        });
        let response = handle_jsonrpc_message(&server, &request)
            .await
            .expect("réponse attendue");
        assert_eq!(response["jsonrpc"], "2.0");
        assert_eq!(response["result"]["serverInfo"]["name"], "maieutik");
        assert_eq!(response["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);
    }

    #[tokio::test]
    async fn tools_list_is_mcp_shaped() {
        let server = McpServer::new();
        let request = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
        let response = handle_jsonrpc_message(&server, &request)
            .await
            .expect("réponse attendue");
        let tools = response["result"]["tools"].as_array().expect("tools");
        assert!(tools.iter().any(|t| t["name"] == "search_hybrid"));
    }

    #[tokio::test]
    async fn notification_has_no_response() {
        let server = McpServer::new();
        let request = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        assert!(handle_jsonrpc_message(&server, &request).await.is_none());
    }

    #[tokio::test]
    async fn unknown_method_is_a_jsonrpc_error() {
        let server = McpServer::new();
        let request = json!({ "jsonrpc": "2.0", "id": 3, "method": "does.not.exist" });
        let response = handle_jsonrpc_message(&server, &request)
            .await
            .expect("réponse attendue");
        assert!(response.get("error").is_some());
    }
}
