---
name: laika_viewer_extend
description: Step-by-step playbook to add or remove a feature cleanly in Laika Viewer - Engine command (CommandSpec), File format (FormatDriver / crates/io), GPU render pass (FrameComposer + shared common.wgsl), egui UI panel/tool, or Stage YAML macro - while preserving <= 280-line files, L0..L6 boundaries, and 1 Step = 1 File tutorial parity.
argument-hint: <command | format | pass | ui | stage-macro>
---

# Extending or Trimming Laika Viewer (`laika_viewer/`)

Before adding or removing any file in `laika_viewer/`, keep four workspace laws in mind (`AGENTS.md` + `audit.rs`):
1. **No panics or `unsafe`:** Return `laika_viewer_model::Result<T>` (`Error::invalid`, `Error::out_of_bounds`, `Error::not_supported`, ...). Never write `.unwrap()`, `.expect()`, `panic!`, `todo!`, or `unsafe` in non-test code.
2. **`<= 280` lines per file:** If an existing file is near `280` lines, put the new logic in a focused sibling module (`commands_<topic>.rs`, `<format>.rs`, `<pass>_pass.rs`) rather than overflowing `280` lines.
3. **`1 Step = 1 File` `--8<--` ownership:** Whenever you **create** a new `.rs`/`.wgsl`/`.toml` file, add one `### Step` heading + `--8<-- "laika_viewer/<path>"` in the owning tutorial (`docs/journey/tutorial-*.md`). Whenever you **delete** a file, delete its `### Step` block from that tutorial.
4. **WebAssembly parity:** Everything outside `apps/*` (and `#[cfg(not(target_arch = "wasm32"))]` fs helpers) must compile cleanly for `wasm32-unknown-unknown`.

---

## Playbook 1: Add or Remove an Engine Command (`L5` `crates/engine`)

Every user action in UI buttons, Command Dock, CLI `exec`, and MCP `tools/call` is a `CommandSpec` with a dotted lowercase ID `<area>.<thing>[.<variant>]`.

1. **Define parameters & handler** in `crates/engine/src/commands_<area>.rs`:
   ```rust
   pub const P_CHAMFER: &[ParamSpec] = &[
       ParamSpec::req("distance", "f64", "Chamfer setback distance (mm)"),
   ];

   pub fn cmd_solid_chamfer(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
       let d = pos_f64(args, "distance")?;
       // Validate finite/bounded inputs, mutate `doc`, return `CommandOutput`
       Ok(CommandOutput {
           command_id: "solid.chamfer".to_owned(),
           message: format!("Chamfered selection ({d} mm)"),
           created: Vec::new(),
           data: serde_json::json!({ "distance_mm": d }),
       })
   }
   ```
   - Set `mutates_doc: true` on `CommandSpec` if the command mutates geometry/layers so `run_by_id` wraps it in `doc.run_atomic(...)` (single undo snapshot!).
2. **Register in `crates/engine/src/registry.rs`:**
   - Add one row in `COMMANDS` (`"solid.chamfer" | "Solid Chamfer" | "..." | cs::P_CHAMFER => true, cs::cmd_solid_chamfer;`).
   - Update any exact command-count assertion in `crates/engine/src/lib.rs` and `registry.rs` (and `laika_mcp/src/laika_mcp/catalog.py` static fallback).
3. **Optional Command Dock phrase alias:** Add `("Chamfer", "solid.chamfer", "")` in `crates/engine/src/aliases.rs` (longer multi-word phrases before shorter prefixes).
4. **Test:** Add a unit test in `crates/engine/src/tests_modeling.rs` or `tests_edit_query.rs` exercising both `run_command_line` shorthand and JSON `run_by_id`. No changes are needed in `crates/mcp` or `laika_mcp` live discovery — both expose `COMMANDS` automatically!
- **To remove a command:** Delete its row in `COMMANDS`, remove its `PHRASE_ALIASES` entry, and delete dead handler/`ParamSpec` code.

---

## Playbook 2: Add or Remove a File Format (`L4` `crates/io`)

1. **Implement bounded reader/writer** in `crates/io/src/<format>.rs` (implementing `FormatDriver` / byte-slice decode & encode):
   - Call `validate_bytes_len(bytes.len(), label)?` (`<= 128 MiB`) and `ensure_bounded_mm` / `validate_session` (`<= 500,000` objects) before allocating buffers.
   - Keep core parsing on `&[u8]` / `&str` (no `std::fs`) so browser drag-and-drop and `file.import` inline base64/UTF-8 work identically on `wasm32`.
2. **Wire into `crates/io/src/manifest.rs` & `lib.rs`:**
   - Match the file extension in `import_into_document_bytes` / `open_document_bytes` (and `load_manifest_with` if referenceable from `.yaml` scene manifests).
3. **Expose in `L5` `crates/engine/src/commands_file.rs`:**
   - Update `P_FILE_IO` description and `inline_bytes` (if binary base64) or add `file.export_<fmt>` if exporting.
4. **Tutorial & test:** Add a round-trip + hostile-input test in `crates/io/src/<format>.rs`, and register any new file in `docs/journey/tutorial-seven-formats.md`.

---

## Playbook 3: Add or Remove a GPU Render Pass (`L1` `crates/render`)

1. **Write WGSL shader** in `crates/render/src/shaders/<pass>.wgsl` (reusing shared frame/camera bindings from `common.wgsl` / `FrameUniform`):
   - **Reverse-Z contract:** Depth texture is `Depth32Float`, cleared to `0.0`, tested with `CompareFunction::GreaterEqual`.
   - **Precision contract:** Subtract `AnchorRebase` (`f64` camera anchor) on CPU before uploading `f32` positions; pass vectors field-by-field in WGSL helpers to avoid mobile driver struct-alignment bugs.
2. **Embed & validate in `crates/render/src/shaders.rs`:**
   - Export `pub const <PASS>_WGSL: &str = include_str!("shaders/<pass>.wgsl");` and add it to the `naga` parse + validator test in `shaders.rs`.
3. **Create pipeline & compose in `crates/render/src/<pass>_pass.rs` (`FrameComposer` / `snapshot.rs` & `ui-egui/src/viewport.rs`):**
   - Gate optional heavy passes behind a Cargo `[features]` flag (e.g. `arctic`, `potree`, `nurbs-gpu`) and a `RenderOptions` field mapped from `doc.display.to_render_options()`.
4. **Tutorial & visual check:** Register new files in `docs/journey/tutorial-four-render.md` (or `tutorial-five-picking.md`), run `cargo test -p laika-viewer-render --target x86_64-unknown-linux-gnu`, and inspect a headless PNG via `laika-viewer-cli exec --render`.

---

## Playbook 4: Add or Remove a UI Panel or Interactive Tool (`L6` `crates/ui-egui`)

1. **Pure view state in `UiState` (`crates/ui-egui/src/state.rs`):**
   - Add serializable `#[serde(default)]` fields (e.g. `pub show_my_panel: bool`) to `UiState` so `laika://ui/state` and `ui_state_json()` can inspect it. Never put CAD geometry or undoable document state in `UiState`.
2. **Style exclusively with `ThemeTokens` (`crates/model/src/theme.rs`):**
   - Read colors, hairline borders, and radii from `doc.theme` (`ThemeTokens`), never hardcoded RGB literals.
3. **Mutate via engine commands:**
   - Panel buttons and tool completions call `app.execute_line("<area>.<thing> ...")` or `laika_viewer_engine::run_by_id(&mut app.doc, ...)` so UI, CLI, and MCP stay 100% identical.
4. **Register module** in `crates/ui-egui/src/lib.rs`, wire into `workbench.rs`, and add the `--8<--` step in `docs/journey/tutorial-nine-ui.md`.

---

## Playbook 5: Add a Stage YAML Macro (`L6` `crates/stage`)

1. Prefer chapter-local `blocks:` with `$hole` substitution in YAML first. Only add a Rust Stage macro when the same multi-action pattern repeats across at least 3 decks.
2. Add the expansion helper in `crates/stage/src/deck_macros.rs` and wire its YAML key in `crates/stage/src/deck_step.rs` (expanding into existing `Action` primitives).
3. Add a unit test in `crates/stage/src/tests.rs` and document the key in `laika_viewer/examples/stage/README.md`.

---

## Pre-Finish Checklist

```bash
PYTHONPATH=laika_mcp/src python3 -c "from laika_mcp.catalog import audit_viewer_architecture; a = audit_viewer_architecture(); assert a['ok'], a['violations']"
cd laika_viewer
cargo clippy --workspace --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest
cargo check --workspace --target wasm32-unknown-unknown
```
