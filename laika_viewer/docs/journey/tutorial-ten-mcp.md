# Tutorial 10 · Pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 server

## Goal

Build the `L6` `laika-viewer-mcp` crate (`Cargo.toml`, `lib.rs`, and `server.rs`) implementing the Model Context Protocol (`2024-11-05`) over synchronous newline-delimited JSON-RPC 2.0 in pure Rust, dynamically synthesizing tool definitions from all `114` `laika-viewer-engine` commands and serving live `laika://document/summary` and `laika://ui/state` resources without Python, Node.js, or async-runtime dependencies.

![Agent-authored timber portal frame — perforated steel BRep anchor plates, timber Element posts, mortised tie beams, transverse rafters, lofted NURBS barrel roof, and point-load arrows](../screenshots/tutorials/t10.png)

## How it works

`McpServer` couples a live `laika_viewer_doc::Document` with a serializable `ui_state: serde_json::Value` snapshot behind a pure synchronous message boundary, `handle_line(&mut self, line: &str) -> Option<String>` (also exposed as `handle_jsonrpc_line`):

- **Zero-drift schema synthesis (`COMMANDS[i].json_schema()`):** Every `CommandSpec` in `laika-viewer-engine` already declares its dotted `id`, human `label`, `summary`, and parameter metadata. In `tools/list`, `McpServer` maps `COMMANDS` directly into MCP tool descriptors (`name`, `description`, `inputSchema: spec.json_schema()`), ensuring the interactive `Command:` bar, headless CLI, and AI agent clients always share one compile-time command grammar across analytical `BRep` solids, rational `NURBS` surfacing, `Element` joinery, Gumball transforms, and point-cloud shading (`view.edl`, `view.point_size`, `view.lighting`, `view.arctic`).
- **Silent notifications and two-tier error separation:** Under JSON-RPC 2.0, client notifications (`req.method.starts_with("notifications/")`, such as `notifications/initialized`) carry no response expectation; `handle_line` returns `None` so stdio transports never emit spurious frames that desynchronize request IDs. Errors are cleanly partitioned into two tiers: transport and routing faults return top-level JSON-RPC `error` objects (`-32700` malformed JSON parse error, `-32601` unknown method, `-32602` unknown `resources/read` URI), whereas domain validation failures inside `tools/call` (`run_by_id` returning `Err(err)`) return a valid JSON-RPC `result` carrying `"isError": true` and diagnostic text so an agent can inspect geometric bounds errors and retry immediately.
- **Live `laika://` inspection resources:** `resources/list` advertises `laika://document/summary` and `laika://ui/state`, and `resources/read` serializes either the live document state (`revision`, `object_count`, `objects`, `layers`, `selection`, `camera`) or the workbench `ui_state` JSON value on demand.

## Prerequisites and owned files

Requires [Tutorial 8](tutorial-eight-commands.md). Owns **3 files** in `crates/mcp/`:

1. `crates/mcp/Cargo.toml`
2. `crates/mcp/src/lib.rs`
3. `crates/mcp/src/server.rs`

### Append-only checkpoint slice (`Stage 10`)

Append `"crates/mcp"` and `laika-viewer-mcp` to root `Cargo.toml` and append `pub use laika_viewer_mcp as mcp;` to `src/lib.rs`:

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

### Two-tier JSON-RPC framing, `COMMANDS` tool routing, and parametric portal domain guards (`crates/mcp/src/server.rs:45:191`)

![3D parametric timber portal coordinates, lofted NURBS vault, and bore radius domain guard](../screenshots/tutorials/explain-10-mcp.png)

```rust
--8<-- "laika_viewer/crates/mcp/src/server.rs:45:191"
```

Tracing an agent-authored parametric timber portal workflow (matching the hero assembly above) illustrates why `McpServer::dispatch` separates protocol errors from domain `isError: true` tool results:

1. **Handshake and silent notification (`initialize` → `notifications/initialized`):** Calling `"initialize"` returns `"protocolVersion": "2024-11-05"` along with `tools` and `resources` capabilities; when the client follows up with `"method": "notifications/initialized"`, `handle_line` short-circuits to `None`.
2. **Parametric modeling and `isError: true` self-correction (`tools/call`):** Suppose an agent places four perforated steel anchor plates at `(±420, ±280, 0) mm` (`190 × 190 × 36 mm` blocks) via `solid.block_with_hole`, erects `96 × 96 × 480 mm` timber posts and `1,040 mm` tie beams, and lofts three `YZ` `curve.arc` ribs (`x ∈ {-500, 0, +500} mm`, apex `z = 920 mm`) into a quadratic `NURBS` barrel canopy. If the agent initially requests `"hole_radius": 110` on a `190 × 190 mm` plate—violating the bore domain invariant `2 * r < 0.96 * min(dx, dy)` (`r < 91.2 mm`)—`run_by_id` returns `Err("InvalidInput: hole_radius must fit inside min(dx, dy) / 2")` without mutating `self.doc` or its `undo_stack`. Because `tools/call` wraps that error into `result: { "isError": true, "content": [{ "type": "text", "text": "..." }] }` rather than severing the JSON-RPC session, the model reads the exact geometric bound and retries with `"hole_radius": 36` on its next turn.
3. **Closed-loop state verification (`resources/read`):** Reading `"uri": "laika://document/summary"` returns the exact `revision`, `object_count`, `EntityRecord` list, `Layer` hierarchy, active `selection`, and SI `OrbitCamera` pose (`target_m`, `distance_m`), while an unrecognized URI such as `"laika://missing"` returns JSON-RPC protocol error `-32602`.

## Build

### Step 1 · `crates/mcp/Cargo.toml`

Link only `laika-viewer-{model,doc,engine}`, `serde`, and `serde_json`—keeping `laika-viewer-mcp` free of windowing, GPU, or async-executor crates so it compiles identically for native stdio binaries and `wasm32-unknown-unknown`.

```toml
--8<-- "laika_viewer/crates/mcp/Cargo.toml"
```

### Step 2 · `crates/mcp/src/lib.rs`

Expose `pub mod server` and re-export `McpServer` alongside the stateless convenience wrapper `handle_jsonrpc_line`.

```rust
--8<-- "laika_viewer/crates/mcp/src/lib.rs"
```

### Step 3 · `crates/mcp/src/server.rs`

Implement `RpcRequest`, `RpcResponse`, and `McpServer` (`handle_line` and `dispatch` covering `initialize`, `ping`, `tools/list`, `tools/call`, `resources/list`, and `resources/read`), mapping malformed JSON to `-32700`, unknown URIs to `-32602`, unknown methods to `-32601`, `notifications/*` to `None`, and engine `Err` values to `isError: true` tool results.

```rust
--8<-- "laika_viewer/crates/mcp/src/server.rs"
```

## Run and observe

Lint, run the in-memory JSON-RPC protocol test, and verify `wasm32` compilation:

```sh
cargo clippy -p laika-viewer-mcp --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-mcp -- --nocapture
cargo check -p laika-viewer-mcp --target wasm32-unknown-unknown
```

`mcp_lists_dotted_engine_commands_and_executes_box_creation` verifies `ping`, `tools/list` over all `114` engine commands, `solid.box` creation via `tools/call`, live `laika://document/summary` inspection, and `-32602` rejection on invalid resource URIs.

## Predict and try

Once `laika-viewer-cli` is wired in [Tutorial 11](tutorial-eleven-cli.md) (or directly inside `server::tests` now), predict the three JSON-RPC 2.0 replies when piping `solid.box`, an out-of-range `view.edl` call, and `laika://document/summary` over `mcp`:

```sh
printf '%s\n%s\n%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"solid.box","arguments":{"dx":100,"dy":200,"dz":300}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"view.edl","arguments":{"strength":9.0}}}' \
  '{"jsonrpc":"2.0","id":3,"method":"resources/read","params":{"uri":"laika://document/summary"}}' \
  | cargo run -q -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- mcp
```

- **Reply `1` (`solid.box`):** Returns `"isError": false` with `"command_id": "solid.box"`, `"message": "Created Box #1 (100x200x300 mm)"`, and `"volume_m3": 0.006` (`0.1 × 0.2 × 0.3 m³`).
- **Reply `2` (`view.edl` out of bounds):** Returns a valid JSON-RPC `result` with `"isError": true` and ``"OutOfBounds: `strength` must be in [0.0, 4.0]"`` while leaving `self.doc` intact—so changing `"strength"` to `0.6` succeeds cleanly on the next call.
- **Reply `3` (`resources/read`):** Returns `"object_count": 1` containing `Box` `#1` and selection `[1]`.

## Question and answer

**How does synthesizing `tools/list` directly from `laika_viewer_engine::COMMANDS` prevent schema drift when evolving CAD commands?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace what breaks when MCP tool definitions live in a separate handwritten Python wrapper or static `.json` manifest and an engine command renames a parameter (such as `dz` → `height`) or tightens a required flag.

    **The answer:** Because `COMMANDS` is the single static source of truth in `L5`, adding or updating one `CommandSpec` simultaneously updates `Command:` autocomplete, CLI `exec --cmd` parsing, `laika-viewer-cli schema`, and MCP `tools/list` + `tools/call` at compile time.

## Validation

Run `cargo clippy -p laika-viewer-mcp --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika-viewer-mcp`, and `cargo check -p laika-viewer-mcp --target wasm32-unknown-unknown` to verify zero warnings across the unit test and doc-test.
