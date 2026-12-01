# Tutorial 1 · Layered workspace, SI units, IDs and theme tokens

## Goal

Create the `L0` `laika-viewer-model` foundation crate (`error`, `units`, `id`, and `theme`) with strict panic-free workspace lints, SI/millimetre boundary types (`Z` is up), validated `<area>.<thing>` command IDs, and Wood-style `ThemeTokens`.

![SI/millimetre calibrated BRep triad — timber box, perforated steel block-with-hole, and exact NURBS sphere on the Z-up floor grid](../screenshots/tutorials/t01.png)

> **Preview note:** The render above previews this stage's SI/millimetre primitives inside the finished viewer; you generate your first headless GPU PNG in [Tutorial 5](tutorial-five-picking.md) and open the live interactive 3D window in [Tutorial 9](tutorial-nine-ui.md).

## How it works

Every crate in `laika_viewer` sits on a strict acyclic Craft ladder (`L0` through `L6` plus `apps`). `L0` (`crates/model`) has zero dependencies on `laika_rs`, `wgpu`, `egui`, `eframe`, `winit`, or `rfd`: it defines recoverable `Result<T>` errors, converts SI `Metres` (`1 m = 1,000 mm`, `1 m^3 = 10^9 mm^3`) at CAD boundaries while rejecting `NaN`/`Inf` and survey coordinates beyond `10^10 mm` (`10,000 km`), validates dotted lowercase `CommandId` strings, and centralizes every colour, stroke width, radius, and spacing token in `ThemeTokens`.

![L0-L6 acyclic crate stack, SI metres to CAD millimetres boundary guards, and dotted command IDs](../screenshots/tutorials/explain-01-model.png)

## Prerequisites and owned files

None — this first stage bootstraps an empty `laika_viewer/` workspace and owns **7 files** (every file `<= 140` lines):

1. `.cargo/config.toml`
2. `crates/model/Cargo.toml`
3. `crates/model/src/lib.rs`
4. `crates/model/src/error.rs`
5. `crates/model/src/units.rs`
6. `crates/model/src/id.rs`
7. `crates/model/src/theme.rs`

### Empty-folder workspace bootstrap (`Stage 01`)

Starting from an empty parent folder (`laika-course/`), clone `laika_rs` as a sibling directory (used starting in [Tutorial 2](tutorial-two-geometry.md)) and copy only the binary font/scene/deck assets (`assets/` and `examples/`) into `laika_viewer/` (leaving `laika_viewer/` with zero `.rs`, `.wgsl`, `.toml`, or `.html` source files):

```sh
mkdir -p laika-course/laika_viewer/src && cd laika-course
git clone --depth 1 https://github.com/petrasvestartas/laika_rs.git
git clone --depth 1 --filter=blob:none --sparse https://github.com/petrasvestartas/laika.git _r && git -C _r sparse-checkout set laika_viewer/assets laika_viewer/examples && cp -r _r/laika_viewer/assets _r/laika_viewer/examples laika_viewer/ && rm -rf _r && cd laika_viewer
```

Write this initial `Stage 01` root `Cargo.toml` and `src/lib.rs` inside `laika_viewer/`. Across Tutorials `2` through `13`, you will **only ever append** new workspace members, dependencies, and `pub use` lines—never deleting earlier stages:

```toml
[workspace]
resolver = "3"
members = [
    ".",
    "crates/model",
]
default-members = ["."]

[workspace.package]
version = "0.1.0"
edition = "2024"
license = "MIT"
repository = "https://github.com/petrasvestartas/laika"

[workspace.lints.rust]
unsafe_code = "deny"

[workspace.lints.clippy]
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
todo = "deny"
unimplemented = "deny"
unreachable = "deny"

[workspace.dependencies]
laika-viewer-model = { path = "crates/model" }
serde = { version = "1.0", features = ["derive"] }
getrandom = { version = "0.2", features = ["js"] }

[package]
name = "laika_viewer"
version.workspace = true
edition.workspace = true
license.workspace = true
repository.workspace = true

[lints]
workspace = true

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
getrandom.workspace = true
laika-viewer-model.workspace = true

[profile.dev.package."*"]
opt-level = 2

[profile.release]
lto = "thin"
codegen-units = 1
```

```rust
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
pub use laika_viewer_model as model;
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

- **What you're building:** Workspace Cargo defaults targeting `wasm32-unknown-unknown` (`4 GiB` max linear memory) plus the `cargo xtest` native test alias.
- **Key invariant:** `[env]` caps `RUST_TEST_THREADS = "4"` so parallel headless `wgpu` unit tests never exhaust Vulkan device handles.
- **Watch out for:** Replace `x86_64-unknown-linux-gnu` in `xtest` with your host triple (`aarch64-apple-darwin` or `x86_64-pc-windows-msvc`) if building outside Linux x86_64.

```toml
--8<-- "laika_viewer/.cargo/config.toml"
```

### Step 2 · `crates/model/Cargo.toml`

- **What you're building:** The `L0` crate manifest inheriting `[workspace.lints]` with `serde` as its sole dependency.
- **Key invariant:** Zero references to `laika_rs`, `wgpu`, `egui`, `eframe`, `winit`, or `rfd`—verified automatically in [Tutorial 11](tutorial-eleven-cli.md).
- **Watch out for:** `[lints] workspace = true` is mandatory so `unwrap_used = "deny"` and `unsafe_code = "deny"` apply to every module in `L0`.

```toml
--8<-- "laika_viewer/crates/model/Cargo.toml"
```

### Step 3 · `crates/model/src/lib.rs`

- **What you're building:** Public module root re-exporting `Error`, `Result`, IDs, `ThemeTokens`, and SI/millimetre unit wrappers.
- **Key invariant:** `#![cfg_attr(test, allow(clippy::unwrap_used, ...))]` restricts `unwrap()` strictly to `#[cfg(test)]` blocks while production code stays `100%` panic-free.
- **Watch out for:** Keep `L0` exports flat and dependency-free so every crate `L1..L6` can import `laika_viewer_model::Result`.

```rust
--8<-- "laika_viewer/crates/model/src/lib.rs"
```

### Step 4 · `crates/model/src/error.rs`

- **What you're building:** Structured `ErrorKind` + `Error` value type covering invalid parameters, non-finite floats, out-of-bounds caps, IO, GPU, and unfinished features.
- **Key invariant:** `Error::not_supported(feature)` formats an explicit `"<feature> is not supported yet"` message rather than crashing with `todo!()` or `unimplemented!()`.
- **Watch out for:** Implementing `std::error::Error` and `Display` lets CLI and MCP callers surface human-readable diagnostics directly.

```rust
--8<-- "laika_viewer/crates/model/src/error.rs"
```

### Step 5 · `crates/model/src/units.rs`

- **What you're building:** `Metres`, `Millimetres`, `VolumeM3`, `ensure_finite`, and `ensure_bounded_mm`.
- **Key invariant:** `MAX_COORD_MM = 1.0e10` (`10,000 km`) bounds every coordinate so `(x^2 + y^2 + z^2) <= 3e20 << f64::MAX`.
- **Watch out for:** `VolumeM3::from_mm3` divides cubic millimetres by `1.0e9` (`1,000^3`), not `1,000`.

```rust
--8<-- "laika_viewer/crates/model/src/units.rs"
```

### Step 6 · `crates/model/src/id.rs`

- **What you're building:** `EntityId` (`1`-based GPU pick slot), `LayerId`, and validated `CommandId`.
- **Key invariant:** `EntityId::from_pick_slot(0)` returns `None` because our `Rg32Uint` GPU pick framebuffer clears background pixels to `(0, 0)`.
- **Watch out for:** `CommandId::parse` rejects uppercase letters, spaces, leading/trailing dots, and single-word names (`"box"` -> `Err`).

```rust
--8<-- "laika_viewer/crates/model/src/id.rs"
```

### Step 7 · `crates/model/src/theme.rs`

- **What you're building:** Serializable `Rgba8` colour helper and `ThemeTokens::wood_light()` white/paper drafting palette (`#ffffff` dock/panels, `#f5f5f5` cells, `#d2d2d2` hairlines, `#c8def5` completion highlight, warm lamp/lock indicators).
- **Key invariant:** Every UI panel (`ui-egui`), 3D viewport clear colour (`render`), and technical diagram sheet (`diagram`) reads colours and stroke widths from `ThemeTokens`—zero hard-coded hex literals in widgets.
- **Watch out for:** `to_f32_array()` normalizes `[0..255]` channels into `[0.0..1.0]` linear floats for `wgpu::Color` and WGSL uniforms.

```rust
--8<-- "laika_viewer/crates/model/src/theme.rs"
```

## Run and observe

From `laika_viewer/`, lint, run the native `L0` unit suite, and verify `wasm32` compilation:

```sh
cargo clippy -p laika-viewer-model --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-model
cargo check -p laika-viewer-model --target wasm32-unknown-unknown
```

All `4` unit tests (`unfinished_feature_uses_explicit_not_supported_message`, `si_metres_and_millimetres_round_trip_and_reject_hostile_floats`, `command_id_enforces_dotted_lowercase_grammar`, and `theme_tokens_provide_high_contrast_drafting_defaults`) pass with zero warnings.

## Predict and try

Before running a single-test filter, predict what `VolumeM3::from_mm3(240.0 * 240.0 * 4_800.0)` and `CommandId::parse("Solid.Box")` return:

```sh
cargo xtest -p laika-viewer-model -- command_id_enforces --nocapture
```

- `240 × 240 × 4,800 mm = 276,480,000 mm^3`, which divides by `MM3_PER_M3` (`10^9`) to `Ok(VolumeM3(0.27648))` m^3.
- `CommandId::parse("Solid.Box")` returns `Err(ErrorKind::InvalidInput)` because uppercase ASCII characters violate `<area>.<thing>`. Try adding `assert!(CommandId::parse("solid.block_with_hole").is_ok());` to `id.rs` and re-running `cargo xtest -p laika-viewer-model`!

## Question and answer

**Why does `laika-viewer-model` store camera/physical distances in SI `Metres` while keeping CAD vertex coordinates in `Millimetres`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Check `MM_PER_METRE = 1_000.0` and `MM3_PER_M3 = 1.0e9` in `units.rs`. A `240 × 240 × 4,800 mm` architectural column has volume `276,480,000 mm^3`, which is unwieldy in engineering schedules compared to `0.27648 m^3`, whereas CAD users type cross-sections as integer millimetres (`240`).

    **The answer:** Storing physical camera distances and volumes in SI (`m`, `m^3`) keeps clip-plane ratios and engineering quantities scale-invariant, while converting millimetres only at the CAD input/geometry boundary preserves crisp integer dimensions (`Z` up) without scattering `0.001` factors through shaders and UI panels.

## Validation

Verified via `cargo clippy -p laika-viewer-model -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-model` (`4/4` passed), `cargo check -p laika-viewer-model --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 01`).
