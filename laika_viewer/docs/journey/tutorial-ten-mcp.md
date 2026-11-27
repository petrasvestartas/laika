# Tutorial 10 · Pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 server

## Goal

Build the `L6` `laika-viewer-mcp` crate (`lib.rs` and `server.rs`) serving the Model Context Protocol (`2024-11-05`) over JSON-RPC 2.0 in pure Rust, dynamically exposing all `33` `laika-viewer-engine` commands and `laika://` state resources without Python or JavaScript wrappers.

![Jointed Element added alongside the showcase scene via MCP tools/call -> element.box](../screenshots/tutorials/t10.png)

## How it works

`McpServer` owns a live `Document` and serializable `ui_state` JSON value. Because every `CommandSpec` in `laika-viewer-engine` already declares `id`, `label`, `summary`, and `json_schema()`, `tools/list` synthesizes the entire MCP tool catalog directly from `COMMANDS`—eliminating schema drift between the interactive UI, CLI, and AI agents. `tools/call` routes `"name"` and `"arguments"` straight into `run_by_id`, while `resources/read` serves live `laika://document/summary` and `laika://ui/state` snapshots.

![JSON-RPC 2.0 MCP dispatcher, zero-drift COMMANDS tool schemas, and laika:// document/UI resources](../screenshots/tutorials/explain-10-mcp.png)

## Prerequisites and owned files

Requires [Tutorial 8](tutorial-eight-commands.md). Owns **3 files** in `crates/mcp/`:

1. `crates/mcp/Cargo.toml`
2. `crates/mcp/src/lib.rs`
3. `crates/mcp/src/server.rs`

### Compilable checkpoint slice (`Stage 10`)

Append `"crates/mcp"` to `[workspace].members` in `Cargo.toml` and `pub use laika_viewer_mcp as mcp;` to `src/lib.rs`.

## Core code walkthrough

### Dynamic `tools/list` and `tools/call` over `COMMANDS` (`crates/mcp/src/server.rs:67:126`)

```rust
--8<-- "laika_viewer/crates/mcp/src/server.rs:67:126"
```

Notice how `tools/call` maps domain `Error` values into MCP's `isError: true` content block rather than crashing or closing the JSON-RPC stream, allowing an LLM client to inspect parameter errors (`"minor_radius must be smaller than major_radius"`) and self-correct on the next turn.

## Build

### Step 1 · `crates/mcp/Cargo.toml` and `src/lib.rs`

Create the pure-Rust MCP crate manifest and library root:

```toml
--8<-- "laika_viewer/crates/mcp/Cargo.toml"
```

```rust
--8<-- "laika_viewer/crates/mcp/src/lib.rs"
```

### Step 2 · `crates/mcp/src/server.rs`

Type `crates/mcp/src/server.rs` implementing `initialize`, `tools/list`, `tools/call`, `resources/list`, and `resources/read`.

```rust
--8<-- "laika_viewer/crates/mcp/src/server.rs"
```

## Run and observe

Run the MCP JSON-RPC unit tests and verify `wasm32-unknown-unknown` compatibility:

```sh
cargo clippy -p laika-viewer-mcp --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-mcp
cargo check -p laika-viewer-mcp --target wasm32-unknown-unknown
```

`mcp_lists_dotted_engine_commands_and_executes_box_creation` verifies both `tools/list` discovery and stateful `solid.box` execution.

## Predict and try

Predict what `McpServer::handle_line` returns when a client sends `{"jsonrpc":"2.0","method":"notifications/initialized"}` (a JSON-RPC notification with no reply expected). Line `60` checks `req.method.starts_with("notifications/")` and returns `None` so stdio transport emits zero spurious response lines, strictly obeying the MCP JSON-RPC 2.0 specification.

## Question and answer

**How does generating `tools/list` from `laika_viewer_engine::COMMANDS` prevent silent bugs when adding a 34th CAD command?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace what happens if MCP schemas live in a separate handwritten Python or JSON file whenever a command renames a parameter (for example `dz` -> `height`).

    **The answer:** With a single static `COMMANDS` slice in `L5`, adding one `CommandSpec` simultaneously registers Command Dock autocomplete, CLI `exec --cmd` parsing, `laika-viewer-cli schema`, and MCP `tools/list` + `tools/call` with compile-time type safety.

## Validation

Verified via `cargo clippy -p laika-viewer-mcp -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-mcp` (`1/1` passed), `cargo check -p laika-viewer-mcp --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 10`).
