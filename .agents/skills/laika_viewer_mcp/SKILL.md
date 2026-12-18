---
name: laika_viewer_mcp
description: Complete guide to configuring and calling Laika Viewer MCP servers (`laika-viewer-cli mcp` and Python `laika_mcp` FastMCP / stdlib JSON-RPC 2.0) from Claude Code, Antigravity, Cursor, and Python scripts - covering all 127 tools across 4 families and all 7 MCP resources.
argument-hint: [client or tool name]
---

# Laika Viewer MCP Guide (`laika-viewer-cli mcp` & `laika_mcp`)

Laika Viewer provides **two interoperable MCP (`2024-11-05`) stdio servers** backed by the exact same Rust CAD engine (`laika-viewer-engine`):

1. **`laika-viewer-cli mcp [--open <file>]`** (`crates/mcp` + `apps/laika-viewer-cli`): Single static Rust binary exposing all `114`+ engine commands (`solid.box`, `surface.loft`, `view.screenshot`, `measure.volume`, ...) plus `laika://document/summary` and `laika://ui/state`.
2. **`laika_mcp` (`python3 -m laika_mcp.server`)**: Python `FastMCP` server (with automatic zero-dependency `_BuiltinFastMCP` stdlib fallback) wrapping `laika-viewer-cli mcp` and adding typed batch CLI/render wrappers, Stage YAML deck inspection/verification, 13-stage course & architecture audit tools, and repository skill discovery (`127` tools + `7` resources).

## 1. Prerequisites

Ensure `laika-viewer-cli` is built once for your host target:

```bash
cargo build --manifest-path laika_viewer/Cargo.toml --target x86_64-unknown-linux-gnu -p laika-viewer-cli
```

`laika_mcp.find_cli_binary()` locates `laika-viewer-cli` automatically via:
1. `LAIKA_VIEWER_CLI` environment variable (if set),
2. `CARGO_TARGET_DIR/<triple>/{release,debug}/laika-viewer-cli`,
3. `<laika_root>/laika_viewer/target/<triple>/{release,debug}/laika-viewer-cli` (newest `st_mtime` across Linux, macOS, and Windows triples).

No Python `pip` packages are required (`python3 -m laika_mcp.server` runs on bare Python 3.11+ stdlib). To use upstream `FastMCP` explicitly, run `pip install -e "./laika_mcp[fastmcp]"`.

## 2. IDE & Agent Client Configuration

### Claude Code (`.mcp.json` at repo root or `claude mcp add`)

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

CLI one-liner for Claude Code:
```bash
claude mcp add laika-viewer -e PYTHONPATH="$PWD/laika_mcp/src" -- python3 -m laika_mcp.server
```

### Antigravity (`mcp_config.json`) & Cursor (`.cursor/mcp.json`)

Use the identical `mcpServers.laika-viewer` block above in `~/.gemini/antigravity/mcp_config.json` (Antigravity) or `.cursor/mcp.json` (Cursor). For a pure-Rust server with zero Python runtime, set `"command": "/path/to/laika-viewer-cli"` and `"args": ["mcp"]`.

## 3. Calling From Python Scripts (`ViewerCliClient` & `create_server`)

```python
from laika_mcp import ViewerCliClient
from laika_mcp import create_server

# Direct persistent stdio JSON-RPC 2.0 client
with ViewerCliClient(open_path="laika_viewer/assets/scenes/view_floor.pb") as client:
    client.execute("select_all")
    client.execute("transform_move", delta=[120.0, 40.0, -15.0])
    client.execute("edit_alpha", alpha=0.75)
    client.execute("view_arctic", enabled=True)
    vol = client.execute("measure_volume")
    client.execute("view_screenshot", path="target/floor_arctic.png", width=1280, height=720)
    client.execute("file_save", path="target/floor_edited.laika")
    doc_summary = client.read_resource("laika://document/summary")

# Offline Stage / Course / Architecture / Skills inspection (no GPU or subprocess needed)
srv = create_server(ViewerCliClient(auto_start=False), force_builtin=True)
decks = srv.invoke_tool("stage_list_decks", {})          # 14 Stage YAML decks
stages = srv.invoke_tool("course_list_stages", {})       # 13 cumulative viewer stages
audit = srv.invoke_tool("course_audit_architecture", {}) # <= 280-line & --8<-- check
skills = srv.invoke_tool("skills_list", {})              # .claude & .agents runbooks
```

## 4. All 4 Tool Families (`127` Tools)

### Family 1 — `114` CAD Engine Commands + `command_run` (`115` tools)
Registered with synthesized `inspect.Signature` parameters as `<area>_<thing>` (and `<area>.<thing>` aliases):
- **Modeling:** `solid_box`, `solid_block_with_hole`, `solid_cylinder`, `solid_sphere`, `solid_cone`, `solid_torus`, `solid_cut_plane`, `solid_pyramid`, `solid_quad_sphere`, `solid_capsule`, `curve_point`, `curve_line`, `curve_arrow`, `curve_arc`, `curve_polyline`, `curve_nurbs`, `curve_circle`, `curve_ellipse`, `surface_extrude`, `surface_revolve`, `surface_loft`, `surface_sweep1`, `surface_sweep2`, `surface_network`, `surface_four_points`, `element_box`, `text_add`.
- **Editing, Layers & Selection:** `transform_move`, `transform_copy`, `transform_rotate`, `transform_scale`, `transform_orient3`, `transform_delete`, `edit_explode`, `edit_trim`, `edit_extend`, `edit_split`, `edit_project`, `edit_color`, `edit_alpha`, `clip_add`, `clip_toggle`, `select_all`, `select_by_id`, `select_by_name`, `layer_create`, `layer_create_sublayer`, `layer_set_color`, `doc_undo`, `doc_redo`.
- **View, Render, Measure & I/O:** `view_fit`, `view_standard`, `view_display_mode` (`shaded_edges`, `shaded`, `wireframe`, `arctic`, `xray`, `realistic`), `view_arctic`, `view_section_plane`, `view_screenshot` (`.png` & `.ppm`), `measure_distance`, `measure_length`, `measure_area`, `measure_volume`, `measure_bounding_box`, `file_open`, `file_import`, `file_save`, `file_export_obj`, `command_run`.

### Family 2 — Headless CLI, Render & Schema (`3` tools)
- `cli_exec(cmds, ops, open_path, save_path, export_obj_path, render_path, width, height)` — batch `laika-viewer-cli exec` runner.
- `render_pb(pb_path, out_path, width, height, view, arctic, outlines, opacity, no_grid, perspective, lit, edl, ground_shadow, target_mm)` — studio `.pb` → `.png`/`.ppm` renderer.
- `engine_schema(area=None)` — inspect JSON Schemas for all commands or one `<area>` (`"solid"`, `"surface"`, `"view"`, ...).

### Family 3 — Stage Mathematical Presentations (`3` tools)
- `stage_list_decks()` — list all `14` decks in `laika_viewer/examples/stage/` with chapter, slide, and step counts.
- `stage_inspect_deck(deck, chapter=None)` — inspect chapter nets, points, `$hole` blocks, slides, and `say` sentences (zero-PyYAML fallback built in).
- `stage_verify_decks(test_filter="decks_rest_cleanly_at_every_step", offline_only=False)` — run static YAML + Rust 60 fps / zero-overlap verification.

### Family 4 — 13-Stage Course, Architecture Audit & Skills (`6` tools)
- `course_list_stages()` — list all `13` stages (`01-model` .. `13-web-stage-complete`), `L0..L6` layers, crates, and owned files.
- `course_get_stage(stage)` — inspect one stage's goal, `### Step` files, line counts, and verification commands.
- `course_audit_architecture(max_file_lines=280)` — verify `<= 280` lines, `1 Step = 1 File` `--8<--` parity, and `L0..L6` crate boundaries.
- `course_verify_stages()` — run `laika-viewer-cli verify-stages` across all 13 isolated workspaces.
- `course_render_tutorials(out_dir="target/tutorials")` — render all 26 tutorial figures.
- `skills_list()` — list all `.claude/skills` / `.agents/skills` runbooks and mirror status.

## 5. All `7` MCP Resources

| Resource URI | Contents |
| --- | --- |
| `laika://document/summary` | Revision, `object_count`, `objects`, `layers`, `selection`, and `camera` |
| `laika://ui/state` | Serializable `UiState` (panel visibility, active tool, Stage state) |
| `laika://commands/schema` | Complete `engine_schema()` JSON catalog |
| `laika://stage/decks` | Complete `14`-deck Stage presentation catalog |
| `laika://course/stages` | Complete `13`-stage cumulative viewer course catalog |
| `scene://inspect` | Scene inspection alias of `laika://document/summary` |
| `scene://objects` | Array of active `EntityRecord` objects in the current document |

## 6. Verification

```bash
PYTHONPATH=laika_mcp/src python3 -m unittest discover -s laika_mcp/tests -v
```
