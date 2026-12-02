# Tutorial 10 · Pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 server

## Goal

Build `laika-viewer-mcp` (`Cargo.toml`, `lib.rs`, and `server.rs`) implementing Model Context Protocol (`2024-11-05`) over synchronous newline-delimited JSON-RPC 2.0, exposing all `114` `laika-viewer-engine` commands and live `laika://` document and UI resources.

![Agent-authored timber portal frame — perforated steel BRep anchor plates, timber Element posts, mortised tie beams, transverse rafters, lofted NURBS barrel roof, and point-load arrows](../screenshots/tutorials/t10.png)

## How it works

`McpServer` pairs a `laika_viewer_doc::Document` with a `ui_state: serde_json::Value` snapshot behind `handle_line(&mut self, line: &str) -> Option<String>`:

- **Compile-time schema synthesis (`tools/list`):** Maps `laika_viewer_engine::COMMANDS` directly into MCP tool descriptors via `spec.json_schema()`, sharing one grammar across `Command:`, CLI `exec`, and MCP clients.
- **Silent notifications and two-tier errors (`handle_line`, `dispatch`):** Returns `None` for `notifications/*`, top-level JSON-RPC errors (`-32700`, `-32601`, `-32602`) for transport or URI faults, and `"isError": true` tool results when `run_by_id` rejects invalid domain inputs.
- **Live state resources (`resources/list`, `resources/read`):** Serves `laika://document/summary` (`revision`, `object_count`, `objects`, `layers`, `selection`, `camera`) and `laika://ui/state`.

## Prerequisites and owned files

Requires [Tutorial 8](tutorial-eight-commands.md). Owns **3 files** in `crates/mcp/`:

1. `crates/mcp/Cargo.toml`
2. `crates/mcp/src/lib.rs`
3. `crates/mcp/src/server.rs`

### Append-only checkpoint slice (`Stage 10`)

Append `"crates/mcp"` and `laika-viewer-mcp` to root `Cargo.toml`, and append `pub use laika_viewer_mcp as mcp;` to `src/lib.rs`:

```toml
# Append to [workspace].members in Cargo.toml:
    "crates/mcp",

# Append to [workspace.dependencies]:
laika-viewer-mcp = { path = "crates/mcp" }

# Append to [dependencies]:
laika-viewer-mcp.workspace = true
```

```rust
// Append to src/lib.rs:
pub use laika_viewer_mcp as mcp;
```

## Core code walkthrough

### Two-tier JSON-RPC framing and `COMMANDS` tool routing (`crates/mcp/src/server.rs:45:191`)

![3D parametric timber portal coordinates, lofted NURBS vault, and bore radius domain guard](../screenshots/tutorials/explain-10-mcp.png)

```rust
--8<-- "laika_viewer/crates/mcp/src/server.rs:45:191"
```

- **Handshake (`initialize`):** Returns `"protocolVersion": "2024-11-05"` with `tools` and `resources`; `notifications/*` returns `None`.
- **Domain errors (`tools/call`):** `"hole_radius": 110` on a `190 × 190 mm` `solid.block_with_hole` violates `2 * r < 0.96 * min(dx, dy)`; `run_by_id` leaves `self.doc` intact and returns `"isError": true` so the caller retries `"hole_radius": 36`.
- **Resources (`resources/read`):** `"laika://document/summary"` serializes entities, layers, selection, and SI `OrbitCamera` state; unknown URIs return `-32602`.

## Build

### Step 1 · `crates/mcp/Cargo.toml`

Links `laika-viewer-{model,doc,engine}`, `serde`, and `serde_json` without windowing, GPU, or async runtime dependencies.

```toml
--8<-- "laika_viewer/crates/mcp/Cargo.toml"
```

### Step 2 · `crates/mcp/src/lib.rs`

Exposes `pub mod server` and re-exports `McpServer` alongside the stateless `handle_jsonrpc_line` helper.

```rust
--8<-- "laika_viewer/crates/mcp/src/lib.rs"
```

### Step 3 · `crates/mcp/src/server.rs`

Implements `RpcRequest`, `RpcResponse`, and `McpServer` (`initialize`, `ping`, `tools/list`, `tools/call`, `resources/list`, and `resources/read`).

```rust
--8<-- "laika_viewer/crates/mcp/src/server.rs"
```

## Run and observe

Lint, run the in-memory JSON-RPC protocol test, and check `wasm32` compilation:

```sh
cargo clippy -p laika-viewer-mcp --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-mcp -- --nocapture
cargo check -p laika-viewer-mcp --target wasm32-unknown-unknown
```

`mcp_lists_dotted_engine_commands_and_executes_box_creation` verifies `ping`, `tools/list` across all `114` commands, `solid.box` execution, `laika://document/summary`, and `-32602` error codes.

## Predict and try

Pipe a valid `solid.box` call, an out-of-bounds `view.edl` call, and `laika://document/summary` into `laika-viewer-cli mcp` ([Tutorial 11](tutorial-eleven-cli.md)):

```sh
printf '%s\n%s\n%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"solid.box","arguments":{"dx":100,"dy":200,"dz":300}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"view.edl","arguments":{"strength":9.0}}}' \
  '{"jsonrpc":"2.0","id":3,"method":"resources/read","params":{"uri":"laika://document/summary"}}' \
  | cargo run -q -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- mcp
```

- **Reply `1`:** Returns `"isError": false` with `"volume_m3": 0.006` for `Box #1` (`100 × 200 × 300 mm`).
- **Reply `2`:** Returns `"isError": true` because `strength` must lie in `[0.0, 4.0]`, leaving `self.doc` unchanged.
- **Reply `3`:** Returns `"object_count": 1` and `"selection": [1]`.

## Question and answer

**How does building `tools/list` from `laika_viewer_engine::COMMANDS` prevent schema drift?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider what happens when a separate JSON manifest defines tool arguments and an engine command renames `dz` to `height`.

    **The answer:** `COMMANDS` is the single compile-time source of truth in `L5`, updating `Command:` completion, CLI `schema`, and MCP `tools/list` and `tools/call` together.

## Validation

Run `cargo clippy -p laika-viewer-mcp --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika-viewer-mcp`, and `cargo check -p laika-viewer-mcp --target wasm32-unknown-unknown`.
