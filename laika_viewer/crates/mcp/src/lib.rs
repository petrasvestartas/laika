//! L6 `laika-viewer-mcp`: pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 server
//! exposing every `laika-viewer-engine` command and serializable UI/document resources.
//!
//! ```rust
//! use laika_viewer_mcp::McpServer;
//! let mut srv = McpServer::default();
//! let reply = srv.handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#);
//! assert!(reply.is_some());
//! ```

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod server;

pub use server::{McpServer, handle_jsonrpc_line};
