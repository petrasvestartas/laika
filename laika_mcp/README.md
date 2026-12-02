# `laika-mcp` — FastMCP & Stdlib JSON-RPC 2.0 Server for Laika Viewer

`laika_mcp` exposes the pure-Rust Laika Viewer command engine (`laika-viewer-cli mcp`), headless rendering, Stage mathematical decks, and the 13-Stage cumulative viewer course as Model Context Protocol (`2024-11-05`) tools and resources.

- **Single Rust CAD engine:** All scene creation, NURBS surfacing, BRep cuts, Gumball/layer edits, exact SI measurements, and `.laika` / `.session` / `.pb` / `.obj` file operations run inside `laika-viewer-cli`, guaranteeing byte-for-byte parity across the interactive Command Dock, CLI `exec`, and Python MCP.
- **Zero-dependency stdlib + FastMCP:** Uses `fastmcp.FastMCP` or `mcp.server.fastmcp.FastMCP` when installed, and falls back automatically to `_BuiltinFastMCP` (pure Python stdlib JSON-RPC 2.0 over stdio) so `PYTHONPATH=laika_mcp/src python3 -m laika_mcp.server` works offline in bare system Python.

## Quick Start

### 1. Zero-Dependency Stdlib Mode

```bash
# Build the Rust CLI binary once
cargo build --manifest-path laika_viewer/Cargo.toml --target x86_64-unknown-linux-gnu -p laika-viewer-cli

# Launch the MCP JSON-RPC 2.0 stdio server with zero pip dependencies
PYTHONPATH=laika_mcp/src python3 -m laika_mcp.server
```

### 2. Optional `FastMCP` Installation

```bash
pip install -e "./laika_mcp[fastmcp]"
# or with upstream Anthropic MCP SDK:
pip install -e "./laika_mcp[mcp]"

laika-mcp
```

### 3. `.mcp.json` Configuration (Claude Code / Cursor / Antigravity)

Either point directly at the pure-Rust server (`laika-viewer-cli mcp`) or run `laika_mcp.server` for the full 4-family (`127`-tool) suite:

```json
{
  "mcpServers": {
    "laika-viewer": {
      "command": "python3",
      "args": ["-m", "laika_mcp.server"],
      "env": {
        "PYTHONPATH": "/home/petras/code/code_rust/laika/laika_mcp/src"
      }
    }
  }
}
```

## Python Client API (`ViewerCliClient`)

```python
from laika_mcp import ViewerCliClient
from laika_mcp import create_server

with ViewerCliClient() as client:
    # Direct client calls (accepts both `solid_box` and `solid.box`)
    box = client.execute("solid_box", dx=180.0, dy=240.0, dz=600.0)
    vol = client.execute("measure.volume")
    summary = client.read_resource("laika://document/summary")

    # In-process FastMCP / _BuiltinFastMCP server
    srv = create_server(client, force_builtin=True)
    srv.invoke_tool("view_arctic", {"enabled": True})
    srv.invoke_tool("view_screenshot", {"path": "out/column.png", "width": 1280, "height": 720})
```

`find_cli_binary()` checks `LAIKA_VIEWER_CLI` first, then scans `CARGO_TARGET_DIR` and `laika_viewer/target` across Linux, macOS, and Windows triples (`release` and `debug`), picking the newest binary by `st_mtime`.

## Tool Families (`127` Tools) & `7` Resources

1. **Family 1 — All `114` CAD Engine Commands + `command_run` (`115` tools):** Dynamically synthesized from `laika-viewer-cli mcp` (`tools/list`, with a complete static fallback catalog) with typed `inspect.Signature` parameters (`solid_box`, `solid_block_with_hole`, `curve_nurbs`, `surface_loft`, `element_box`, `transform_move`, `edit_alpha`, `clip_add`, `select_all`, `layer_create`, `view_arctic`, `view_screenshot`, `measure_volume`, `file_open`, `file_save`, `file_import`, `file_export_obj`, `doc_undo`, `command_run`, ...).
2. **Family 2 — Headless CLI, Render & Schema (`3` tools):** `cli_exec` (`--cmd` / `--op` batch runs), `render_pb` (`VIEWER_*` headless `.pb` → `.png`/`.ppm` renderer), and `engine_schema` (filterable by `<area>`).
3. **Family 3 — Stage Mathematical Presentations (`3` tools):** `stage_list_decks` (`14` decks), `stage_inspect_deck` (zero-PyYAML-required YAML reader), and `stage_verify_decks`.
4. **Family 4 — 13-Stage Course, Architecture Audit & Skills (`6` tools):** `course_list_stages` (`01-model` .. `13-web-stage-complete`), `course_get_stage`, `course_audit_architecture` (`<= 280`-line cap, `--8<--` single ownership, `L0..L6` DAG), `course_verify_stages`, `course_render_tutorials`, and `skills_list`.
5. **Resources (`7`):** `laika://document/summary`, `laika://ui/state`, `laika://commands/schema`, `laika://stage/decks`, `laika://course/stages`, `scene://inspect`, `scene://objects`.

## Running Tests

```bash
# Offline stdlib unittest (no pytest required)
PYTHONPATH=laika_mcp/src python3 -m unittest discover -s laika_mcp/tests -v

# Or via pytest
pytest laika_mcp/tests
```
