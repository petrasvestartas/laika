# Tutorial 10 · Pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 server

## Goal

Build the `L6` `laika-viewer-mcp` crate (`lib.rs` and `server.rs`) serving the Model Context Protocol (`2024-11-05`) over JSON-RPC 2.0 in pure Rust, dynamically exposing all **`114` `laika-viewer-engine` commands** (now including `view.edl` for live PointCloud Eye-Dome Lighting control!) and `laika://` state resources without Python or JavaScript wrappers.

![Agent-authored timber portal frame — perforated steel BRep anchor plates, mortised timber Element posts & tie beams, transverse rafters, lofted NURBS barrel roof, and point-load arrows](../screenshots/tutorials/t10.png)

## How it works

`McpServer` owns a live `Document` and serializable `ui_state` JSON value. Because every `CommandSpec` in `laika-viewer-engine` already declares `id`, `label`, `summary`, and `json_schema()`, `tools/list` synthesizes the entire `114`-tool MCP catalog directly from `COMMANDS`—eliminating schema drift between the interactive UI, CLI, and AI agents across solid/NURBS modeling, Gumball transforms, and viewport shading controls (`view.edl`, `view.point_size`, `view.lighting`, `view.arctic`). `tools/call` routes `"name"` and `"arguments"` straight into `run_by_id` (allowing an agent to build analytical `BRep` boxes, perforated steel base plates, cross-lapped timber `Element` frames, rational NURBS vaults, and Potree `PointCloud` views programmatically), while `resources/read` serves live `laika://document/summary` and `laika://ui/state` snapshots.

![JSON-RPC 2.0 MCP dispatcher, zero-drift 114-command schemas, and laika:// document/UI resources](../screenshots/tutorials/explain-10-mcp.png)

## Prerequisites and owned files

Requires [Tutorial 8](tutorial-eight-commands.md). Owns **3 files** in `crates/mcp/` (every file `<= 230` lines):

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

### Dynamic `tools/list` and `tools/call` over `COMMANDS` (`crates/mcp/src/server.rs:67:132`)

```rust
--8<-- "laika_viewer/crates/mcp/src/server.rs:67:132"
```

Notice how `tools/call` maps domain `Error` values into MCP's `isError: true` content block rather than crashing or closing the JSON-RPC stream, allowing an LLM client to inspect parameter bounds errors (`"`strength` must be in [0.0, 4.0]"` or `"hole_radius must fit inside min(dx, dy) / 2"`) and self-correct on the next turn.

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

`mcp_lists_dotted_engine_commands_and_executes_box_creation` verifies `tools/list` (`114` tools), stateful `solid.box` execution via `tools/call`, and live `laika://document/summary` inspection.

## Predict and try

Once you add `laika-viewer-cli` in [Tutorial 11](tutorial-eleven-cli.md) (or inside `server::tests` right now), predict the three JSON-RPC 2.0 responses when piping `solid.box`, `view.edl`, and a `laika://document/summary` read over MCP:

```sh
printf '%s\n%s\n%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"solid.box","arguments":{"dx":100,"dy":200,"dz":300}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"view.edl","arguments":{"strength":"0.6"}}}' \
  '{"jsonrpc":"2.0","id":3,"method":"resources/read","params":{"uri":"laika://document/summary"}}' \
  | cargo run -q -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- mcp
```

- **Response `1` (`solid.box`):** Returns `"isError": false` with `"command_id": "solid.box"`, `"message": "Created Box #1 (100x200x300 mm)"`, and `"data": {"id": 1, "volume_m3": 0.006}` (`0.1 × 0.2 × 0.3 m^3`).
- **Response `2` (`view.edl`):** Updates `doc.display.edl_strength = 0.6` for Reverse-Z `PointCloud` Eye-Dome Lighting (`fs_edl`) and returns `"isError": false` with `"message": "PointCloud EDL: 0.60"` and `"data": {"edl_strength": 0.6}` (passing `"strength": "9.0"` instead returns `"isError": true` with `"`strength` must be in [0.0, 4.0]"` so the agent can self-correct!).
- **Response `3` (`resources/read`):** Returns `"object_count": 1` with `EntityRecord { kind: "BRep", name: "Box", ... }` and the active selection `[1]`!

## Question and answer

**How does generating `tools/list` from `laika_viewer_engine::COMMANDS` prevent silent bugs when adding a 115th CAD command?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace what happens if MCP schemas live in a separate handwritten Python or JSON file whenever a command renames a parameter (for example `dz` -> `height`).

    **The answer:** With a single static `COMMANDS` slice in `L5`, adding one `CommandSpec` simultaneously registers Command Dock autocomplete, CLI `exec --cmd` parsing, `laika-viewer-cli schema`, and MCP `tools/list` + `tools/call` with compile-time type safety.

## Validation

Verified via `cargo clippy -p laika-viewer-mcp -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-mcp` (`1/1` passed), `cargo check -p laika-viewer-mcp --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 10`).
