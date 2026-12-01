# Tutorial 7 · Hostile-input gates, Potree 2.0 octrees, .ply/.xyz/.obj and .laika

## Goal

Create the `L4` `laika-viewer-io` crate (`limits`, `laika_pb`, `potree`, `ply`, `mesh_cloud`, `archive`, and `manifest`) encoding and decoding cross-language `laika_proto` `.pb`/`.pb.gz`/`.json` sessions, `#session=<base64>` Python bridge URLs, **Potree 2.0 octrees (`metadata.json` + `hierarchy.bin` + `octree.bin`)**, Stanford `.ply` (ASCII & binary little-endian), RGB+normal `.xyz` point clouds, Wavefront `.obj` meshes, YAML scene manifests (`view_floor.yaml`), and `.laika` project archives behind hostile-input guards.

![Dense ribbed RGB Potree/LOD PointCloud dome shaded with sky-safe Reverse-Z Eye-Dome Lighting above a perforated BRep plinth in flat unlit CAD colour](../screenshots/tutorials/t07.png)

## How it works

Every external byte buffer passes through `validate_bytes_len` (`<= 128 MiB`) and `validate_session` (`<= 500,000` objects, finite world `Xform` entries) before reaching `Document`:

- **Potree 2.0 Octrees on Desktop & Web (`potree.rs`, `lib.rs`):** `decode_potree2` parses `metadata.json` (`scale`, `offset`, `spacing`, `boundingBox`, `hierarchy.firstChunkSize`, `attributes`), walks `22`-byte little-endian records in `hierarchy.bin` (`[u8 node_type, u8 child_mask, u32 num_points, u64 byte_offset, u64 byte_size]`) including `node_type == 2` proxy sub-chunks with a `BTreeSet<u64>` cycle guard, unpacks quantized `int32` positions $\mathbf{p}_{\text{mm}} = (\mathbf{q} \odot \mathbf{s} + \mathbf{o}) \times 1000$ and LAS `uint16` / `uint8` RGB from `octree.bin`, and constructs a `laika_rs::PointCloud` with full `lod_*` octree arrays ready for our `session_viewer` Potree splat + EDL shader! On **standalone desktop**, `load_potree_path` / `open_document_path` accepts either a Potree directory or `metadata.json` directly from disk; on **browser WebGPU**, `import_byte_batch` pairs in-memory `(metadata.json, hierarchy.bin, octree.bin)` buffers from multi-file drag-and-drop, `<input type="file" multiple>`, or sibling HTTP `fetch` (`potree2_sibling_paths`).
- **Stanford `.ply` & RGB `.xyz` (`ply.rs`, `mesh_cloud.rs`):** `import_ply_bytes` decodes both `format ascii 1.0` and `format binary_little_endian 1.0` clouds (auto-skipping trailing `element face` mesh blocks) while `import_xyz_str` parses `x y z [r g b [nx ny nz]]` (`0..1` float or `0..255` byte RGB), building a contiguous `SpatialOctree` (`build_default_lod`) automatically.
- **Wavefront `.obj` & `.laika` Archives (`mesh_cloud.rs`, `archive.rs`):** `import_obj_str` resolves valid negative relative Wavefront indices while rejecting `0` and out-of-bounds indices without panicking; `LaikaArchive` wraps exact `laika_proto` session bytes (hex-encoded inside diff-friendly UTF-8 JSON) alongside `OrbitCamera`, `CPlane`, `DisplaySettings`, and `Layer` assignments.

![Hostile-input 128 MiB firewall, Potree 2.0 22-byte hierarchy.bin + octree.bin & .ply/.xyz codecs, and .laika archive envelope](../screenshots/tutorials/explain-07-formats.png)

## Prerequisites and owned files

Requires [Tutorial 6](tutorial-six-document.md). Owns **9 files** in `crates/io/` (every file `<= 280` lines):

1. `crates/io/Cargo.toml`
2. `crates/io/src/lib.rs`
3. `crates/io/src/limits.rs`
4. `crates/io/src/laika_pb.rs`
5. `crates/io/src/potree.rs`
6. `crates/io/src/ply.rs`
7. `crates/io/src/mesh_cloud.rs`
8. `crates/io/src/archive.rs`
9. `crates/io/src/manifest.rs`

### Append-only checkpoint slice (`Stage 07`)

Append `flate2`, `serde_json`, `serde_yaml_ng`, and `laika-viewer-io` to root `Cargo.toml` and append `pub use laika_viewer_io as io;` to `src/lib.rs`:

```toml
# Append to [workspace].members in Cargo.toml:
    "crates/io",

# Append to [workspace.dependencies]:
laika-viewer-io = { path = "crates/io" }
flate2 = "1"
serde_json = { version = "1.0", features = ["float_roundtrip"] }
serde_yaml_ng = "0.10"

# Append to [dependencies]:
laika-viewer-io.workspace = true
```

```rust
// Append to src/lib.rs:
pub use laika_viewer_io as io;
```

## Core code walkthrough

### Potree 2.0 `22`-byte `hierarchy.bin` BFS & `octree.bin` dequantizer (`crates/io/src/potree.rs:159:224`)

```rust
--8<-- "laika_viewer/crates/io/src/potree.rs:159:224"
```

Each `22`-byte record in `hierarchy.bin` carries `node_type` (`0` = inner, `1` = leaf, `2` = proxy chunk pointer), an 8-bit `child_mask` (`bit o` steps `+X` on `o & 4`, `+Y` on `o & 2`, `+Z` on `o & 1`), `num_points`, `byte_offset`, and `byte_size`. `decode_potree2` guards proxy offsets with `seen: BTreeSet<u64>`, checks `byte_size == num_points * bpp`, dequantizes `int32` coordinates into guarded CAD millimetres, normalizes `16`-bit LAS RGB (`v >> 8` when channels exceed `255`), and populates `ProtoCloud`'s `lod_min`, `lod_size`, `lod_spacing`, `lod_level`, `lod_first`, `lod_count`, and compacted `8`-slot `lod_children` in one pass!

### Versioned `.laika` project envelope (`crates/io/src/archive.rs:13:88`)

```rust
--8<-- "laika_viewer/crates/io/src/archive.rs:13:88"
```

`save_laika_archive` embeds `encode_session_pb(&mut doc.session)` as hex inside `LaikaArchive`, while `load_laika_archive` checks `format == "laika-viewer-project"` and `version == 1`, decodes and validates the `Session`, and restores each entity's authored name and `LayerId` by matching its persistent `Session` GUID.

## Build

### Step 1 · `crates/io/Cargo.toml`

- **What you're building:** `L4` IO crate manifest linking `model`, `geometry`, `render`, `doc`, `laika_rs`, `serde`, `serde_json` (`float_roundtrip`), `flate2`, and `serde_yaml_ng`.
- **Key invariant:** Every core byte/string parser operates on `&[u8]` or `&str` so WebAssembly `fetch` / drag-and-drop and native `#[cfg(not(target_arch = "wasm32"))]` path helpers share `100%` of the decoding logic!
- **Watch out for:** Enable `serde_json`'s `float_roundtrip` feature so `f64` camera targets and millimetre coordinates serialize with exact Ryu precision.

```toml
--8<-- "laika_viewer/crates/io/Cargo.toml"
```

### Step 2 · `crates/io/src/lib.rs`

- **What you're building:** Public API surface re-exporting `.laika` archives, YAML manifest loaders, `.pb`/`.json` `laika_proto` codecs, Potree 2.0 octree decoders (`decode_potree2`, `load_potree2_with`, `load_potree_path`, `potree2_sibling_paths`), `.ply` & `.obj`/`.xyz` converters, `limits`, and `import_byte_batch` (which pairs Potree 2.0 `metadata.json` + `hierarchy.bin` + `octree.bin` buffers in memory for Web drag-and-drop and multi-file pickers).
- **Key invariant:** Every public import function returns `laika_viewer_model::Result<...>` after passing hostile-input checks, sharing `100%` of the byte-level decoders between standalone desktop and `wasm32`.
- **Watch out for:** Skip standalone `.bin` entries inside `import_byte_batch` whenever a sibling `metadata.json` is present in the same batch so `hierarchy.bin` and `octree.bin` are consumed exclusively by `load_potree2_with`.

```rust
--8<-- "laika_viewer/crates/io/src/lib.rs"
```

### Step 3 · `crates/io/src/limits.rs`

- **What you're building:** Hostile-input firewall (`MAX_FILE_BYTES = 128 MiB`, `MAX_SCENE_OBJECTS = 500_000`) plus `validate_session`.
- **Key invariant:** `validate_session` inspects every entry in `session.world_xforms()` and rejects `NaN`/`Inf` matrices *before* any vertex reaches GPU rebasing.
- **Watch out for:** Check `bytes.len() > MAX_FILE_BYTES` *before* allocating UTF-8 strings or protobuf decode buffers!

```rust
--8<-- "laika_viewer/crates/io/src/limits.rs"
```

### Step 4 · `crates/io/src/laika_pb.rs`

- **What you're building:** Lossless `laika_proto` binary (`.pb` & bounded `flate2` `.pb.gz` decompression), canonical JSON (`.json`), and pure-Rust `#session=<base64>` URL-fragment codecs (`encode_session_pb`, `decode_session_pb`, `decode_hash_session`).
- **Key invariant:** `unpack_gzip_if_needed` caps inflated streams at `MAX_FILE_BYTES + 1` via `Read::take` before `Session::pb_loads`, defeating zip-bomb payloads while unpacking stored-gzip `.pb` / `.pb.gz` assets transparently on both native and `wasm32`.
- **Watch out for:** Run `validate_session(&session)` immediately after both `pb_loads` and `jsonload`.

```rust
--8<-- "laika_viewer/crates/io/src/laika_pb.rs"
```

### Step 5 · `crates/io/src/potree.rs`

- **What you're building:** Bounded Potree 2.0 (`metadata.json` + `hierarchy.bin` + `octree.bin`) octree decoder (`PotreeOptions`, `PotreeMetadata`, `decode_potree2`, `load_potree2_with`, `load_potree_path`) and `build_default_lod`.
- **Key invariant:** Validates every `22`-byte hierarchy record, guards `node_type == 2` proxy sub-chunks against cycles, checks `octree.bin` byte ranges before reading, and transfers all octree `lod_*` arrays directly into `PointCloud::from_proto`.
- **Watch out for:** Potree 2.0 `octant` bit order uses `(o & 4) -> +X`, `(o & 2) -> +Y`, `(o & 1) -> +Z`, and LAS `uint16` RGB channels (`0..65535`) shift right by `8` bits when `max > 255`.

```rust
--8<-- "laika_viewer/crates/io/src/potree.rs"
```

### Step 6 · `crates/io/src/ply.rs`

- **What you're building:** Bounded Stanford `.ply` point-cloud importer (`import_ply_bytes`) supporting both `format ascii 1.0` and `format binary_little_endian 1.0` across all 8 PLY scalar types (`char`/`uchar`..`float`/`double`), RGB, and normals.
- **Key invariant:** Caps header scanning and vertex count (`<= 5,000,000`), ignores trailing `element face` sections cleanly so hybrid mesh/scan `.ply` files load without error, sets `point_size = 3.0`, and builds a default `SpatialOctree` LOD.
- **Watch out for:** Return `Error::not_supported` cleanly on `binary_big_endian` headers instead of misreading coordinates.

```rust
--8<-- "laika_viewer/crates/io/src/ply.rs"
```

### Step 7 · `crates/io/src/mesh_cloud.rs`

- **What you're building:** Bounded Wavefront `.obj` mesh importer/exporter and enhanced `x y z [r g b [nx ny nz]]` `.xyz` `PointCloud` importer/exporter.
- **Key invariant:** `import_obj_str` resolves valid negative relative indices (`verts.len() + idx`) while rejecting `0` and out-of-range indices with `Error::out_of_bounds`, and `import_xyz_str` auto-detects unit `0.0..=1.0` float RGB vs `0..=255` byte RGB and builds octree LOD.
- **Watch out for:** `export_document_obj` transforms each extracted vertex by `xform` into world millimetres so exported `.obj` assemblies preserve exact layout in Rhino/Blender.

```rust
--8<-- "laika_viewer/crates/io/src/mesh_cloud.rs"
```

### Step 8 · `crates/io/src/archive.rs`

- **What you're building:** Versioned `.laika` project archive (`save_laika_archive`, `load_laika_archive`), `SceneManifest` (`parse_scene_manifest`), and `StageSlideSummary` (`parse_stage_deck_summary`) YAML parsers.
- **Key invariant:** Hex-encoding `session_pb` inside UTF-8 JSON keeps `.laika` files human-inspectable in Git diffs while preserving bit-exact `BRep`, rational `NURBS`, and `PointCloud` octrees.
- **Watch out for:** Reject odd-length or non-hex `session_pb_hex` strings cleanly in `decode_hex` without `unwrap()`.

```rust
--8<-- "laika_viewer/crates/io/src/archive.rs"
```

### Step 9 · `crates/io/src/manifest.rs`

- **What you're building:** YAML/JSON scene manifest assembly (`LoadedScene`, `ManifestItem` with `point_size` override, `load_manifest_with`, `load_scene_manifest_path` — verified against the `654`-object connected Wood C++ `assets/scenes/view_floor.yaml` assembly) plus multi-format `open_document_bytes`, `import_into_document_bytes`, `open_document_path`, and `import_into_document_path` supporting `.laika`, `.yaml`, Potree directories / `metadata.json`, `.ply`, `.xyz`, `.obj`, `.pb`/`.pb.gz`, and `.json`.
- **Key invariant:** `load_manifest_with` resolves item `xform` (`16` affine `f64`s) or `at` (`[dx, dy, dz]`) placements, applies optional per-cloud `point_size`, and grafts every `.pb`/`.json`/Potree/`.ply`/`.xyz` item into one unified `Session`, while `load_scene_manifest_path` rejects `..` and root-escaping item paths.
- **Watch out for:** `import_into_document_bytes` and `import_into_document_path` append into `doc.active_layer` via `Document::append_session` without clearing existing scene geometry!

```rust
--8<-- "laika_viewer/crates/io/src/manifest.rs"
```

## Run and observe

Compile, lint, check `wasm32`, and run all `7` `laika-viewer-io` format, Potree 2.0 octree, `.ply`/`.xyz`, and hostile-input tests:

```sh
cargo clippy -p laika-viewer-io --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-io -- --nocapture
cargo check -p laika-viewer-io --target wasm32-unknown-unknown
```

All `7` unit tests (`decodes_potree2_proxy_octree_mm_rgb_and_rejects_bad_offsets`, `imports_ascii_and_binary_le_ply_with_rgb_normals_and_trailing_faces`, `xyz_parser_decodes_unit_and_byte_rgb_normals_and_builds_lod`, `obj_parser_rejects_out_of_range_face_indices_without_panicking`, `protobuf_gzip_json_and_hash_session_round_trip_losslessly`, `laika_archive_preserves_camera_layers_and_brep_solids`, and `loads_native_view_floor_yaml_manifest_and_places_items`) pass cleanly!

## Predict and try

1. **Potree 2.0 dequantization & LAS `uint16` RGB:** Suppose `metadata.json` declares `scale = [0.001, 0.001, 0.001]`, `offset = [-2.0, 1.0, 0.5]` (in SI metres, `unit_scale = 1000.0` mm/m), and a root point in `octree.bin` stores quantized `int32` `[2500, -1000, 500]` and `uint16` RGB `[65280, 32768, 0]`:
   - Millimetre coordinates: $([2500, -1000, 500] \times 0.001 + [-2.0, 1.0, 0.5]) \times 1000 = \mathbf{[500.0, 0.0, 1000.0]\,\text{mm}}$.
   - 8-bit RGB (`v >> 8` because `65280 > 255`): **`[255, 128, 0]`**!
2. **Verify Potree 2.0 proxy chunks & hostile offset rejection directly:**

```sh
cargo xtest -p laika-viewer-io -- decodes_potree2_proxy_octree_mm_rgb_and_rejects_bad_offsets --nocapture
cargo xtest -p laika-viewer-io -- imports_ascii_and_binary_le_ply --nocapture
```

## Question and answer

**Why does `.laika` store geometry via `laika_proto` binary bytes inside a JSON header envelope instead of inventing a separate viewer mesh format?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare what `export_document_obj` writes (tessellated triangle vertices and face indices) against what `Session::pb_dumps` writes (exact rational NURBS control points/knots, analytical BRep topology, `PointCloud` octree `lod_*` arrays, `ElementFeature` joint polylines, and `Xform` hierarchy).

    **The answer:** `laika_proto` is shared identically across `laika_cpp`, `laika_py`, and `laika_rs`. Wrapping exact `Session` protobuf bytes inside `.laika` preserves `100%` of analytical kernel entities and Potree LOD octrees across C++, Python, and Rust while adding pure viewer metadata (`OrbitCamera`, `CPlane`, `DisplaySettings`, and `Layer` colours).

## Validation

Verified via `cargo clippy -p laika-viewer-io -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-io` (`7/7` passed), `cargo check -p laika-viewer-io --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 07`).
