//! JSON-RPC 2.0 MCP dispatcher (`initialize`, `tools/list`, `tools/call`,
//! `resources/list`, `resources/read`) backed directly by `laika-viewer-engine`.

use laika_viewer_doc::Document;
use laika_viewer_engine::{COMMANDS, run_by_id};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Deserialize)]
struct RpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    #[serde(default)]
    id: Value,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct RpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Value>,
}

/// Stateful MCP session owning a `Document` and serializable UI state snapshot (`serde_json::Value`).
pub struct McpServer {
    pub doc: Document,
    pub ui_state: Value,
}

impl Default for McpServer {
    fn default() -> Self {
        Self {
            doc: Document::new(),
            ui_state: json!({ "panels": { "layers": true, "inspector": true } }),
        }
    }
}

impl McpServer {
    /// Process a single newline-delimited JSON-RPC 2.0 request and return the serialized reply.
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let req: RpcRequest = match serde_json::from_str(line) {
            Ok(r) => r,
            Err(e) => {
                let err = RpcResponse {
                    jsonrpc: "2.0",
                    id: Value::Null,
                    result: None,
                    error: Some(json!({ "code": -32700, "message": format!("parse error: {e}") })),
                };
                return serde_json::to_string(&err).ok();
            }
        };
        if req.method.starts_with("notifications/") {
            return None;
        }
        let resp = self.dispatch(req.id, &req.method, &req.params);
        serde_json::to_string(&resp).ok()
    }

    fn dispatch(&mut self, id: Value, method: &str, params: &Value) -> RpcResponse {
        match method {
            "initialize" => RpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({
                    "protocolVersion": "2024-11-05",
                    "serverInfo": { "name": "laika-viewer-mcp", "version": "0.1.0" },
                    "capabilities": { "tools": {}, "resources": {} }
                })),
                error: None,
            },
            "ping" => RpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({})),
                error: None,
            },
            "tools/list" => {
                let tools: Vec<Value> = COMMANDS
                    .iter()
                    .map(|spec| {
                        json!({
                            "name": spec.id,
                            "description": format!("{} — {}", spec.label, spec.summary),
                            "inputSchema": spec.json_schema(),
                        })
                    })
                    .collect();
                RpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: Some(json!({ "tools": tools })),
                    error: None,
                }
            }
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                match run_by_id(&mut self.doc, name, &args) {
                    Ok(out) => RpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: Some(json!({
                            "isError": false,
                            "content": [{
                                "type": "text",
                                "text": serde_json::to_string(&out).unwrap_or_default()
                            }]
                        })),
                        error: None,
                    },
                    Err(err) => RpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: Some(json!({
                            "isError": true,
                            "content": [{ "type": "text", "text": err.to_string() }]
                        })),
                        error: None,
                    },
                }
            }
            "resources/list" => RpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({
                    "resources": [
                        { "uri": "laika://document/summary", "name": "Document Summary", "mimeType": "application/json" },
                        { "uri": "laika://ui/state", "name": "UI State", "mimeType": "application/json" }
                    ]
                })),
                error: None,
            },
            "resources/read" => {
                let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
                let body = match uri {
                    "laika://ui/state" => self.ui_state.clone(),
                    "laika://document/summary" => json!({
                        "revision": self.doc.revision,
                        "object_count": self.doc.records.len(),
                        "objects": self.doc.records,
                        "layers": self.doc.layers,
                        "selection": self.doc.selection,
                        "camera": self.doc.camera,
                    }),
                    other => {
                        return RpcResponse {
                            jsonrpc: "2.0",
                            id,
                            result: None,
                            error: Some(json!({
                                "code": -32602,
                                "message": format!("unknown resource uri `{other}`"),
                            })),
                        };
                    }
                };
                RpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: Some(json!({
                        "contents": [{
                            "uri": uri,
                            "mimeType": "application/json",
                            "text": serde_json::to_string(&body).unwrap_or_default()
                        }]
                    })),
                    error: None,
                }
            }
            other => RpcResponse {
                jsonrpc: "2.0",
                id,
                result: None,
                error: Some(
                    json!({ "code": -32601, "message": format!("unknown method `{other}`") }),
                ),
            },
        }
    }
}

pub fn handle_jsonrpc_line(server: &mut McpServer, line: &str) -> Option<String> {
    server.handle_line(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_lists_dotted_engine_commands_and_executes_box_creation() {
        let mut srv = McpServer::default();
        let ping_reply = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":0,"method":"ping"}"#)
            .unwrap();
        assert!(ping_reply.contains("\"result\":{}"));

        let list_reply = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
            .unwrap();
        assert!(list_reply.contains("solid.box"));

        let call_reply = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"solid.box","arguments":{"dx":100,"dy":200,"dz":300}}}"#)
            .unwrap();
        assert!(call_reply.contains("\"isError\":false"));
        assert_eq!(srv.doc.records.len(), 1);

        let res_reply = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":3,"method":"resources/read","params":{"uri":"laika://document/summary"}}"#)
            .unwrap();
        assert!(res_reply.contains("\\\"object_count\\\":1"));

        let bad_uri = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":4,"method":"resources/read","params":{"uri":"laika://missing"}}"#)
            .unwrap();
        assert!(bad_uri.contains("-32602"));
    }
}
