//! Tests d'intégration du transport MCP over HTTP (feature `mcp-http`).
//!
//! Lancement : `cargo test -p maieutik --features mcp-http --test mcp_http`

#![cfg(feature = "mcp-http")]

use maieutik::mcp::http::handle_jsonrpc_message;
use maieutik::mcp::McpServer;
use serde_json::json;

#[tokio::test]
async fn initialize_announces_mcp_protocol() {
    let server = McpServer::new();
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "protocolVersion": "2024-11-05" }
    });

    let response = handle_jsonrpc_message(&server, &request)
        .await
        .expect("une réponse est attendue");

    assert_eq!(response["jsonrpc"], "2.0");
    assert_eq!(response["result"]["serverInfo"]["name"], "maieutik");
    assert!(response["result"]["capabilities"]["tools"].is_object());
}

#[tokio::test]
async fn tools_list_exposes_search_tools() {
    let server = McpServer::new();
    let request = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });

    let response = handle_jsonrpc_message(&server, &request)
        .await
        .expect("une réponse est attendue");

    let tools = response["result"]["tools"]
        .as_array()
        .expect("tools doit être un tableau");
    for expected in [
        "search_semantic",
        "search_keyword",
        "search_hybrid",
        "chat_complete",
        "health_check",
    ] {
        assert!(
            tools.iter().any(|tool| tool["name"] == expected),
            "outil manquant : {expected}"
        );
    }
}

#[tokio::test]
async fn tools_call_health_check_succeeds() {
    let server = McpServer::new();
    let request = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": { "name": "health_check", "arguments": {} }
    });

    let response = handle_jsonrpc_message(&server, &request)
        .await
        .expect("une réponse est attendue");

    assert_eq!(response["result"]["isError"], false);
    assert!(response["result"]["content"][0]["text"].is_string());
}

#[tokio::test]
async fn notifications_do_not_produce_a_body() {
    let server = McpServer::new();
    let request = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    assert!(handle_jsonrpc_message(&server, &request).await.is_none());
}
