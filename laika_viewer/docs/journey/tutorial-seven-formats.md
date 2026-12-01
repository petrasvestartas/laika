# Tutorial 7 · Hostile-input gates, laika_proto .pb/.json, .obj/.xyz and .laika

## Goal

Create the `L4` `laika-viewer-io` crate (`limits`, `laika_pb`, `mesh_cloud`, `archive`, and `manifest`) encoding and decoding cross-language `laika_proto` `.pb`/`.pb.gz`/`.json` sessions, `#session=<base64>` Python bridge URLs, Wavefront `.obj` meshes, `.xyz` point clouds, YAML scene manifests (`view_floor.yaml`), and `.laika` project archives behind hostile-input guards.

![Lit spherical survey PointCloud scan dome suspended over a perforated BRep plinth and analytical BRep cone](../screenshots/tutorials/t07.png)

## How it works

Every external byte buffer passes through `validate_bytes_len` (`<= 128 MiB`) and `validate_session` (`<= 500,000` objects, finite world `Xform` entries) before reaching `Document`. `mesh_cloud.rs` parses `.obj` and `.xyz` line-by-line with a `5,000,000`-line iteration ceiling and checks negative/out-of-range face indices without panicking. `LaikaArchive` wraps the binary `laika_proto` payload (hex-encoded so `.laika` files remain diff-friendly UTF-8 JSON) together with `OrbitCamera`, `CPlane`, `SnapConfig`, `DisplaySettings`, and custom `Layer` assignments.

![Hostile-input 128 MiB & 500k object firewall, cross-language laika_proto codecs, and .laika archive envelope](../screenshots/tutorials/explain-07-formats.png)

## Prerequisites and owned files

Requires [Tutorial 6](tutorial-six-document.md). Owns **7 files** in `crates/io/` (every file `<= 272` lines):

1. `crates/io/Cargo.toml`
2. `crates/io/src/lib.rs`
3. `crates/io/src/limits.rs`
4. `crates/io/src/laika_pb.rs`
5. `crates/io/src/mesh_cloud.rs`
6. `crates/io/src/archive.rs`
7. `crates/io/src/manifest.rs`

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

### Versioned `.laika` project envelope (`crates/io/src/archive.rs:13:88`)

```rust
--8<-- "laika_viewer/crates/io/src/archive.rs:13:88"
```

`save_laika_archive` embeds `encode_session_pb(&mut doc.session)` as hex inside `LaikaArchive`, while `load_laika_archive` checks `format == "laika-viewer-project"` and `version == 1`, decodes and validates the `Session`, and restores each entity's authored name and `LayerId` by matching its persistent `Session` GUID.

## Build

### Step 1 · `crates/io/Cargo.toml`

- **What you're building:** `L4` IO crate manifest linking `model`, `geometry`, `render`, `doc`, `laika_rs`, `serde`, `serde_json` (`float_roundtrip`), and `serde_yaml_ng`.
- **Key invariant:** Zero filesystem `std::fs` calls inside `crates/io`—every encoder/decoder operates on `&[u8]` or `&str` so WebAssembly drag-and-drop and native CLI share `100%` of the code!
- **Watch out for:** Enable `serde_json`'s `float_roundtrip` feature so `f64` camera targets and millimetre coordinates serialize with exact Grisu/Ryu precision.

```toml
--8<-- "laika_viewer/crates/io/Cargo.toml"
```

### Step 2 · `crates/io/src/lib.rs`

- **What you're building:** Public API surface re-exporting `.laika` archives, YAML manifest loaders, `.pb`/`.json` `laika_proto` codecs, `.obj`/`.xyz` converters, and `limits`.
- **Key invariant:** Every public import function returns `laika_viewer_model::Result<...>` after passing hostile-input checks.
- **Watch out for:** Keep `limits` public so `apps` and `mcp` callers can inspect `MAX_FILE_BYTES` (`128 MiB`) directly.

```rust
--8<-- "laika_viewer/crates/io/src/lib.rs"
```

### Step 3 · `crates/io/src/limits.rs`

- **What you're building:** Hostile-input firewall (`MAX_FILE_BYTES = 128 MiB`, `MAX_SESSION_OBJECTS = 500_000`, `MAX_TEXT_LINES = 5_000_000`) plus `validate_session`.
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

### Step 5 · `crates/io/src/mesh_cloud.rs`

- **What you're building:** Bounded Wavefront `.obj` mesh importer/exporter and `.xyz` `PointCloud` importer/exporter.
- **Key invariant:** `import_obj_str` rejects negative (`<= 0`) and out-of-range (`> verts.len()`) `1`-based OBJ face indices with `Error::out_of_bounds` instead of panicking on `verts[idx]`.
- **Watch out for:** `export_document_obj` transforms each extracted vertex by `xform` into world millimetres so exported `.obj` assemblies preserve exact layout in Rhino/Blender.

```rust
--8<-- "laika_viewer/crates/io/src/mesh_cloud.rs"
```

### Step 6 · `crates/io/src/archive.rs`

- **What you're building:** Versioned `.laika` project archive (`save_laika_archive`, `load_laika_archive`), `SceneManifest` (`parse_scene_manifest`), and `StageSlideSummary` (`parse_stage_deck_summary`) YAML parsers.
- **Key invariant:** Hex-encoding `session_pb` inside UTF-8 JSON keeps `.laika` files human-inspectable in Git diffs while preserving bit-exact `BRep` and rational `NURBS` weights.
- **Watch out for:** Reject odd-length or non-hex `session_pb_hex` strings cleanly in `decode_hex` without `unwrap()`.

```rust
--8<-- "laika_viewer/crates/io/src/archive.rs"
```

### Step 7 · `crates/io/src/manifest.rs`

- **What you're building:** YAML/JSON scene manifest assembly (`LoadedScene`, `ManifestItem`, `load_manifest_with`, `load_scene_manifest_path` — verified against the `654`-object connected Wood C++ `assets/scenes/view_floor.yaml` + `view_floor.pb` assembly with `quarter_0..3`, `oculus`, `#AD8D68` wedges, cross-lapped column plates, and Ø8/Ø4 pins) plus multi-format `open_document_bytes`, `import_into_document_bytes`, and `open_document_path`.
- **Key invariant:** `load_manifest_with` resolves item `xform` (`16` affine `f64`s) or `at` (`[dx, dy, dz]`) placements onto each item's root children and grafts every `.pb`/`.pb.gz`/`.json` item into one unified `Session`, while `load_scene_manifest_path` rejects `..` and root-escaping item paths.
- **Watch out for:** `import_into_document_bytes` appends into `doc.active_layer` via `Document::append_session` without clearing existing scene geometry!

```rust
--8<-- "laika_viewer/crates/io/src/manifest.rs"
```

## Run and observe

Compile and run all `laika-viewer-io` format & hostile-input tests:

```sh
cargo clippy -p laika-viewer-io --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-io
cargo check -p laika-viewer-io --target wasm32-unknown-unknown
```

All `3` unit tests (`protobuf_and_json_round_trip_laika_session_losslessly`, `obj_parser_rejects_out_of_range_face_indices_without_panicking`, and `laika_archive_preserves_camera_layers_and_brep_solids`) pass cleanly.

## Predict and try

Predict what `import_obj_str("v 0 0 0\nv 10 0 0\nv 0 10 0\nf 1 -1 99\n")` returns, then run the hostile-OBJ test directly:

```sh
cargo xtest -p laika-viewer-io -- obj_parser_rejects_out_of_range --nocapture
```

Both `-1` (negative index) and `99` (`> 3` vertices) fail `mesh_cloud.rs`'s bounds gate, returning `Err(Error { kind: OutOfBounds, ... })` with zero allocation spikes or panics. Try round-tripping a `BRep::create_block_with_hole(200.0, 200.0, 80.0, 50.0)` inside `archive::tests` and verify `doc2.records[0].kind == "BRep"`!

## Question and answer

**Why does `.laika` store geometry via `laika_proto` binary bytes inside a JSON header envelope instead of inventing a separate viewer mesh format?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare what `export_document_obj` writes (tessellated triangle vertices and face indices) against what `Session::pb_dumps` writes (exact rational NURBS control points/knots, analytical BRep topology, `ElementFeature` joint polylines, and `Xform` hierarchy).

    **The answer:** `laika_proto` is shared identically across `laika_cpp`, `laika_py`, and `laika_rs`. Wrapping exact `Session` protobuf bytes inside `.laika` preserves `100%` of analytical kernel entities across C++, Python, and Rust while adding pure viewer metadata (`OrbitCamera`, `CPlane`, `DisplaySettings`, and `Layer` colours).

## Validation

Verified via `cargo clippy -p laika-viewer-io -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-io` (`3/3` passed), `cargo check -p laika-viewer-io --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 07`).
