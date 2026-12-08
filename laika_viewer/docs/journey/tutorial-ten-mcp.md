# Tutorial 10 · Pure-Rust Model Context Protocol (MCP) & Python FastMCP Server

## Goal

Build `laika-viewer-mcp` (`Cargo.toml`, `lib.rs`, and `server.rs`) implementing Model Context Protocol (`2024-11-05`) over synchronous newline-delimited JSON-RPC 2.0, and connect it to `.mcp.json` and the `127`-tool Python `FastMCP` server (`laika_mcp/`).

![Agent-authored timber portal frame — perforated steel BRep anchor plates, timber Element posts, mortised tie beams, transverse rafters, lofted NURBS barrel roof, and point-load arrows](../screenshots/tutorials/t10.png)

## How it works

`McpServer` pairs a `laika_viewer_doc::Document` with a `ui_state: serde_json::Value` snapshot behind `handle_line(&mut self, line: &str) -> Option<String>`, serving as both a standalone Rust stdio MCP server (`laika-viewer-cli mcp`) and the execution engine behind Python `laika_mcp/`:

- **Compile-time schema synthesis and dual naming (`tools/list`, `tools/call`):** Maps `laika_viewer_engine::COMMANDS` (`114` commands) plus `command.run` into `115` MCP tool descriptors via `spec.json_schema()`, accepting both dotted `<area>.<thing>` (`solid.box`) and underscore `<area>_<thing>` (`solid_box`) tool names alongside `command.run` / `command_run`.
- **Silent notifications and two-tier errors (`handle_line`, `dispatch`):** Returns `None` for `notifications/*`, top-level JSON-RPC errors (`-32700`, `-32601`, `-32602`) for transport or URI faults, and `"isError": true` tool results when `run_by_id` or `run_command_line` rejects invalid domain inputs.
- **Live state resources (`resources/list`, `resources/read`):** Serves `laika://document/summary` (aliased at `scene://inspect` with `revision`, `object_count`, `objects`, `layers`, `selection`, `camera`, `cplane`, `snap`, `display`, and `bounds_mm`), `laika://ui/state`, and `scene://objects`.

## Prerequisites and owned files

Requires [Tutorial 8](tutorial-eight-commands.md). Owns **3 files** in `crates/mcp/`:

1. `crates/mcp/Cargo.toml`
2. `crates/mcp/src/lib.rs`
3. `crates/mcp/src/server.rs`

### Append-only checkpoint slice (`Stage 10`)

Append `"crates/mcp"` and `laika-viewer-mcp` to root `Cargo.toml`, and append `pub use laika_viewer_mcp as mcp;` to `src/lib.rs`:

```toml
# Append to [workspace].members in root Cargo.toml:
    "crates/mcp",

# Append to [workspace.dependencies]:
laika-viewer-mcp = { path = "crates/mcp" }

# Append to [dependencies] in root Cargo.toml:
laika-viewer-mcp.workspace = true
```

```rust
// Append to root src/lib.rs (not crates/*/src/lib.rs):
pub use laika_viewer_mcp as mcp;
```

## Core code walkthrough

Each code block below is a read-only excerpt that explains an idea. Type the full files in **Build**.

### Two-tier JSON-RPC framing, `<area>.<thing>` / `<area>_<thing>` routing, and live resources (`crates/mcp/src/server.rs:45:228`)

![3D parametric timber portal coordinates, lofted NURBS vault, and bore radius domain guard](../screenshots/tutorials/explain-10-mcp.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 45–228 of `crates/mcp/src/server.rs`. Type the full file in [Step 3 · `server.rs`](#step-3-cratesmcpsrcserverrs).

```rust
--8<-- "laika_viewer/crates/mcp/src/server.rs:45:228"
```

- **Handshake (`initialize`):** Returns `"protocolVersion": "2024-11-05"` with `tools` and `resources`; `notifications/*` returns `None`.
- **Tool dispatch (`tools/call`):** Routes `command.run` / `command_run` to `run_command_line` and normalizes `<area>_<thing>` (`name.replacen('_', ".", 1)`) onto `<area>.<thing>` in `run_by_id`. Passing `"hole_radius": 110` on a `190 × 190 mm` `solid.block_with_hole` violates `2 * r < 0.96 * min(dx, dy)`, leaving `self.doc` intact and returning `"isError": true` so the caller retries `"hole_radius": 36`.
- **Resources (`resources/read`):** `"laika://document/summary"` and `"scene://inspect"` serialize entities, layers, selection, world `bounds_mm`, and SI `OrbitCamera` state; `"scene://objects"` returns `self.doc.records`; unknown URIs return `-32602`.

### End-to-end MCP & Python `FastMCP` (`laika_mcp/`) workflow

Laika Viewer supports two interoperable stdio MCP workflows documented in `/laika_viewer_mcp`:

1. **Pure-Rust `laika-viewer-cli mcp [--open <file>]` (`serve --stdio`):** Runs `McpServer` directly inside a single static Rust binary ([Tutorial 11](tutorial-eleven-cli.md)), preloading an optional `.laika`, `.pb`, `.yaml`, or `.obj` scene and serving all `114` `<area>.<thing>` / `<area>_<thing>` commands, `command.run`, `laika://document/summary`, `laika://ui/state`, `scene://inspect`, and `scene://objects` with zero Python runtime.
2. **Client `.mcp.json` configuration (Claude Code, Antigravity, Desktop):** Register either `python3 -m laika_mcp.server` (full `127`-tool suite, running on Python 3.11+ stdlib or `pip install -e "./laika_mcp[fastmcp]"`) or `laika-viewer-cli mcp`:

```json
{
  "mcpServers": {
    "laika-viewer": {
      "command": "python3",
      "args": ["-m", "laika_mcp.server"],
      "env": {
        "PYTHONPATH": "/path/to/laika/laika_mcp/src"
      }
    }
  }
}
```

3. **Python `laika_mcp/` (`FastMCP` server & `laika_mcp.ViewerCliClient`):** Wraps a persistent `laika-viewer-cli mcp` subprocess in `laika_mcp.ViewerCliClient` and exposes **`127` typed tools** and **`7` resources**:
   - **`115` CAD & command tools:** All `114` engine commands synthesized with `inspect.Signature` parameters (`solid_box(...)`, `surface_loft(...)`, `transform_move(...)`, `view_arctic(...)`, `view_screenshot(...)`, `measure_volume()`, `file_save(...)`, ...) plus `command_run(...)`.
   - **`3` CLI, render & schema tools:** `cli_exec(...)`, `render_pb(...)`, and `engine_schema(...)`.
   - **`3` Stage presentation tools:** `stage_list_decks()`, `stage_inspect_deck(...)`, and `stage_verify_decks(...)`.
   - **`6` course, audit & skill tools:** `course_list_stages()`, `course_get_stage(...)`, `course_audit_architecture(...)`, `course_verify_stages()`, `course_render_tutorials(...)`, and `skills_list()`.
   - **`7` resources:** `laika://document/summary`, `laika://ui/state`, `laika://commands/schema`, `laika://stage/decks`, `laika://course/stages`, `scene://inspect`, and `scene://objects`.

Because `laika-viewer-engine`'s `save_canonical_laika` sorts `Mesh` `HashMap<u64, _>` protobuf entries deterministically, running an edit sequence via `laika-viewer-cli exec --cmd`, `laika-viewer-cli exec --op`, or Python `FastMCP` (`laika_mcp.ViewerCliClient`) produces **3-way byte-identical `.laika` and `.session` archives**, verified by `PYTHONPATH=laika_mcp/src python3 -m unittest discover -s laika_mcp/tests -v` (`/laika_viewer_mcp`).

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

`mcp_supports_dotted_and_underscore_tools_command_run_and_scene_resources` verifies `tools/list` (`solid.box` and `command.run`), `solid_box` execution, `command.run` phrase dispatch, `scene://inspect` bounds, and `-32602` error codes.

## Predict and try

Pipe an underscore `solid_box` call, an out-of-bounds `view.edl` call, and `scene://inspect` into `laika-viewer-cli mcp` ([Tutorial 11](tutorial-eleven-cli.md)):

```sh
printf '%s\n%s\n%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"solid_box","arguments":{"dx":100,"dy":200,"dz":300}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"view.edl","arguments":{"strength":9.0}}}' \
  '{"jsonrpc":"2.0","id":3,"method":"resources/read","params":{"uri":"scene://inspect"}}' \
  | cargo run -q -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- mcp
```

- **Reply `1`:** Returns `"isError": false` with `"volume_m3": 0.006` for `Box #1` (`100 × 200 × 300 mm`).
- **Reply `2`:** Returns `"isError": true` because `strength` must lie in `[0.0, 4.0]`, leaving `self.doc` unchanged.
- **Reply `3`:** Returns `"object_count": 1`, `"selection": [1]`, and `"bounds_mm"`.

## Question and answer

**How does building `tools/list` from `laika_viewer_engine::COMMANDS` prevent schema drift across Rust MCP and Python `FastMCP`?**

??? tip "Answer"
    `COMMANDS` is the single compile-time source of truth in `L5`, updating `Command:` completion, CLI `schema`, Rust `McpServer` `tools/list` and `tools/call`, and `laika_mcp/`'s live `inspect.Signature` tool synthesis together whenever parameter names or types change.

## Validation

Run `cargo clippy -p laika-viewer-mcp --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika-viewer-mcp`, `cargo check -p laika-viewer-mcp --target wasm32-unknown-unknown`, and (once `laika-viewer-cli` is built in [Tutorial 11](tutorial-eleven-cli.md)) `PYTHONPATH=../laika_mcp/src python3 -m unittest discover -s ../laika_mcp/tests -v`.
