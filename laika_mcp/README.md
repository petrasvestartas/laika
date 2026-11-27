# `session-mcp` — FastMCP Server for Laika Viewer

`laika_mcp` exposes the Laika Viewer shared `viewer_core::op::Op` API as Model Context Protocol (MCP) tools and resources over `laika-viewer-cli serve --stdio`.

- **Single geometry engine:** All scene mutations, measurements, layer edits, and `.session` / `.obj` / `.pb` file operations execute inside Rust (`laika_rs` + `viewer-core`), guaranteeing byte-for-byte parity with the interactive command dock and `laika-viewer-cli`.
- **FastMCP + zero-dependency fallback:** Uses `fastmcp.FastMCP` or `mcp.server.fastmcp.FastMCP` when installed, and includes a built-in JSON-RPC 2.0 MCP stdio server so `python -m laika_mcp.server` works offline in minimal environments as well.

## Quick Start

```bash
# Run MCP server over stdio
PYTHONPATH=laika/laika_mcp/src python3 -m laika_mcp.server
```
