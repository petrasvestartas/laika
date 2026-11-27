# Tutorial 1 · Layered workspace, SI units, IDs and theme tokens

## Goal

Create the `L0` `laika-viewer-model` foundation crate (`error`, `units`, `id`, and `theme`) with strict panic-free workspace lints, SI/millimetre boundary types (`Z` is up), validated `<area>.<thing>` command IDs, and Wood-style `ThemeTokens`.

![Laika Viewer BRep box framed on the Z-up millimetre floor grid](../screenshots/tutorials/t01.png)

## How it works

Every crate in `laika_viewer` sits on a strict acyclic ladder (`L0` through `L6` plus `apps`). `L0` (`crates/model`) has zero dependencies on `laika_rs`, `wgpu`, `egui`, `eframe`, `winit`, or `rfd`: it defines recoverable `Result<T>` errors, converts SI `Metres` (`1 m = 1,000 mm`) at CAD boundaries while rejecting `NaN`/`Inf` and survey coordinates beyond `10^10 mm`, validates dotted lowercase `CommandId` strings, and centralizes every colour, stroke width, radius, and spacing token in `ThemeTokens`.

![L0-L6 acyclic crate stack, SI metres to CAD millimetres boundary guards, and dotted command IDs](../screenshots/tutorials/explain-01-model.png)

## Prerequisites and owned files

None — this first stage initializes the Cargo workspace and owns **7 files**:

1. `AGENTS.md`
2. `.cargo/config.toml`
3. `crates/model/Cargo.toml`
4. `crates/model/src/lib.rs`
5. `crates/model/src/error.rs`
6. `crates/model/src/units.rs`
7. `crates/model/src/id.rs` and `crates/model/src/theme.rs`

### Compilable checkpoint slice (`Stage 01`)

When typing from an empty `laika_viewer/` directory, start with `members = [".", "crates/model"]` in `Cargo.toml` and `pub use laika_viewer_model as model;` in `src/lib.rs` so `Stage 01` compiles standalone before higher crates exist:

```toml
[workspace]
resolver = "3"
members = [".", "crates/model"]

[workspace.lints.rust]
unsafe_code = "deny"

[workspace.lints.clippy]
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
todo = "deny"
unimplemented = "deny"
unreachable = "deny"
```

## Core code walkthrough

### SI metres vs CAD millimetres and hostile-float guards (`crates/model/src/units.rs:12:52`)

```rust
--8<-- "laika_viewer/crates/model/src/units.rs:12:52"
```

`ensure_finite` and `ensure_bounded_mm` reject `NaN`, `±Infinity`, and coordinates outside `±10^10 mm` (`10,000 km`) before any downstream squared-distance `(dx^2 + dy^2 + dz^2)` can overflow IEEE-754 `f64`.

### Dotted lowercase `<area>.<thing>[.<variant>]` validation (`crates/model/src/id.rs:30:66`)

```rust
--8<-- "laika_viewer/crates/model/src/id.rs:30:66"
```

`CommandId::parse` enforces two or three lowercase ASCII segments (`solid.box`, `view.display_mode`), guaranteeing that UI buttons, CLI `--cmd` scripts, and MCP JSON-RPC tools address one canonical command namespace.

## Build

### Step 1 · `.cargo/config.toml`

Type `.cargo/config.toml` to set `wasm32-unknown-unknown` as Trunk's default target (`4 GiB` max linear memory) and alias `cargo xtest` to the native host target.

```toml
--8<-- "laika_viewer/.cargo/config.toml"
```

### Step 2 · `crates/model/Cargo.toml`

Create `crates/model/Cargo.toml` inheriting `[workspace.lints]` and depending only on `serde`.

```toml
--8<-- "laika_viewer/crates/model/Cargo.toml"
```

### Step 3 · `crates/model/src/lib.rs`

Type `crates/model/src/lib.rs` to export `error`, `id`, `theme`, and `units` while allowing `unwrap` inside `#[cfg(test)]` unit tests only.

```rust
--8<-- "laika_viewer/crates/model/src/lib.rs"
```

### Step 4 · `crates/model/src/error.rs`

Type `crates/model/src/error.rs` to represent invalid parameters, non-finite numbers, iteration caps, IO failures, and unfinished features as `Result<T>` values.

```rust
--8<-- "laika_viewer/crates/model/src/error.rs"
```

### Step 5 · `crates/model/src/units.rs`

Type `crates/model/src/units.rs` to implement `Metres`, `Millimetres`, `VolumeM3`, and hostile-input bounds predicates.

```rust
--8<-- "laika_viewer/crates/model/src/units.rs"
```

### Step 6 · `crates/model/src/id.rs`

Type `crates/model/src/id.rs` for 1-based `EntityId` GPU pick slots, `LayerId`, and `CommandId`.

```rust
--8<-- "laika_viewer/crates/model/src/id.rs"
```

### Step 7 · `crates/model/src/theme.rs`

Type `crates/model/src/theme.rs` to define serializable `Rgba8` and `ThemeTokens::wood_light()` tokens shared by `ui-egui`, `render`, and technical sheet diagrams.

```rust
--8<-- "laika_viewer/crates/model/src/theme.rs"
```

## Run and observe

From `laika_viewer/`, check both targets and run the `L0` unit tests:

```sh
cargo clippy -p laika-viewer-model --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-model
cargo check -p laika-viewer-model --target wasm32-unknown-unknown
```

All unit tests (`unfinished_feature_uses_explicit_not_supported_message`, `si_metres_and_millimetres_round_trip_and_reject_hostile_floats`, `command_id_enforces_dotted_lowercase_grammar`, and `theme_tokens_provide_high_contrast_drafting_defaults`) pass with zero warnings.

## Predict and try

Predict what `EntityId::from_pick_slot(0)` returns versus `EntityId::from_pick_slot(1)` before inspecting `id.rs`. Because the GPU `Rg32Uint` pick framebuffer clears to `(0, 0)`, slot `0` must decode to `None` (empty background), whereas `EntityId(1)` maps to `Some(EntityId(1))`. Verify by adding `assert_eq!(EntityId::from_pick_slot(0), None);` to `id.rs` and re-running `cargo xtest -p laika-viewer-model`.

## Question and answer

**Why does `laika-viewer-model` store camera/physical distances in SI `Metres` while keeping CAD vertex coordinates in `Millimetres`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Check `MM_PER_METRE = 1_000.0` and `MM3_PER_M3 = 1.0e9` in `units.rs`. A `240 × 240 × 4,800 mm` architectural column has volume `276,480,000 mm^3`, which is unwieldy in engineering schedules compared to `0.27648 m^3`, whereas CAD users type cross-sections as integer millimetres (`240`).

    **The answer:** Storing physical camera distances and volumes in SI (`m`, `m^3`) keeps clip-plane ratios and engineering quantities scale-invariant, while converting millimetres only at the CAD input/geometry boundary preserves crisp integer dimensions (`Z` up) without scattering `0.001` factors through shaders and UI panels.

## Validation

Verified via `cargo clippy -p laika-viewer-model -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-model` (`4/4` passed), `cargo check -p laika-viewer-model --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 01`).
