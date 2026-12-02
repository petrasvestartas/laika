# Laika Viewer agent rules

Laika Viewer is the open-source 3D CAD, presentation-stage, CLI, and MCP viewer for the Laika geometry kernel (`laika_rs`, `laika_cpp`, `laika_py`, `laika_proto`, `laika_data`), written in pure Rust following the Craft app guidelines.

## Architecture

- Rust only inside `laika_viewer/`. No JavaScript, TypeScript, Tauri, Electron or webview shells.
- Desktop app: native `egui`/`eframe` on `wgpu` (`apps/laika-viewer`). Web build: the exact same Rust compiled to WebAssembly (`laika_viewer` root `cdylib` via Trunk). Headless CLI & MCP server: `apps/laika-viewer-cli`.
- The workspace is strictly layered. Lower crates never depend on higher ones:
  - L0 `model` (`crates/model`) — units (SI metres / mm, Z up), IDs, errors, `ThemeTokens`
  - L1 `geometry` (`crates/geometry`), `mesh` (`crates/mesh`), `render` (`crates/render`)
  - L3 `doc` (`crates/doc`) — document, layers, selection, display modes, undo/redo
  - L4 `io` (`crates/io`) — bounded `.laika`, `laika_proto` `.pb`/`.pb.gz`/`.json`, Potree 2.0 octrees, `.ply`, `.obj`, `.xyz`, YAML scenes/decks
  - L5 `engine` (`crates/engine`) — dotted lowercase commands (`<area>.<thing>[.<variant>]`)
  - L6 `ui-egui` (`crates/ui-egui`), `stage` (`crates/stage`), `mcp` (`crates/mcp`)
  - apps: `laika-viewer` (`apps/laika-viewer`), `laika-viewer-cli` (`apps/laika-viewer-cli`), `laika_viewer` web target (`.`)
- Nothing below L6 may use `egui`, `eframe`, `winit` or `rfd`.
- Everything below the native apps must build cleanly for `wasm32-unknown-unknown`.

## Commands

- Every user-visible action is an engine command with a dotted, lowercase id (`<area>.<thing>[.<variant>]`), a label, a params doc and a JSON `run`.
- The UI, CLI, scripts and MCP all call the same commands by id.
- Programmatic calls never open dialogs.
- Only pure view state (panels, command draft, active tool/gizmo handle) lives in `UiState`.

## Never crash (highest priority)

- No `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!`, `unimplemented!` or `unsafe` in non-test code (`[workspace.lints]`).
- Errors are `Result` values. Unfinished features return a `"not supported yet"` error.
- Treat file, parameter and arithmetic inputs as hostile: bounds-check, check for finite numbers, cap sizes and loop counts (`MAX_ITERATIONS`).
- Every crash fix comes with a regression test.

## UI and design

- The UI is thin and data-driven. `UiState` is `serde` data so the CLI and MCP can read and drive it.
- Colours, radii and spacing come from `ThemeTokens`, never hard-coded values.
- Verify UI and rendering changes visually with offscreen `wgpu` snapshots and Chrome WebGPU screenshots.

## Numerics

- Same input gives deterministic CPU results across platforms.
- Store SI metres in camera/physical quantities; convert only at boundaries. Geometry coordinates are in millimetres, `Z` is up.
- Every constant traces to theory or a cited standard.

## Naming & Licensing

- User-facing text: `"Laika Viewer"` (PascalCase).
- Crates, binaries, files and ids are lowercase: `laika-viewer-*`, `.laika` files, `LAIKA_*` environment variables.
- Clean-room permissive code and assets only; every asset is recorded in `ATTRIBUTION.md`.
- Before committing: `cargo fmt`, `cargo clippy -- -D warnings`, `cargo xtest`, and `wasm32-unknown-unknown` check. Never commit `target/` or add AI co-authors.
