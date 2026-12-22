---
name: laika_viewer
description: Complete user & developer guide to Laika Viewer - End-User Rust Viewer API (laika_viewer::prelude::*, Viewer::open/add_*/set_arctic/pick_*/save_png), native Desktop app, Headless CLI (render, render-pb, inspect, convert, exec, mcp), WebAssembly JS API, all 19 command namespaces (118 CAD commands), and file formats. Use when embedding, running, scripting, or querying Laika Viewer.
argument-hint: [topic or command]
---

# Laika Viewer Reference (`laika_viewer/`)

Pure-Rust 3D CAD, Stage presentation, headless CLI, and MCP workbench for the Laika geometry kernel (`laika_rs`, `laika_cpp`, `laika_py`, `laika_proto`), built on `wgpu` 29 and `egui`/`eframe` 0.34.

- **Geometry units:** Boundary CAD coordinates are in **millimetres (`mm`, `Z` up)**; internal camera frusta and physical quantities run in **SI metres (`m`)** with Infinite Reverse-Z (`Depth32Float`, `Clear(0.0)`, `GreaterEqual`) and `f64` camera-anchor rebasing.
- **One command engine:** Desktop UI buttons, Command Dock phrases, headless CLI `exec`, WebAssembly JS calls, and MCP `tools/call` all invoke the exact same `laika-viewer-engine` commands (`<area>.<thing>`).

## 1. End-User Rust `Viewer` API (`laika_viewer::prelude::*`)

Embed headless CAD modeling, GPU picking, Arctic rendering, and archive I/O directly in Rust without touching raw `wgpu` bind groups or `egui`:

```rust
use laika_viewer::prelude::*;

fn build_and_render() -> Result<()> {
    let mut viewer = Viewer::open("assets/scenes/view_floor.pb")?;

    // Construct analytical BRep, NURBS, mesh, curve, or jointed Element geometry (mm, Z up)
    let col = viewer.add_box([0.0, 0.0, 0.0], 180.0, 240.0, 600.0)?;
    let _beam = viewer.add_element_box([0.0, 0.0, 600.0], 1_200.0, 140.0, 220.0)?;
    let _arch = viewer.add_arc([0.0, 0.0, 820.0], [600.0, 0.0, 1_120.0], [1_200.0, 0.0, 820.0])?;

    // Run any dotted command or Command Dock phrase programmatically
    viewer.run("layer.create Timber")?;
    viewer.run_id("edit.color", serde_json::json!({ "ids": [col.0], "color": "#d4b288" }))?;

    // Configure studio shading, Arctic GTAO + ground contact shadows, and framing
    viewer.set_arctic(true);
    viewer.fit_view()?;

    // Offscreen 19x19 Rg32Uint GPU picking & lossless PNG / PPM snapshot readback
    if let Some(hit) = viewer.pick_entity(640, 360, 1_280, 720)? {
        viewer.select(hit);
    }
    viewer.save_png("target/column.png", 1_280, 720)?;
    viewer.save_laika("target/column.laika")?;
    Ok(())
}
```

Key `Viewer` methods:
- **Lifecycle & I/O:** `Viewer::new()`, `Viewer::open(path)`, `import(path)`, `save_laika(path)`, `export_obj(path)`.
- **Geometry builders:** `add_point`, `add_line`, `add_arrow`, `add_polyline`, `add_arc`, `add_circle`, `add_nurbs_curve`, `add_nurbs_surface`, `add_mesh`, `add_brep`, `add_box`, `add_cylinder`, `add_sphere`, `add_torus`, `add_element_box`, `add_point_cloud`, `add_text`.
- **Shading & camera:** `set_arctic(bool)`, `set_display_style(DisplayStyle)`, `set_standard_view(StandardView)`, `set_orthographic(bool)`, `set_opacity(f32)`, `fit_view()`.
- **Picking & snapshots:** `pick_entity(x, y, w, h)`, `pick_window(x, y, w, h, filter)`, `render_rgba8(w, h)`, `save_png(path, w, h)`, `save_ppm(path, w, h)`.
- **Commands & state:** `run(line)`, `run_id(id, json_args)`, `document()`, `document_mut()`.

## 2. Native Desktop App (`apps/laika-viewer`)

```bash
cd laika_viewer
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- [optional_scene.laika|.pb|.yaml]
```

Viewport & workbench controls:
- **Left click / `Shift` + Left click:** Select entity / toggle multi-selection (`object`, `edge`, `face`, `controls` modes; `Select Lasso` for polygon lasso).
- **Left drag on 13-handle Gumball:** Axis move, planar slide, arc rotate, or axis scale (click numeric badge for exact millimetre entry; single atomic undo step).
- **Right drag (or `Alt` + Left drag):** Z-up turntable orbit. **Middle drag (or `Shift` + Right drag):** Screen-plane pan. **Wheel:** Cursor-pinned zoom.
- **Shortcuts:** `F` fit bounds, `H` hide selection, `S` show hidden, `Delete` delete selection, `Ctrl+Z` / `Ctrl+Y` 64-step lossless protobuf undo/redo.

## 3. Headless CLI (`apps/laika-viewer-cli`)

Build once with `cargo build --manifest-path laika_viewer/Cargo.toml --target x86_64-unknown-linux-gnu -p laika-viewer-cli`:

| Subcommand | Example / Purpose |
| --- | --- |
| `exec` | `laika-viewer-cli exec [in.pb] [--open <file>] [--cmd "Select All"] [--op '{"op":"view.arctic","enabled":true}'] [--save out.laika] [--export-obj out.obj] [--render out.png] [--width 1280] [--height 720]` |
| `render` / `render-pb` | `VIEWER_ARCTIC=1 VIEWER_W=1920 VIEWER_H=1280 laika-viewer-cli render-pb out.png in.pb` (supports `.png` & `.ppm`; `VIEWER_VIEW`, `VIEWER_OPACITY`, `VIEWER_EDL`, `VIEWER_NO_GRID`, `VIEWER_PERSP`, `VIEWER_OUTLINES`, `VIEWER_LIT`, `VIEWER_GROUND`, `VIEWER_TARGET`) |
| `inspect` | Inspect scene object counts, layer hierarchy, world AABB extents (mm & m), and entity kinds |
| `convert` | Convert between `.pb` / `.pb.gz`, `.json`, `.laika` / `.session`, `.obj`, `.ply`, and `.xyz` |
| `mcp` / `serve` | `laika-viewer-cli mcp [--open <file>]` (or `serve --stdio [--open <file>]`) — newline-delimited JSON-RPC 2.0 MCP server |
| `schema` | Emit pretty JSON Schema descriptors for all `118`+ engine commands |
| `render-tutorials` | Headlessly render all 26 Wood-style tutorial figures into `target/tutorials` |
| `verify-stages` | Materialize and verify all 13 cumulative tutorial stages (`clippy`, `test`, `wasm32`, Stage 13 `trunk build`) |

## 4. WebAssembly Browser App & JS API (`laika_viewer`)

```bash
cd laika_viewer && trunk serve   # Serves WebGPU bundle at http://127.0.0.1:8770/
```

URL parameters & hash fragments:
- `?scene=scenes/view_floor.yaml` — load named scene manifest (`?data=off` disables remote R2 base).
- `?stage=force-density&chapter=2&step=3&theme=dark` — open a Stage mathematical deck directly.
- `?live=<manifest_url>&poll=1000` — live conditional `If-None-Match` hot-swap polling without resetting camera.
- `?chrome=0` — minimal frameless embed mode (hides toolbar, panels, dock, and Gumball).
- `#session=<base64_or_gzip_base64>` — zero-server inline `laika_proto::Session` payload in the URL hash.

Exported `#[wasm_bindgen]` JS functions (`src/web_app.rs`):
- `execute_command_json(line: &str) -> String` — execute any Command Dock line or `<area>.<thing> {...}` JSON command and trigger repaint (`{"ok":true,"message":...,"objects":...,"revision":...}`).
- `ui_state_json() -> String` — read full serialized `UiState` JSON.
- `reload_scene(url: Option<String>)` — hot-swap scene geometry while preserving camera and display settings (also triggered via `window.postMessage`).

## 5. All 19 Engine Command Namespaces (`118` CAD Commands + `command.run`)

Every command accepts shorthand tokens (`solid.box 0,0,0 180 240 600`), Rhino-style phrases (`Block With Hole`, `View Isometric`), or JSON (`solid.box {"dx":180,"dy":240,"dz":600}`):

| Namespace | Count | Commands |
| --- | ---: | --- |
| `solid.*` | 14 | `box`, `cylinder`, `sphere`, `cone`, `torus`, `block_with_hole`, `cut_plane`, `pyramid`, `tetrahedron`, `octahedron`, `dodecahedron`, `icosahedron`, `quad_sphere`, `capsule` |
| `curve.*` | 10 | `point`, `line`, `arrow`, `arc`, `polyline`, `nurbs`, `close`, `circle`, `ellipse`, `parabola` |
| `surface.*` | 8 | `extrude`, `wave`, `revolve`, `loft`, `sweep1`, `sweep2`, `network`, `four_points` |
| `element.*` | 3 | `box`, `attributes`, `interactions` (`Element Features`: joint/cut/drill outlines, off by default) |
| `text.*` | 1 | `add` (3D prose or OpenType `MATH` `$TeX$` label) |
| `transform.*` | 6 | `move`, `copy`, `rotate`, `scale`, `orient3`, `delete` |
| `gumball.*` | 3 | `align` (`world\|object\|cplane`), `pivot`, `reset` |
| `array.*` | 4 | `create` (grid, translations or transforms), `convert` (identical copies → one instance array), `explode`, `copy` (get/set one copy's transform, colour, visibility) |
| `edit.*` | 8 | `arrowhead`, `explode`, `trim`, `extend`, `split`, `project`, `color`, `alpha` |
| `clip.*` | 4 | `add` (`<= 6` planes), `flip`, `toggle` (solid section caps), `clear` |
| `group.*` | 1 | `add` (`Session.tree` hierarchy group) |
| `graph.*` | 1 | `add_edge` (`Session.graph` connectivity edge) |
| `select.*` | 11 | `all`, `by_id`, `by_name`, `small`, `lock`, `unlock`, `clear`, `mode`, `lasso`, `hide`, `show` |
| `snap.*` | 2 | `mode` (`end\|mid\|center\|vertex\|near\|perp`), `grid` |
| `layer.*` | 10 | `panel`, `create`, `create_sublayer`, `rename`, `delete`, `duplicate`, `set_visible`, `set_locked`, `set_color`, `set_current` |
| `view.*` | 18 | `fit`, `standard`, `projection`, `display_mode` (`default` soft shading, `flat` no shading, `shaded`, `wireframe`, `arctic`, `xray`, `realistic`), `arctic`, `shadows`, `outline`, `lighting`, `backfaces`, `edges`, `names`, `point_size`, `edl`, `opacity`, `grid`, `section_plane`, `cplane`, `screenshot` |
| `measure.*` | 6 | `distance`, `length`, `area` (8x8 Gauss-Legendre NURBS quadrature), `volume`, `bounding_box`, `length_bbox` |
| `file.*` | 4 | `save`, `open`, `import`, `export_obj` |
| `doc.*` | 4 | `undo`, `redo`, `clear`, `demo_scene` |
| `command.*` | 1 | `run` (execute any command-line string via JSON/MCP) |

## 6. Supported File Formats & Hostile-Input Limits

All parsers enforce `MAX_FILE_BYTES = 128 MiB`, `MAX_SCENE_OBJECTS = 500,000`, `MAX_COORD_MM = 1.0e10 mm`, and finite-float validation:
- **`.laika` / `.session`:** Full project JSON archive (`camera`, `cplane`, `snap`, `gizmo`, `display`, `layers`, `records`, and hex-encoded `laika_proto::Session`).
- **`.pb` / `.pb.gz` / `.json`:** Native `laika_proto::Session` binary protobuf, gzip-compressed protobuf (zip-bomb-capped), and canonical sorted JSON.
- **`.obj`:** Wavefront triangle/polygon mesh import & export.
- **`.ply` / `.xyz` / Potree 2.0:** Binary/ASCII PLY clouds, XYZRGB text clouds, and Potree 2.0 octree directories (`metadata.json` + `hierarchy.bin` + `octree.bin`).
- **`.yaml`:** Multi-file scene manifests (`items:` with `at` / `xform` / `point_size`) and Stage mathematical presentation decks (`examples/stage/*/index.yaml`).
- **`.png` / `.ppm`:** Headless and viewport Reverse-Z offscreen renders.

See `/laika_viewer_stages` for the 13-stage crate architecture, `/laika_viewer_extend` to add commands/formats/passes, and `/laika_viewer_mcp` for MCP integration.
