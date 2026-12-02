//! JSON-RPC 2.0 MCP dispatcher (`initialize`, `tools/list`, `tools/call`,
//! `resources/list`, `resources/read`) backed directly by `laika-viewer-engine`.

use laika_viewer_doc::Document;
use laika_viewer_engine::{COMMANDS, run_by_id, run_command_line};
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

    fn document_summary(&self) -> Value {
        let b = self.doc.selection_or_scene_bounds();
        let bounds_mm = b.is_valid().then(|| {
            let (lo, hi) = (b.min_point(), b.max_point());
            json!({ "min": [lo[0], lo[1], lo[2]], "max": [hi[0], hi[1], hi[2]] })
        });
        json!({
            "revision": self.doc.revision,
            "object_count": self.doc.records.len(),
            "objects": self.doc.records,
            "layers": self.doc.layers,
            "active_layer": self.doc.active_layer,
            "selection": self.doc.selection,
            "camera": self.doc.camera,
            "cplane": self.doc.cplane,
            "snap": self.doc.snap,
            "display": self.doc.display,
            "bounds_mm": bounds_mm,
        })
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
                let mut tools: Vec<Value> = COMMANDS
                    .iter()
                    .map(|spec| {
                        json!({
                            "name": spec.id,
                            "description": format!("{} — {}", spec.label, spec.summary),
                            "inputSchema": spec.json_schema(),
                        })
                    })
                    .collect();
                tools.push(json!({
                    "name": "command.run",
                    "description": "Command Run — Execute any Command: line (dotted ID or Rhino/Session alias)",
                    "inputSchema": {
                        "type": "object",
                        "properties": { "line": { "type": "string", "description": "Command line text" } },
                        "required": ["line"],
                    },
                }));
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
                let res = if matches!(name, "command.run" | "command_run") {
                    let line = args.get("line").and_then(Value::as_str).unwrap_or("");
                    run_command_line(&mut self.doc, line)
                } else {
                    let canonical = if name.contains('.') {
                        name.to_owned()
                    } else {
                        name.replacen('_', ".", 1)
                    };
                    run_by_id(&mut self.doc, &canonical, &args)
                };
                match res {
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
                        { "uri": "laika://ui/state", "name": "UI State", "mimeType": "application/json" },
                        { "uri": "scene://inspect", "name": "Scene Inspect", "mimeType": "application/json" },
                        { "uri": "scene://objects", "name": "Scene Objects", "mimeType": "application/json" },
                    ]
                })),
                error: None,
            },
            "resources/read" => {
                let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
                let body = match uri {
                    "laika://ui/state" => self.ui_state.clone(),
                    "laika://document/summary" | "scene://inspect" => self.document_summary(),
                    "scene://objects" => json!({ "objects": self.doc.records }),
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
    fn mcp_supports_dotted_and_underscore_tools_command_run_and_scene_resources() {
        let mut srv = McpServer::default();
        let list_reply = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
            .unwrap();
        assert!(list_reply.contains("solid.box") && list_reply.contains("command.run"));

        let snake_reply = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"solid_box","arguments":{"dx":100,"dy":200,"dz":300}}}"#)
            .unwrap();
        assert!(snake_reply.contains("\"isError\":false") && srv.doc.records.len() == 1);

        let cmd_reply = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"command.run","arguments":{"line":"Arctic On"}}}"#)
            .unwrap();
        assert!(cmd_reply.contains("\"isError\":false"));

        let inspect = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":4,"method":"resources/read","params":{"uri":"scene://inspect"}}"#)
            .unwrap();
        assert!(
            inspect.contains("\\\"object_count\\\":1") && inspect.contains("\\\"bounds_mm\\\"")
        );

        let bad_uri = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":5,"method":"resources/read","params":{"uri":"laika://missing"}}"#)
            .unwrap();
        assert!(bad_uri.contains("-32602"));
    }
}
