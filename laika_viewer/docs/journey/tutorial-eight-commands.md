# Tutorial 8 · Dotted lowercase engine commands and dual shorthand/JSON parser

## Goal

Create the `L5` `laika-viewer-engine` crate (`spec`, `commands_create`, `commands_edit`, `registry`, and `parse`) registering `33` dotted lowercase `<area>.<thing>` commands with JSON Schema introspection and a dual shorthand/JSON parser.

![Showcase CAD scene built entirely through laika-viewer-engine dotted commands with Gumball overlay](../screenshots/tutorials/t08.png)

## How it works

Following `AGENTS.md`, every user-visible action—creating BRep solids (`solid.box`, `solid.torus`), NURBS curves and surfaces (`curve.circle`, `surface.extrude`), `Element` joinery (`element.box`), rigid transforms (`transform.move`, `transform.rotate`, `transform.scale`), selection, layers, camera/display presets (`view.display_mode`, `view.section_plane`), SI mass-property queries (`measure.volume`), and history (`doc.undo`)—is a `CommandSpec` in `COMMANDS`. Programmatic calls never open modal dialogs, `run_by_id` automatically snapshots `UndoStack` whenever `spec.mutates_doc` is `true`, and `run_command_line` accepts both JSON (`solid.box {"dx":120,"dy":240,"dz":600}`) and interactive CAD shorthand (`solid.box 0,0,0 120 240 600`).

![Self-describing dotted command registry, CAD shorthand + JSON parser, and solid/NURBS/measurement verbs](../screenshots/tutorials/explain-08-commands.png)

## Prerequisites and owned files

Requires [Tutorial 6](tutorial-six-document.md) and [Tutorial 7](tutorial-seven-formats.md). Owns **7 files** in `crates/engine/`:

1. `crates/engine/Cargo.toml`
2. `crates/engine/src/lib.rs`
3. `crates/engine/src/spec.rs`
4. `crates/engine/src/commands_create.rs`
5. `crates/engine/src/commands_edit.rs`
6. `crates/engine/src/registry.rs`
7. `crates/engine/src/parse.rs`

### Compilable checkpoint slice (`Stage 08`)

Append `"crates/engine"` to `[workspace].members` in `Cargo.toml` and `pub use laika_viewer_engine as engine;` to `src/lib.rs`.

## Core code walkthrough

### Dual JSON and `CPlane`-aware CAD shorthand parser (`crates/engine/src/parse.rs:12:60`)

```rust
--8<-- "laika_viewer/crates/engine/src/parse.rs:12:60"
```

When the argument tail starts with `{`, `run_command_line` parses `serde_json::Value` directly; otherwise it walks `spec.params` in order, skipping optional `vec3` origin parameters when the user supplies scalar dimensions (`solid.box 120 240 600`) and resolving coordinate tokens (`w`, `@`, polar `r<deg`) through `doc.cplane`.

## Build

### Step 1 · `crates/engine/Cargo.toml`, `src/lib.rs`, and `src/spec.rs`

Create the crate manifest, exports, and `CommandSpec::json_schema()` generator:

```toml
--8<-- "laika_viewer/crates/engine/Cargo.toml"
```

```rust
--8<-- "laika_viewer/crates/engine/src/lib.rs"
```

```rust
--8<-- "laika_viewer/crates/engine/src/spec.rs"
```

### Step 2 · `crates/engine/src/commands_create.rs`

Type `crates/engine/src/commands_create.rs` implementing `solid.*`, `curve.*`, `surface.extrude`, `element.box`, and `doc.demo_scene`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_create.rs"
```

### Step 3 · `crates/engine/src/commands_edit.rs`

Type `crates/engine/src/commands_edit.rs` implementing `transform.*`, `select.*`, `layer.*`, `view.*`, `measure.*`, and `doc.{undo,redo,clear}`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_edit.rs"
```

### Step 4 · `crates/engine/src/registry.rs` and `src/parse.rs`

Type `registry.rs` (`COMMANDS` table, `matching_commands`, `run_by_id`) and `parse.rs` (`run_command_line`):

```rust
--8<-- "laika_viewer/crates/engine/src/registry.rs"
```

```rust
--8<-- "laika_viewer/crates/engine/src/parse.rs"
```

## Run and observe

Run the command-grammar and volume/undo unit tests:

```sh
cargo clippy -p laika-viewer-engine --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-engine
cargo check -p laika-viewer-engine --target wasm32-unknown-unknown
```

`every_registered_command_obeys_dotted_lowercase_convention` and `shorthand_and_json_invocations_produce_identical_box_and_undo_cleanly` verify all `33` command IDs and exact SI volume (`0.12 × 0.24 × 0.60 = 0.01728 m^3`).

## Predict and try

Predict whether `view.fit` pushes an undo snapshot onto `doc.undo_stack`. In `registry.rs`, `view.fit` sets `mutates_doc: false`, so framing the camera never pollutes the geometry undo history—pressing `Ctrl+Z` (`doc.undo`) immediately undoes the last *geometric* or *layer* edit.

## Question and answer

**Why does `AGENTS.md` forbid opening file pickers or modal dialogs inside engine commands?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace what happens when `laika-viewer-cli exec --cmd "solid.box 120 240 600"` or an autonomous MCP agent invokes `run_by_id` on a headless Linux CI container with no display server.

    **The answer:** Engine commands are called identically by the `egui` workbench, batch CLI scripts, headless tests, and MCP JSON-RPC clients. Keeping every engine command a pure `(Document, JSON) -> Result<CommandOutput>` transition guarantees deterministic, non-blocking execution everywhere.

## Validation

Verified via `cargo clippy -p laika-viewer-engine -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-engine` (`2/2` passed), `cargo check -p laika-viewer-engine --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 08`).
