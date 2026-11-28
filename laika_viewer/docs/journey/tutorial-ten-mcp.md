# Tutorial 10 · Pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 server

## Goal

Build the `L6` `laika-viewer-mcp` crate (`lib.rs` and `server.rs`) serving the Model Context Protocol (`2024-11-05`) over JSON-RPC 2.0 in pure Rust, dynamically exposing all **`38` `laika-viewer-engine` commands** and `laika://` state resources without Python or JavaScript wrappers.

![Agent-authored timber portal frame — perforated steel BRep anchor plates, mortised timber Element posts & tie beams, transverse rafters, lofted NURBS barrel roof, and point-load arrows](../screenshots/tutorials/t10.png)

## How it works

`McpServer` owns a live `Document` and serializable `ui_state` JSON value. Because every `CommandSpec` in `laika-viewer-engine` already declares `id`, `label`, `summary`, and `json_schema()`, `tools/list` synthesizes the entire `38`-tool MCP catalog directly from `COMMANDS`—eliminating schema drift between the interactive UI, CLI, and AI agents. `tools/call` routes `"name"` and `"arguments"` straight into `run_by_id` (allowing an agent to build perforated steel BRep base plates, cross-lapped timber `Element` frames, and rational NURBS vaults programmatically), while `resources/read` serves live `laika://document/summary` and `laika://ui/state` snapshots.

![JSON-RPC 2.0 MCP dispatcher, zero-drift 38-command schemas, and laika:// document/UI resources](../screenshots/tutorials/explain-10-mcp.png)

## Prerequisites and owned files

Requires [Tutorial 8](tutorial-eight-commands.md). Owns **3 files** in `crates/mcp/`:

1. `crates/mcp/Cargo.toml`
2. `crates/mcp/src/lib.rs`
3. `crates/mcp/src/server.rs`

### Compilable checkpoint slice (`Stage 10`)

Add `laika-viewer-mcp` to root `Cargo.toml` and re-export `mcp` alongside `ui` in `src/lib.rs`:

```toml
# In root Cargo.toml:
# 1) Append "crates/mcp" to [workspace].members
# 2) Append to [workspace.dependencies]:
laika-viewer-mcp = { path = "crates/mcp" }

# 3) Append to [dependencies]:
laika-viewer-mcp.workspace = true
```

```rust
// Root src/lib.rs at Stage 10:
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
pub use laika_viewer_ui_egui as ui;
pub use laika_viewer_mcp as mcp;
```

## Core code walkthrough

### Dynamic `tools/list` and `tools/call` over `COMMANDS` (`crates/mcp/src/server.rs:67:126`)

```rust
--8<-- "laika_viewer/crates/mcp/src/server.rs:67:126"
```

Notice how `tools/call` maps domain `Error` values into MCP's `isError: true` content block rather than crashing or closing the JSON-RPC stream, allowing an LLM client to inspect parameter errors (`"hole_radius must fit inside min(dx, dy) / 2"`) and self-correct on the next turn.

## Build

### Step 1 · `crates/mcp/Cargo.toml`

- **What you're building:** Manifest for `L6` `laika-viewer-mcp` depending only on `model`, `doc`, `engine`, `serde`, and `serde_json`.
- **Key invariant:** Zero Python, Node.js, or async runtime bloat—`McpServer::handle_line(&mut self, line: &str) -> Option<String>` is pure synchronous JSON-RPC `2.0` that compiles on both native stdio and `wasm32`!
- **Watch out for:** Do not depend on `ui-egui` or `wgpu` here; `ui_state` is stored as a pure `serde_json::Value`.

```toml
--8<-- "laika_viewer/crates/mcp/Cargo.toml"
```

### Step 2 · `crates/mcp/src/lib.rs`

- **What you're building:** Crate root exporting `McpServer` and `MCP_PROTOCOL_VERSION` (`"2024-11-05"`).
- **Key invariant:** Keeping transport (`stdin`/`stdout` in `laika-viewer-cli mcp`) separate from protocol framing (`handle_line`) makes every JSON-RPC method trivially unit-testable in memory.
- **Watch out for:** Keep `#![cfg_attr(test, allow(...))]` consistent with workspace lints.

```rust
--8<-- "laika_viewer/crates/mcp/src/lib.rs"
```

### Step 3 · `crates/mcp/src/server.rs`

- **What you're building:** Complete MCP JSON-RPC 2.0 server (`initialize`, `ping`, `tools/list`, `tools/call`, `resources/list`, `resources/read`).
- **Key invariant:** JSON-RPC notifications (`method.starts_with("notifications/")`) MUST return `None` so stdio emits zero spurious response lines.
- **Watch out for:** Invalid JSON lines return standard JSON-RPC code `-32700` (`Parse error`), while unknown methods return `-32601` (`Method not found`).

```rust
--8<-- "laika_viewer/crates/mcp/src/server.rs"
```

## Run and observe

Run the MCP JSON-RPC unit tests and verify `wasm32-unknown-unknown` compatibility:

```sh
cargo clippy -p laika-viewer-mcp --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-mcp -- --nocapture
cargo check -p laika-viewer-mcp --target wasm32-unknown-unknown
```

`mcp_lists_dotted_engine_commands_and_executes_box_creation` verifies `tools/list` (`38` tools), stateful `solid.box` execution via `tools/call`, and live `laika://document/summary` inspection.

## Predict and try

Once you add `laika-viewer-cli` in [Tutorial 11](tutorial-eleven-cli.md) (or inside `server::tests` right now), predict the two JSON-RPC responses when piping a perforated BRep block + SI volume query over MCP:

```sh
printf '%s\n%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"solid.block_with_hole","arguments":{"dx":240,"dy":240,"dz":60,"hole_radius":50}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"resources/read","params":{"uri":"laika://document/summary"}}' \
  | cargo run -q -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- mcp
```

Response `1` returns `isError: false` with `"id": 1` and `"volume_m3": 0.002985...`, and response `2` returns `"object_count": 1` with `EntityRecord { kind: "BRep", name: "PerforatedBlock", ... }`!

## Question and answer

**How does generating `tools/list` from `laika_viewer_engine::COMMANDS` prevent silent bugs when adding a 39th CAD command?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace what happens if MCP schemas live in a separate handwritten Python or JSON file whenever a command renames a parameter (for example `dz` -> `height`).

    **The answer:** With a single static `COMMANDS` slice in `L5`, adding one `CommandSpec` simultaneously registers Command Dock autocomplete, CLI `exec --cmd` parsing, `laika-viewer-cli schema`, and MCP `tools/list` + `tools/call` with compile-time type safety.

## Validation

Verified via `cargo clippy -p laika-viewer-mcp -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-mcp` (`1/1` passed), `cargo check -p laika-viewer-mcp --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 10`).
