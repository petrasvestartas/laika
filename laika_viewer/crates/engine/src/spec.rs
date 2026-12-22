//! Command metadata (`CommandSpec`, `ParamSpec`) and structured `CommandOutput`.

use laika_viewer_doc::Document;
use laika_viewer_model::{EntityId, Error, Result};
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

impl ParamSpec {
    pub const fn req(name: &'static str, kind: &'static str, description: &'static str) -> Self {
        Self {
            name,
            kind,
            required: true,
            description,
        }
    }

    pub const fn opt(name: &'static str, kind: &'static str, description: &'static str) -> Self {
        Self {
            name,
            kind,
            required: false,
            description,
        }
    }
}

/// Required number argument `key`; `missing` is the error text when it is absent.
pub(crate) fn req_f64(args: &Value, key: &str, missing: &str) -> Result<f64> {
    match args.get(key).and_then(Value::as_f64) {
        Some(number) => Ok(number),
        None => Err(Error::invalid(missing)),
    }
}

/// Required text argument `key`; `missing` is the error text when it is absent.
pub(crate) fn req_str<'a>(args: &'a Value, key: &str, missing: &str) -> Result<&'a str> {
    match args.get(key).and_then(Value::as_str) {
        Some(text) => Ok(text),
        None => Err(Error::invalid(missing)),
    }
}

/// Required list argument `key`; `missing` is the error text when it is absent.
pub(crate) fn req_array<'a>(args: &'a Value, key: &str, missing: &str) -> Result<&'a Vec<Value>> {
    match args.get(key).and_then(Value::as_array) {
        Some(items) => Ok(items),
        None => Err(Error::invalid(missing)),
    }
}

/// Structured result returned by every engine command execution.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CommandOutput {
    pub command_id: String,
    pub message: String,
    pub created: Vec<EntityId>,
    pub data: Value,
}

impl CommandOutput {
    /// Construct a non-creating `CommandOutput` for queries, transforms, and view/layer edits.
    pub fn ok(id: &str, message: impl Into<String>, data: Value) -> Self {
        Self {
            command_id: id.to_owned(),
            message: message.into(),
            created: Vec::new(),
            data,
        }
    }

    /// Construct a `CommandOutput` carrying newly created `EntityId`s.
    pub fn with_created(
        id: &str,
        message: impl Into<String>,
        created: Vec<EntityId>,
        data: Value,
    ) -> Self {
        Self {
            command_id: id.to_owned(),
            message: message.into(),
            created,
            data,
        }
    }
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
    pub const fn new(
        id: &'static str,
        label: &'static str,
        summary: &'static str,
        params: &'static [ParamSpec],
        mutates_doc: bool,
        run: fn(&mut Document, &Value) -> Result<CommandOutput>,
    ) -> Self {
        Self {
            id,
            label,
            summary,
            params,
            mutates_doc,
            run,
        }
    }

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
                serde_json::json!({ "type": json_ty, "description": p.description }),
            );
            if p.required {
                req.push(Value::String(p.name.to_owned()));
            }
        }
        serde_json::json!({ "type": "object", "properties": props, "required": req })
    }
}
