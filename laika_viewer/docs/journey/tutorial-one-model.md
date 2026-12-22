# Tutorial 1 · Layered workspace, SI units, IDs and theme tokens

## Goal

Build `laika-viewer-model` (`error`, `units`, `id`, `theme`, `instance_array`, `array_rows`) and the WebAssembly-first Cargo workspace with panic-free lints, `+Z`-up SI `Metres` and CAD `Millimetres` guards, 1-based `EntityId` pick slots, `<area>.<thing>` `CommandId` validation, and `ThemeTokens`.

![BRep box, block with hole, and BRep sphere in the Z-up studio viewport](../screenshots/tutorials/t01.png)

## How it works

`laika-viewer-model` sits at `L0` of the workspace dependency graph and depends only on `serde`. Every higher layer shares its error, unit, identifier, and colour types without pulling in geometry, GPU, or UI crates:

1. **Recoverable errors (`error.rs`):** Interactive CAD commands and file importers encounter malformed coordinates, singular frames, and missing adapters at runtime. `Result<T>` and `Error` (`ErrorKind`) represent recoverable failures explicitly under workspace `deny` lints (`unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `unreachable`, `unsafe_code`).
2. **Survey-bounded units (`units.rs`):** Camera optics and structural schedules work in SI `Metres` (`1 m = 1,000 mm`) and `VolumeM3` (`1 m³ = 10⁹ mm³`), while CAD coordinates enter in `+Z`-up `Millimetres` checked by `ensure_finite3` and `ensure_bounded_mm` (`|c| ≤ 10¹⁰ mm`).
3. **Typed identifiers (`id.rs`):** 1-based `EntityId(u64)` reserves GPU pick slot `0` for empty background pixels, 0-based `LayerId(u32)` starts at `LayerId::DEFAULT`, and `CommandId::parse` validates `<area>.<thing>[.<variant>]` names.
4. **Instance arrays (`instance_array.rs`, `array_rows.rs`):** `InstanceArray` holds the `f64` placements of one geometry with optional per-copy `Rgba8` colours, hidden flags and names (`≤ MAX_COPIES`); `CopyRef`, `PickTarget` and `ArrayRows` name one copy and map a tagged pick slot back to `(EntityId, copy index)`.
5. **Drafting palette (`theme.rs`):** `ThemeTokens::wood_light()` defines `22` `Rgba8` colour slots (`to_f32_array`) and `5` pixel layout constants shared across `render`, `ui-egui`, and CLI technical sheets.

## Prerequisites and owned files

Starts from an empty directory and owns **9 workspace files**:

1. `.cargo/config.toml`
2. `crates/model/Cargo.toml`
3. `crates/model/src/lib.rs`
4. `crates/model/src/error.rs`
5. `crates/model/src/units.rs`
6. `crates/model/src/id.rs`
7. `crates/model/src/theme.rs`
8. `crates/model/src/instance_array.rs`
9. `crates/model/src/array_rows.rs`

### Bootstrapping the cumulative workspace

Set up the folder once; Tutorials 2–13 keep adding to it. At the end of Tutorial 1 it looks like this:

```text
laika-course/
├── laika_rs/                  ← geometry kernel, cloned (used from Tutorial 2)
└── laika_viewer/
    ├── .cargo/config.toml     ← Step 1
    ├── Cargo.toml             ← workspace root (below)
    ├── src/lib.rs             ← root library (below)
    ├── assets/                ← copied
    ├── examples/              ← copied
    └── crates/model/
        ├── Cargo.toml
        └── src/
            ├── lib.rs         ← model library (not the root one)
            ├── units.rs
            ├── id.rs
            ├── error.rs
            ├── theme.rs
            ├── instance_array.rs
            └── array_rows.rs
```

1. Make the folders and clone the kernel next to `laika_viewer/`:

```sh
mkdir -p laika-course/laika_viewer/src laika-course/laika_viewer/crates/model/src && cd laika-course
git clone --depth 1 https://github.com/petrasvestartas/laika_rs.git
```

2. Copy `assets/` and `examples/` from the laika repo (if you already have it cloned, a plain `cp -r` works too):

```sh
git clone --depth 1 --filter=blob:none --sparse https://github.com/petrasvestartas/laika.git _r
git -C _r sparse-checkout set laika_viewer/assets laika_viewer/examples
cp -r _r/laika_viewer/assets _r/laika_viewer/examples laika_viewer/ && rm -rf _r && cd laika_viewer
```

3. Create the root `Cargo.toml` and `src/lib.rs` below. Later tutorials only append members, dependencies and `pub use` lines to them.

- **`[workspace.lints]`:** Forbids `unsafe` and panicking calls outside tests.
- **`crate-type = ["cdylib", "rlib"]`:** Builds for both WebAssembly ([Tutorial 13](tutorial-twelve-web.md)) and native.
- **`[profile.*]`:** Optimizes dependencies in debug builds; release builds are small with thin LTO.

**File: `Cargo.toml`** (workspace root):

```toml
# One workspace = several crates sharing one build cache and lockfile.
[workspace]
resolver = "3"              # Dependency resolver for edition 2024.
members = [                 # Crates in this workspace; later tutorials append here.
    ".",                    # This root crate.
    "crates/model",         # Tutorial 1 data model.
]
default-members = ["."]     # What plain `cargo build` / `cargo run` builds.

# Shared metadata; members inherit it with `version.workspace = true`.
[workspace.package]
version = "0.1.0"
edition = "2024"            # Rust language edition.
license = "MIT"
repository = "https://github.com/petrasvestartas/laika"

# Compiler lints every member opts into with `[lints] workspace = true`.
[workspace.lints.rust]
unsafe_code = "deny"        # No `unsafe` blocks.

# Clippy lints: forbid calls that can crash at runtime (tests are exempted in lib.rs).
[workspace.lints.clippy]
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
todo = "deny"
unimplemented = "deny"
unreachable = "deny"

# Versions declared once; members use `name.workspace = true`.
[workspace.dependencies]
laika-viewer-model = { path = "crates/model" }                 # Local crate.
serde = { version = "1.0", features = ["derive"] }             # (De)serialization.
getrandom = { version = "0.2", features = ["js"] }             # "js" lets it compile for WebAssembly.

# The root crate itself.
[package]
name = "laika_viewer"
version.workspace = true
edition.workspace = true
license.workspace = true
repository.workspace = true

[lints]
workspace = true            # Use the workspace lints above.

[lib]
crate-type = ["cdylib", "rlib"]   # cdylib: WebAssembly/.so; rlib: normal Rust library for native apps.

[dependencies]
getrandom.workspace = true
laika-viewer-model.workspace = true

# Debug builds: optimize dependencies (wgpu, egui) so the viewer stays fast; your code compiles quickly.
[profile.dev.package."*"]
opt-level = 2

# Release builds: smallest binary.
[profile.release]
opt-level = "z"             # Optimize for size.
lto = "thin"                # Link-time optimization across crates.
codegen-units = 1           # Slower compile, smaller/faster output.
```

**File: `src/lib.rs`** (root, not `crates/model/src/lib.rs`):

```rust
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
pub use laika_viewer_model as model;
```

## Core code walkthrough

Each code block below is a read-only excerpt that explains an idea. Type the full files in **Build**.

### Survey bounds and IEEE-754 `f64` vs `f32` precision (`crates/model/src/units.rs:12:52`)

Civil and timber surveys often place structures thousands of kilometres from the coordinate origin. Bounding every coordinate within `±10¹⁰ mm` (`10,000 km`) keeps squared Euclidean distances well below `f64::MAX` while retaining nanometre precision before camera-relative GPU rebasing.

![Z-up SI metres, CAD millimetres survey cube, and f64 vs f32 ULP curves](../screenshots/tutorials/explain-01-model.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 12–52 of `crates/model/src/units.rs`. Type the full file in [Step 5 · `units.rs`](#step-5-cratesmodelsrcunitsrs).

```rust
--8<-- "laika_viewer/crates/model/src/units.rs:12:52"
```

- **Overflow guard:** Across `[-10¹⁰, +10¹⁰]³` mm (covering geodetic grids such as Swiss LV95 at `2.6 × 10⁹ mm`), maximum squared distance is `(2 × 10¹⁰)² × 3 = 1.2 × 10²¹ mm² << f64::MAX`.
- **`f64` precision:** Because `2³³ ≤ 10¹⁰ < 2³⁴` (`e = 33`), IEEE-754 `f64` (`52` fraction bits) keeps `1 ULP = 2^(33 - 52) = 2⁻¹⁹ mm ≈ 1.91 nm` at `10,000 km`.
- **`f32` quantization:** At `10¹⁰ mm`, `f32` (`23` fraction bits) widens to `1 ULP = 2^(33 - 23) = 1,024 mm` (`1.0 mm` at `10 km`), so world coordinates stay in `f64` until camera rebasing in [Tutorial 2](tutorial-two-geometry.md) and [Tutorial 3](tutorial-three-mesh.md).

### 1-based GPU pick slots, 0-based layers, and `CommandId` grammar (`crates/model/src/id.rs:7:71`)

Offscreen GPU ID buffers clear to `0` at the start of a pick pass. Making `EntityId` 1-based gives every live object a non-zero `u32` pick slot while keeping `0` unambiguous as empty background.

![1-based EntityId GPU pick-slot bijection and 0-based LayerId](../screenshots/tutorials/explain-01-pick-slot.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 7–71 of `crates/model/src/id.rs`. Type the full file in [Step 6 · `id.rs`](#step-6-cratesmodelsrcidrs).

```rust
--8<-- "laika_viewer/crates/model/src/id.rs:7:71"
```

- **`EntityId(u64)`:** `to_pick_slot` saturates at `u32::MAX` and `from_pick_slot(0)` returns `None`, reserving `Rg32Uint` slot `0` for background pixels in [Tutorial 5](tutorial-five-picking.md).
- **`LayerId(u32)`:** Starts at `LayerId::DEFAULT = LayerId(0)` inside a distinct newtype so entity and layer indices cannot be mixed.
- **`CommandId`:** `CommandId::parse` requires `2` or `3` dot-separated segments, each starting with `'a'..='z'` followed by `'a'..='z'`, `'0'..='9'`, or `'_'`.

### Instance arrays and copy pick slots (`crates/model/src/instance_array.rs:12:23`, `crates/model/src/array_rows.rs:7:37`)

A wall of identical bricks is one geometry at many placements. `InstanceArray` stores those placements once per copy (`128 B`), and leaves the colour, hidden and name columns empty until a copy sets one.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 12–23 of `crates/model/src/instance_array.rs`. Type the full file in [Step 8 · `instance_array.rs`](#step-8-cratesmodelsrcinstance_arrayrs).

```rust
--8<-- "laika_viewer/crates/model/src/instance_array.rs:12:23"
```

Each copy draws as its own GPU row, so a pick must say which copy it hit. A copy row's pick slot sets the top bit (`COPY_SLOT_TAG`) over its row number; `EntityId` slots stay below `2³¹`, and `ArrayRows::target` turns either kind of slot into a `PickTarget`.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 7–37 of `crates/model/src/array_rows.rs`. Type the full file in [Step 9 · `array_rows.rs`](#step-9-cratesmodelsrcarray_rowsrs).

```rust
--8<-- "laika_viewer/crates/model/src/array_rows.rs:7:37"
```

- **Hostile input:** `validate` rejects more than `MAX_COPIES` copies, columns whose length differs from the copy count, and non-finite or out-of-bounds placements, so `.laika` loading can trust a checked array.

## Build

### Step 1 · `.cargo/config.toml`

Sets default target `wasm32-unknown-unknown` with `4 GiB` max memory, defines `cargo xtest` for host tests, and configures `RUST_TEST_THREADS` and `VIEWER_ADAPTER`.

```toml
--8<-- "laika_viewer/.cargo/config.toml"
```

### Step 2 · `crates/model/Cargo.toml`

Declares the `laika-viewer-model` manifest with workspace lints and `serde` as its sole external dependency.

```toml
--8<-- "laika_viewer/crates/model/Cargo.toml"
```

### Step 3 · `crates/model/src/lib.rs`

Wires the six model modules, scopes test-only lint allowances, and re-exports the crate root types.

```rust
--8<-- "laika_viewer/crates/model/src/lib.rs"
```

### Step 4 · `crates/model/src/error.rs`

Defines `ErrorKind`, `Error`, `Result<T>`, and constructors for invalid input, non-finite floats, bounds, iteration caps, IO, GPU, and unsupported features.

```rust
--8<-- "laika_viewer/crates/model/src/error.rs"
```

### Step 5 · `crates/model/src/units.rs`

Defines `Metres`, `Millimetres`, `VolumeM3`, `MAX_COORD_MM`, `MAX_ITERATIONS`, and the `ensure_finite`, `ensure_finite3`, and `ensure_bounded_mm` boundary guards.

```rust
--8<-- "laika_viewer/crates/model/src/units.rs"
```

### Step 6 · `crates/model/src/id.rs`

Defines 1-based `EntityId` pick-slot conversions, 0-based `LayerId`, and the validated `<area>.<thing>[.<variant>]` `CommandId` parser.

```rust
--8<-- "laika_viewer/crates/model/src/id.rs"
```

### Step 7 · `crates/model/src/theme.rs`

Defines `Rgba8` sRGB normalization and `ThemeTokens::wood_light()` (`corner_radius_px = 0.0`) with `22` semantic colour slots and `5` UI spacing constants.

```rust
--8<-- "laika_viewer/crates/model/src/theme.rs"
```

### Step 8 · `crates/model/src/instance_array.rs`

Defines `InstanceArray`: one list of placements plus optional lists of colours, hidden flags and names, one entry per copy.

- **Placement (`[f64; 16]`):** A `4 × 4` matrix stored column by column. The last column (`12`, `13`, `14`) is the position in mm.
- **Checks:** `check_xform` checks one placement, `check_column` a list length, `check_index` a copy number. The `?` after a call returns early if the check failed.
- **Optional lists:** An empty list means "none set", so a list where nothing is set is stored as `Vec::new()`.

```rust
--8<-- "laika_viewer/crates/model/src/instance_array.rs"
```

### Step 9 · `crates/model/src/array_rows.rs`

Defines `ArrayRows`, which answers "the user clicked GPU row 21: which array is that, and which copy?"

- **`push`:** Records that an array draws `count` rows starting at `first_row`.
- **`copy_at`:** Goes from a row to a copy. **`row_of`:** goes back from a copy to its row.
- **`|span| span.first_row <= row`:** A closure, a small unnamed function. `partition_point` calls it on spans to find where the answer changes from `true` to `false`.

```rust
--8<-- "laika_viewer/crates/model/src/array_rows.rs"
```

## Run and observe

Lint on the host target, run native unit and doc tests via `cargo xtest`, and check `wasm32-unknown-unknown`:

```sh
cargo clippy -p laika-viewer-model --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-model
cargo check -p laika-viewer-model --target wasm32-unknown-unknown
```

All six unit tests (`unfinished_feature_uses_explicit_not_supported_message`, `si_metres_and_millimetres_round_trip_and_reject_hostile_floats`, `command_id_enforces_dotted_lowercase_grammar`, `theme_tokens_provide_high_contrast_drafting_defaults`, `copies_validate_and_store_sparse_columns`, `rows_resolve_tagged_slots_to_array_copies`) and the `lib.rs` doc-test pass.

## Predict and try

Predict the outputs at `MAX_COORD_MM`, negative volumes, and malformed command IDs, then run the targeted filters:

```sh
cargo xtest -p laika-viewer-model -- si_metres_and_millimetres_round_trip_and_reject_hostile_floats --nocapture
cargo xtest -p laika-viewer-model -- command_id_enforces_dotted_lowercase_grammar --nocapture
```

- **Survey ceiling:** Opposite corners of `[-10¹⁰, +10¹⁰]³` span `1.2 × 10²¹ mm²` (`1 ULP = 2⁻¹⁹ mm ≈ 1.91 nm` in `f64` vs `1,024 mm` in `f32`), while `ensure_bounded_mm([2.0e11, 0.0, 0.0], "p")` returns `Err(ErrorKind::OutOfBounds)`.
- **Volume guard:** `VolumeM3::from_mm3(240.0 * 240.0 * 4_800.0)` returns `Ok(VolumeM3(0.27648))`, whereas `-1.0` returns `Err(ErrorKind::OutOfBounds)`.
- **Command grammar:** `"solid.block_with_hole"` and `"view.arctic"` pass `CommandId::parse` (alongside 3-segment `<area>.<thing>.<variant>` identifiers), while `"Solid.Box"`, `"solid.2box"`, `"solid..box"`, and `"a.b.c.d"` return `Err(ErrorKind::InvalidInput)`.

## Question and answer

**Why separate SI `Metres`/`VolumeM3` from `f64` CAD `Millimetres` instead of storing world coordinates in `f32`?**

??? tip "Answer"
    Camera frusta and structural schedules use SI `m` and `m³`, while CAD entry uses millimetres. At `MAX_COORD_MM = 10¹⁰ mm`, `f32` has `1 ULP = 1,024 mm`, whereas `f64` preserves `2⁻¹⁹ mm ≈ 1.91 nm` precision for camera-anchored GPU rebasing.

## Validation

Confirm `crates/model/Cargo.toml` depends only on `serde` and passes `cargo xtest -p laika-viewer-model` and `cargo check -p laika-viewer-model --target wasm32-unknown-unknown` before [Tutorial 2](tutorial-two-geometry.md).
