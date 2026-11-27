# Tutorial 7 · Hostile-input gates, laika_proto .pb/.json, .obj/.xyz and .laika

## Goal

Create the `L4` `laika-viewer-io` crate (`limits`, `laika_pb`, `mesh_cloud`, and `archive`) encoding and decoding cross-language `laika_proto` `.pb`/`.json` sessions, Wavefront `.obj` meshes, `.xyz` point clouds, YAML manifests, and `.laika` project archives behind hostile-input guards.

![Dense 625-point spherical scan dome combined with an analytical BRep cylinder imported through laika-viewer-io](../screenshots/tutorials/t07.png)

## How it works

Every external byte buffer passes through `validate_bytes_len` (`<= 128 MiB`) and `validate_session` (`<= 500,000` objects, finite world `Xform` entries) before reaching `Document`. `mesh_cloud.rs` parses `.obj` and `.xyz` line-by-line with a `5,000,000`-line iteration ceiling and checks negative/out-of-range face indices without panicking. `LaikaArchive` wraps the binary `laika_proto` payload (hex-encoded so `.laika` files remain diff-friendly UTF-8 JSON) together with `OrbitCamera`, `CPlane`, `SnapConfig`, `DisplaySettings`, and custom `Layer` assignments.

![Hostile-input 128 MiB & 500k object firewall, cross-language laika_proto codecs, and .laika archive envelope](../screenshots/tutorials/explain-07-formats.png)

## Prerequisites and owned files

Requires [Tutorial 6](tutorial-six-document.md). Owns **6 files** in `crates/io/`:

1. `crates/io/Cargo.toml`
2. `crates/io/src/lib.rs`
3. `crates/io/src/limits.rs`
4. `crates/io/src/laika_pb.rs`
5. `crates/io/src/mesh_cloud.rs`
6. `crates/io/src/archive.rs`

### Compilable checkpoint slice (`Stage 07`)

Append `"crates/io"` to `[workspace].members` in `Cargo.toml` and `pub use laika_viewer_io as io;` to `src/lib.rs`.

## Core code walkthrough

### Versioned `.laika` project envelope (`crates/io/src/archive.rs:11:77`)

```rust
--8<-- "laika_viewer/crates/io/src/archive.rs:11:77"
```

`save_laika_archive` embeds `encode_session_pb(&mut doc.session)` as hex inside `LaikaArchive`, while `load_laika_archive` checks `format == "laika-viewer-project"` and `version == 1`, decodes and validates the `Session`, and restores each entity's authored name and `LayerId` by matching its persistent `Session` GUID.

## Build

### Step 1 · `crates/io/Cargo.toml` and `src/lib.rs`

Create `crates/io/Cargo.toml` and `crates/io/src/lib.rs`:

```toml
--8<-- "laika_viewer/crates/io/Cargo.toml"
```

```rust
--8<-- "laika_viewer/crates/io/src/lib.rs"
```

### Step 2 · `crates/io/src/limits.rs` and `laika_pb.rs`

Type `limits.rs` (`128 MiB` & `500k` object firewall) and `laika_pb.rs` (`.pb` and `.json` `laika_proto` wrappers):

```rust
--8<-- "laika_viewer/crates/io/src/limits.rs"
```

```rust
--8<-- "laika_viewer/crates/io/src/laika_pb.rs"
```

### Step 3 · `crates/io/src/mesh_cloud.rs`

Type `crates/io/src/mesh_cloud.rs` for bounded `.obj` and `.xyz` import/export.

```rust
--8<-- "laika_viewer/crates/io/src/mesh_cloud.rs"
```

### Step 4 · `crates/io/src/archive.rs`

Type `crates/io/src/archive.rs` for `.laika` project archives and YAML scene/stage manifests.

```rust
--8<-- "laika_viewer/crates/io/src/archive.rs"
```

## Run and observe

Compile and run all `laika-viewer-io` format & hostile-input tests:

```sh
cargo clippy -p laika-viewer-io --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-io
cargo check -p laika-viewer-io --target wasm32-unknown-unknown
```

`protobuf_and_json_round_trip_laika_session_losslessly`, `obj_parser_rejects_out_of_range_face_indices_without_panicking`, and `laika_archive_preserves_camera_layers_and_brep_solids` all pass cleanly.

## Predict and try

Predict what `import_obj_str("v 0 0 0\nv 10 0 0\nv 0 10 0\nf 1 2 99\n")` returns. Because face vertex `99` (`0`-based index `98`) exceeds `verts.len() == 3`, `import_obj_str` returns `Err(Error { kind: OutOfBounds, ... })` instead of indexing `verts[98]` and panicking.

## Question and answer

**Why does `.laika` store geometry via `laika_proto` binary bytes inside a JSON header envelope instead of inventing a separate viewer mesh format?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare what `export_document_obj` writes (tessellated triangle vertices and face indices) against what `Session::pb_dumps` writes (exact rational NURBS control points/knots, analytical BRep topology, `ElementFeature` joint polylines, and `Xform` hierarchy).

    **The answer:** `laika_proto` is shared identically across `laika_cpp`, `laika_py`, and `laika_rs`. Wrapping exact `Session` protobuf bytes inside `.laika` preserves 100% of analytical kernel entities across C++, Python, and Rust while adding pure viewer metadata (`OrbitCamera`, `CPlane`, `DisplaySettings`, and `Layer` colours).

## Validation

Verified via `cargo clippy -p laika-viewer-io -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-io` (`3/3` passed), `cargo check -p laika-viewer-io --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 07`).
