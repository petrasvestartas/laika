# Tutorial 1 · Layered workspace, SI units, IDs and theme tokens

## Goal

Build the zero-dependency `laika-viewer-model` foundation crate (`error`, `units`, `id`, and `theme`) alongside a WebAssembly-first Cargo workspace with panic-free lints, SI metre and CAD millimetre boundary types (`+Z` up), 1-based GPU pick-slot entity identifiers, validated `<area>.<thing>` command IDs, and centralized `ThemeTokens`.

![SI/millimetre calibrated BRep triad — timber box, perforated steel block-with-hole, and exact NURBS sphere on the Z-up floor grid](../screenshots/tutorials/t01.png)

## How it works

A 3D CAD viewer spans several distinct computational worlds: interactive UI widgets, JSON-RPC automation tools, file importers, BRep/NURBS tessellators, camera projection math, and WebGPU render passes. If those subsystems communicate through ad-hoc primitive floats, raw `u32` integers, stringly-typed command names, and hard-coded hex colours, subtle bugs proliferate across crate boundaries—millimetres get added to metres, background pixel `0` gets mistaken for entity `0`, `NaN` coordinates poison bounding boxes, and panicking `unwrap()` calls crash an open modelling session.

To prevent those failure modes structurally, the workspace is organized as a strict directed acyclic graph whose foundation crate, `laika-viewer-model`, depends only on `serde`—with zero dependencies on `laika_rs`, `wgpu`, `egui`, `eframe`, `winit`, or `rfd`. Every crate higher in the stack imports four foundational contracts from `laika-viewer-model`:

1. **Recoverable error values (`error.rs`):** Workspace-wide Clippy lints (`unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`, `todo = "deny"`, `unimplemented = "deny"`, `unreachable = "deny"`, plus `unsafe_code = "deny"`) forbid crashing paths at compile time. Fallible functions return `Result<T>` carrying a machine-readable `ErrorKind` paired with a diagnostic message, including explicit `ErrorKind::NotSupportedYet` diagnostics (`"{feature}: not supported yet"`) and bounded-loop `ErrorKind::IterationCapReached` (`MAX_ITERATIONS = 1_024`).
2. **Dual-scale SI and CAD coordinate guards (`units.rs`):** Physical camera distances and material schedules use SI `Metres` (`1 m = 1,000 mm`) and `VolumeM3` (`1 m³ = 10⁹ mm³`), while geometric vertices cross the CAD boundary in right-handed Z-up `Millimetres` guarded by `ensure_finite3` and `ensure_bounded_mm` (`|c| ≤ 10¹⁰ mm`, or `10,000 km`). Bounding coordinates at `10¹⁰ mm` prevents squared-distance overflow in IEEE-754 `f64` while preserving `1.91 nm` (`2⁻¹⁹ mm`) worst-case floating-point precision across national geodetic grids.
3. **Disambiguated identifiers (`id.rs`):** Scene objects use 1-based `EntityId(u64)` values whose `to_pick_slot` / `from_pick_slot` bijection reserves GPU framebuffer slot `0` for empty background pixels, whereas document layers use 0-based `LayerId(u32)` rooted at `LayerId::DEFAULT = LayerId(0)`. Interactive, CLI, and MCP operations share one validated `<area>.<thing>[.<variant>]` `CommandId` grammar.
4. **Serializable visual tokens (`theme.rs`):** All panel backgrounds, hairline borders, selection highlights, viewport clear colours, axis triad tints, and pixel spacing constants live in `ThemeTokens`, converting `Rgba8` sRGB bytes into normalized `[f32; 4]` arrays for WebGPU uniforms and vertex buffers.

## Prerequisites and owned files

This chapter starts from an empty directory and introduces **7 workspace files**:

1. `.cargo/config.toml`
2. `crates/model/Cargo.toml`
3. `crates/model/src/lib.rs`
4. `crates/model/src/error.rs`
5. `crates/model/src/units.rs`
6. `crates/model/src/id.rs`
7. `crates/model/src/theme.rs`

### Bootstrapping the cumulative workspace

Create a clean parent directory (`laika-course/`), clone `laika_rs` alongside `laika_viewer/` (linked starting in [Tutorial 2](tutorial-two-geometry.md)), and copy the binary font and example fixture directories (`assets/` and `examples/`) so `laika_viewer/` starts with zero `.rs`, `.wgsl`, `.toml`, or `.html` source files:

```sh
mkdir -p laika-course/laika_viewer/src && cd laika-course
git clone --depth 1 https://github.com/petrasvestartas/laika_rs.git
git clone --depth 1 --filter=blob:none --sparse https://github.com/petrasvestartas/laika.git _r && git -C _r sparse-checkout set laika_viewer/assets laika_viewer/examples && cp -r _r/laika_viewer/assets _r/laika_viewer/examples laika_viewer/ && rm -rf _r && cd laika_viewer
```

Next, create the root `Cargo.toml` and `src/lib.rs` inside `laika_viewer/`. Across Tutorials 2 through 13, you will **only append** new workspace members, dependencies, and `pub use` re-exports to these two root files—never rewriting or deleting earlier code.

Several settings in this root `Cargo.toml` establish invariants relied upon by every subsequent chapter:

- **`[workspace.lints]`:** Denies `unsafe_code` and every panicking or placeholder macro (`unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `unreachable`). In `src/lib.rs` and each member crate's `lib.rs`, `#![cfg_attr(test, allow(...))]` relaxes `unwrap`, `expect`, and `panic` exclusively inside `#[cfg(test)]` unit tests while keeping production code panic-free.
- **`[lib] crate-type = ["cdylib", "rlib"]`:** Builds the root crate both as a C-ABI dynamic library (`cdylib`, which Trunk and `wasm-bindgen` link into the browser `.wasm` module in [Tutorial 13](tutorial-twelve-web.md)) and as a standard Rust library (`rlib`, linkable by native binaries and tests). Meanwhile, `getrandom = { version = "0.2", features = ["js"] }` routes WebAssembly random number generation through the browser's `crypto.getRandomValues` API whenever hash tables initialize seeds on `wasm32`.
- **`[profile.dev.package."*"] opt-level = 2`:** Compiles external dependencies (`laika_rs`, `wgpu`, `egui`, compression and image codecs) with level-2 optimizations even during debug builds so tessellation and 60 fps viewport rendering run at interactive speed without slowing down incremental compilation of your own crates. Release builds (`[profile.release]`) enable `opt-level = "z"`, `lto = "thin"`, and `codegen-units = 1` for compact, cross-crate-inlined native and WebAssembly binaries.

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
opt-level = "z"
lto = "thin"
codegen-units = 1
```

```rust
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
pub use laika_viewer_model as model;
```

## Core code walkthrough

### Survey bounds and IEEE-754 `f64` vs `f32` precision (`crates/model/src/units.rs:12:52`)

![3D Z-up SI metres and CAD millimetres survey cube with IEEE-754 f64 vs f32 ULP precision curves](../screenshots/tutorials/explain-01-model.png)

```rust
--8<-- "laika_viewer/crates/model/src/units.rs:12:52"
```

Architectural and civil datasets frequently arrive in national geodetic survey coordinates—for example, Swiss LV95 eastings sit near `2,600,000 m` (`2.6 × 10⁹ mm`) and equatorial UTM northings reach `10,000,000 m` (`10¹⁰ mm`). `MAX_COORD_MM = 1.0e10` (`10,000 km`) is chosen to satisfy two simultaneous floating-point constraints:

1. **Squared-distance overflow immunity:** Between any two opposite corners of `[-10¹⁰, +10¹⁰]³`, each axis difference is at most `2 × 10¹⁰ mm`, so the maximum squared Euclidean distance is `(2 × 10¹⁰)² × 3 = 1.2 × 10²¹ mm²`—`287` orders of magnitude (a factor of `> 10²⁸⁷`) below `f64::MAX ≈ 1.7977 × 10³⁰⁸`. Without `ensure_finite3` and `ensure_bounded_mm`, hostile coordinates above `10¹⁵⁴` would overflow `dx² + dy² + dz²` to `+Infinity` and turn normalized basis vectors into `NaN`.
2. **Unit-in-the-last-place (`ULP`) resolution (`f64` vs `f32`):** Because `2³³ = 8,589,934,592 ≤ 10¹⁰ < 17,179,869,184 = 2³⁴`, a coordinate at `10¹⁰ mm` carries binary exponent `e = 33`. An IEEE-754 `f64` value has `52` explicit fraction bits, so `1 ULP` at `10¹⁰ mm` equals:
   `2^(33 - 52) = 2⁻¹⁹ mm ≈ 1.91 × 10⁻⁶ mm = 1.91 nm`
   —which is `524,288×` finer than `1 mm`, preserving nanometre geometric fidelity even `10,000 km` from the origin. By contrast, WebGPU shaders execute in IEEE-754 `f32` (`23` explicit fraction bits), whose step size at `10¹⁰ mm` jumps to:
   `2^(33 - 23) = 2¹⁰ mm = 1,024 mm > 1 m`
   (and even at `10 km = 10⁷ mm`, where `e = 23`, `1 ULP` of `f32` is `2⁰ = 1.0 mm`). Storing CAD coordinates and camera targets in guarded `f64` here—and subtracting a camera-relative `f64` anchor before narrowing to `f32` in [Tutorial 2](tutorial-two-geometry.md) and [Tutorial 3](tutorial-three-mesh.md)—eliminates `f32` survey jitter completely.

### 1-based GPU pick slots, 0-based layers, and dotted `CommandId` grammar (`crates/model/src/id.rs:7:66`)

![1-based EntityId GPU pick-buffer slot mapping vs 0-based LayerId](../screenshots/tutorials/explain-01-pick-slot.png)

```rust
--8<-- "laika_viewer/crates/model/src/id.rs:7:66"
```

`id.rs` encodes three distinct domain invariants directly into the type system:

- **`EntityId(u64)` is 1-based:** In [Tutorial 5](tutorial-five-picking.md), the offscreen GPU picking pass renders every visible triangle, edge ribbon, and point splat into an `Rg32Uint` texture cleared to `(0, 0)`. Reserving slot `0` for empty background pixels means valid scene entities start at `1`. `EntityId::to_pick_slot` converts `u64 -> u32` with saturating fallback (`u32::try_from(self.0).unwrap_or(u32::MAX)`), while `EntityId::from_pick_slot(0)` returns `None` and maps any non-zero pixel back to `Some(EntityId(u64::from(slot)))`.
- **`LayerId(u32)` is 0-based:** Layers never occupy background-cleared pick slots, and every document begins with a guaranteed root layer (`LayerId::DEFAULT = LayerId(0)`). Wrapping `EntityId` and `LayerId` in separate newtypes makes passing a layer index where an entity ID is expected a compile-time error.
- **`CommandId` enforces `<area>.<thing>[.<variant>]`:** Keeping the inner `String` private forces every caller through `CommandId::parse`, which splits on `'.'`, requires `2` or `3` non-empty segments, checks that each segment starts with ASCII `'a'..='z'`, and restricts remaining characters to `'a'..='z'`, `'0'..='9'`, or `'_'`. Toolbar clicks, command-line aliases, CLI scripts, and MCP tool invocations therefore address one canonical namespace (`solid.box`, `view.display_mode.arctic`).

## Build

### Step 1 · `.cargo/config.toml`

Setting `[build] target = "wasm32-unknown-unknown"` makes the browser target the workspace default so every plain `cargo check` or `cargo clippy` immediately flags accidental OS-only imports, while `link-arg=--max-memory=4294967296` unlocks the full `4 GiB` (`2³²` bytes) 32-bit WebAssembly heap for large BRep assemblies and point clouds. Because `wasm32-unknown-unknown` has no native test harness, the `xtest` alias runs workspace tests on the host target (`x86_64-unknown-linux-gnu`; substitute `aarch64-apple-darwin` on Apple Silicon macOS or `x86_64-pc-windows-msvc` on Windows), and `[env]` caps `RUST_TEST_THREADS = "4"` while hinting `VIEWER_ADAPTER = "nvidia"` with `force = false` (respecting any user-supplied `VIEWER_ADAPTER` override and falling back gracefully when no discrete NVIDIA GPU is present) so concurrent headless `wgpu` tests never exhaust driver queues.

```toml
--8<-- "laika_viewer/.cargo/config.toml"
```

### Step 2 · `crates/model/Cargo.toml`

The foundation crate manifest inherits workspace metadata and `[lints] workspace = true`, pulling `serde` as its sole dependency so every foundation type stays lightweight, platform-agnostic, and free of geometry-kernel, GPU, or UI toolkit dependencies.

```toml
--8<-- "laika_viewer/crates/model/Cargo.toml"
```

### Step 3 · `crates/model/src/lib.rs`

`lib.rs` declares the four `model` submodules (`error`, `id`, `theme`, `units`), restricts test-only `unwrap`/`expect`/`panic` allowances to `#[cfg(test)]`, and re-exports the crate's public vocabulary at the root for ergonomic imports across upper crates.

```rust
--8<-- "laika_viewer/crates/model/src/lib.rs"
```

### Step 4 · `crates/model/src/error.rs`

`error.rs` defines `ErrorKind`, `Error`, and `Result<T>` to replace panics across every subsystem. Its eight `ErrorKind` variants partition failure modes cleanly: `InvalidInput` (`Error::invalid`) for malformed arguments or degenerate frames, `NonFiniteNumber` (`Error::non_finite`) for `NaN`/`±Infinity` floats, `OutOfBounds` (`Error::out_of_bounds`) for coordinate or memory-budget violations, `IterationCapReached` (`Error::iteration_cap`, paired with `MAX_ITERATIONS = 1_024`) when numerical loops fail to converge within a fixed step budget, `NotFound` (`Error::not_found`) for missing scene records, `IoFormat` (`Error::io`) for malformed asset streams, `GpuUnavailable` (`Error::gpu`) when no WebGPU adapter can be acquired, and `NotSupportedYet` (`Error::not_supported(feature)`, formatting `"{feature}: not supported yet"`) in place of banned `todo!()` macros. Implementing `fmt::Display` and `std::error::Error` alongside `Serialize`/`Deserialize` lets errors travel unchanged from low-level parsers to UI banners and JSON-RPC responses.

```rust
--8<-- "laika_viewer/crates/model/src/error.rs"
```

### Step 5 · `crates/model/src/units.rs`

`units.rs` separates internal physical SI quantities (`Metres`, `VolumeM3`) from Z-up CAD boundary coordinates (`Millimetres`) using exact BIPM conversion factors (`MM_PER_METRE = 1_000.0`, `MM3_PER_M3 = 1.0e9`) and exports `MAX_ITERATIONS = 1_024` as the default numerical loop ceiling. At input boundaries, `ensure_finite` and `ensure_finite3` reject `NaN` and `±Infinity`, while `ensure_bounded_mm` enforces `|c| ≤ MAX_COORD_MM` (`1.0e10 mm`), backing `Millimetres::checked`, `Metres::checked`, and `VolumeM3::from_mm3` (which additionally rejects negative volumes `< 0.0` before scaling cubic millimetres by `10⁻⁹`).

```rust
--8<-- "laika_viewer/crates/model/src/units.rs"
```

### Step 6 · `crates/model/src/id.rs`

`id.rs` provides strongly typed `EntityId(u64)`, `LayerId(u32)`, and `CommandId(String)` identifiers. `EntityId::to_pick_slot` saturates `u64` IDs above `u32::MAX` and pairs with `EntityId::from_pick_slot` so GPU pick-buffer pixel `0` unambiguously decodes to `None`, `LayerId::DEFAULT` anchors the 0-based default layer, and `CommandId::parse` validates the 2-to-3-segment lowercase ASCII command grammar.

```rust
--8<-- "laika_viewer/crates/model/src/id.rs"
```

### Step 7 · `crates/model/src/theme.rs`

`theme.rs` defines 8-bit `Rgba8` sRGB colours (`new`, `rgb`, and `to_f32_array` normalizing `[0..=255]` into `[0.0..=1.0]` floats) and the complete `ThemeTokens` design sheet initialized by `ThemeTokens::wood_light()`. Centralizing all 22 semantic `Rgba8` colour slots—paper-white `#ffffff` panels, `#f9f9f7` viewport background, `#f5f5f5` cells, `#d2d2d2` hairlines, `#111111` primary ink, `#ffff00` selection gold, `#128ab2` hover cyan, `#c8def5` completion highlight, warm clay surfaces, crimson feature outlines, and RGB world axes—together with `corner_radius_px`, `panel_padding_px`, `item_spacing_px`, `row_height_px`, and `stroke_hairline_px` guarantees visual consistency across GPU viewports, UI docks, and vector diagram exporters, while `#[serde(default = "...")]` attributes keep older serialized theme files forward-compatible.

```rust
--8<-- "laika_viewer/crates/model/src/theme.rs"
```

## Run and observe

From `laika_viewer/`, run Clippy with warnings denied on the host target, execute the native `laika-viewer-model` unit tests via `cargo xtest`, and verify clean compilation for `wasm32-unknown-unknown`:

```sh
cargo clippy -p laika-viewer-model --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-model
cargo check -p laika-viewer-model --target wasm32-unknown-unknown
```

The test runner executes all four unit tests across `error`, `units`, `id`, and `theme`: `unfinished_feature_uses_explicit_not_supported_message`, `si_metres_and_millimetres_round_trip_and_reject_hostile_floats`, `command_id_enforces_dotted_lowercase_grammar`, and `theme_tokens_provide_high_contrast_drafting_defaults`, plus the doc-test in `crates/model/src/lib.rs`.

## Predict and try

Before running the targeted test filters below, work out quantitative predictions for three boundary cases:

1. **Worst-case squared distance and ULP spacing at `MAX_COORD_MM = 1.0e10`:** If two survey points sit at opposite corners `(-10¹⁰, -10¹⁰, -10¹⁰)` and `(+10¹⁰, +10¹⁰, +10¹⁰)` mm, what is `(dx² + dy² + dz²)`, what is `1 ULP` in `f64` versus `f32` at `10¹⁰ mm`, and what does `ensure_bounded_mm([2.0e11, 0.0, 0.0], "p")` return?
2. **Cubic-millimetre to cubic-metre conversion:** For a `240 × 240 × 4,800 mm` glulam timber column, what does `VolumeM3::from_mm3(240.0 * 240.0 * 4_800.0)` return, and how does `VolumeM3::from_mm3(-1.0)` behave?
3. **Command grammar boundaries:** Which of `"solid.block_with_hole"`, `"view.display_mode.arctic"`, `"Solid.Box"`, `"solid.2box"`, `"solid..box"`, and `"a.b.c.d"` pass `CommandId::parse`?

Run the `units` and `id` test filters to check:

```sh
cargo xtest -p laika-viewer-model -- si_metres_and_millimetres_round_trip_and_reject_hostile_floats --nocapture
cargo xtest -p laika-viewer-model -- command_id_enforces_dotted_lowercase_grammar --nocapture
```

- **Survey ceiling & ULP gap:** Corner-to-corner `(2 × 10¹⁰)² × 3 = 1.2 × 10²¹ mm² << f64::MAX`. Because `2³³ ≤ 10¹⁰ < 2³⁴`, `f64` has `1 ULP = 2^(33 - 52) = 2⁻¹⁹ mm ≈ 1.91 nm` (`524,288×` finer than `1 mm`), whereas `f32` has `1 ULP = 2^(33 - 23) = 1,024 mm`. Passing `2.0e11 mm` exceeds `MAX_COORD_MM` and returns `Err(Error { kind: ErrorKind::OutOfBounds, .. })`.
- **Timber volume:** `240 × 240 × 4,800 = 276,480,000 mm³`, which divides by `MM3_PER_M3` (`10⁹`) to `Ok(VolumeM3(0.27648))` m³, while `-1.0` returns `Err(ErrorKind::OutOfBounds)`.
- **Command IDs:** Only `"solid.block_with_hole"` (`2` segments) and `"view.display_mode.arctic"` (`3` segments) succeed. `"Solid.Box"` fails on uppercase `'S'`/`'B'`, `"solid.2box"` fails because segment `2box` starts with a digit rather than `'a'..='z'`, `"solid..box"` fails on the empty middle segment, and `"a.b.c.d"` fails the `2..=3` segment count check.

## Question and answer

**Why does `laika-viewer-model` separate internal SI `Metres` (`m`, `m³`) from CAD boundary `Millimetres` (`mm`), and why can we not simply store CAD world coordinates in `f32`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare three concrete engineering quantities: (1) a `240 × 240 × 4,800 mm` column has an unwieldy raw volume of `276,480,000 mm³` versus `0.27648 m³` in structural schedules, and camera near/far planes reason naturally in SI metres (`0.05 m` to `500 m`); (2) architects and fabricators enter cross-sections and tolerances as exact integer millimetres (`240`, `4800`); and (3) at `MAX_COORD_MM = 10¹⁰ mm` (`2³³ ≤ 10¹⁰ < 2³⁴`), IEEE-754 `f32` (`23` fraction bits) has `1 ULP = 2^(33 - 23) = 1,024 mm`, obliterating anything smaller than a metre, whereas IEEE-754 `f64` (`52` fraction bits) has `1 ULP = 2^(33 - 52) = 2⁻¹⁹ mm ≈ 1.91 nm` while keeping `(2 × 10¹⁰)² × 3 = 1.2 × 10²¹ << f64::MAX`.

    **The answer:** Using typed `Metres` and `VolumeM3` for camera optics and physical quantities alongside `f64` `Millimetres` at CAD boundaries preserves exact millimetre drafting entry, `1.91 nm` worst-case geodetic precision, and overflow-free squared distances—providing an exact `f64` reference frame from which later chapters rebase local `f32` GPU coordinates around the camera.

## Validation

Confirm before moving to [Tutorial 2](tutorial-two-geometry.md) that:

- `crates/model/Cargo.toml` depends exclusively on `serde` and inherits `[lints] workspace = true` with zero references to `laika_rs`, `wgpu`, or UI crates.
- Both native (`cargo xtest -p laika-viewer-model`) and browser (`cargo check -p laika-viewer-model --target wasm32-unknown-unknown`) targets compile without warnings, and every `ErrorKind`, unit conversion, 1-based `EntityId` pick slot, and `CommandId` parser invariant holds under unit and doc tests.
