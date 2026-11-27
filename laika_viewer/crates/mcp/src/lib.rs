//! L6 `laika-viewer-mcp`: pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 server
//! exposing every `laika-viewer-engine` command and serializable UI/document resources.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod server;

pub use server::{McpServer, handle_jsonrpc_line};
