//! Command metadata (`CommandSpec`, `ParamSpec`) and structured `CommandOutput`.

use laika_viewer_doc::Document;
use laika_viewer_model::{EntityId, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Single documented parameter in a `CommandSpec` (rendered in CLI help & MCP JSON Schema).
#[derive(Clone, Copy, Debug)]
pub struct ParamSpec {
    pub name: &'static str,
    pub kind: &'static str,
    pub required: bool,
    pub description: &'static str,
}

/// Structured result returned by every engine command execution.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CommandOutput {
    pub command_id: String,
    pub message: String,
    pub created: Vec<EntityId>,
    pub data: Value,
}

/// Immutable descriptor for one dotted lowercase command (`<area>.<thing>[.<variant>]`).
#[derive(Clone, Copy)]
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub summary: &'static str,
    pub params: &'static [ParamSpec],
    pub mutates_doc: bool,
    pub run: fn(&mut Document, &Value) -> Result<CommandOutput>,
}

impl CommandSpec {
    /// Emit JSON Schema `inputSchema` object consumed directly by MCP `tools/list`.
    pub fn json_schema(&self) -> Value {
        let mut props = serde_json::Map::new();
        let mut req = Vec::new();
        for p in self.params {
            let json_ty = match p.kind {
                "f64" | "number" => "number",
                "u64" | "integer" => "integer",
                "bool" | "boolean" => "boolean",
                "vec3" | "points" | "ids" => "array",
                _ => "string",
            };
            props.insert(
                p.name.to_owned(),
                serde_json::json!({
                    "type": json_ty,
                    "description": p.description,
                }),
            );
            if p.required {
                req.push(Value::String(p.name.to_owned()));
            }
        }
        serde_json::json!({
            "type": "object",
            "properties": props,
            "required": req,
        })
    }
}
