# Tutorial 7 · Hostile-Input Gates, Potree 2.0 Octrees, PLY/OBJ/XYZ, and .laika Archives

## Goal

Build `laika-viewer-io` (`L4`) to parse and serialize `laika_proto` `.pb`/`.pb.gz`/`.json` sessions, `#session=` URLs, Potree 2.0 octrees (`metadata.json`, `hierarchy.bin`, `octree.bin`), `.ply`, `.obj`, and `.xyz` files, YAML manifests, and `.laika` archives under `128 MiB` input caps.

![Dense ribbed RGB Potree/LOD PointCloud dome shaded with sky-safe Reverse-Z Eye-Dome Lighting above a perforated BRep plinth in flat unlit CAD colour](../screenshots/tutorials/t07.png)

## How it works

`laika-viewer-io` validates untrusted `&[u8]` and `&str` buffers on desktop and `wasm32` before geometry enters `Document`:

- `limits.rs` enforces `MAX_FILE_BYTES = 128 MiB` and `MAX_SCENE_OBJECTS = 500,000`, checking every scalar in `session.world_xforms()` for finiteness within `10 × MAX_COORD_MM`.
- `laika_pb.rs` caps `.pb.gz` decompression via `GzDecoder::new(bytes).take(MAX_FILE_BYTES as u64 + 1)`, repairs missing root `TreeNode`s in `ensure_session_tree`, and decodes `#session=<base64>` URL fragments.
- `potree_meta.rs` parses `PotreeMetadata` (`metadata.json`) into `PotreeLayout::from_metadata` (`1..=4,096 B` point stride, position/color/normal offsets) and builds `4,096`-point-leaf octree LODs in `build_default_lod`.
- `potree.rs` walks `22`-byte records in `hierarchy.bin` via `HierarchyChunk` and `HierarchySlot` queues, guards proxy `node_type == 2` chunks against cycles, and dequantizes `octree.bin` into `ProtoCloud` in `decode_potree2`.
- `ply.rs` parses ASCII and `binary_little_endian 1.0` `.ply` headers (`≤ 1,024` lines, `≤ 5,000,000` vertices) across `8` scalar types and slices exact `nv * stride` vertex blocks ahead of trailing `element face` sections.
- `mesh_cloud.rs` imports and exports Wavefront `.obj` meshes (resolving 1-based positive and negative relative ring indices) and ASCII `.xyz` point clouds.
- `archive.rs` packs hex-encoded `laika_proto` bytes and viewer state (`OrbitCamera`, `CPlane`, `DisplaySettings`, `Layer`s, `EntityRecord`s) into JSON `.laika` project archives.
- `manifest.rs` validates affine 4×4 `ManifestItem::placement` matrices, blocks `..` and root path traversal on disk loads, and merges multi-file YAML scenes via `Session::graft`.
- `lib.rs` re-exports all codecs and pairs `(metadata.json, hierarchy.bin, octree.bin)` in memory during multi-file drops in `import_byte_batch`.

## Prerequisites and owned files

Requires [Tutorial 6](tutorial-six-document.md). Owns **10 files** in `crates/io/`:

1. `crates/io/Cargo.toml`
2. `crates/io/src/lib.rs`
3. `crates/io/src/limits.rs`
4. `crates/io/src/laika_pb.rs`
5. `crates/io/src/potree_meta.rs`
6. `crates/io/src/potree.rs`
7. `crates/io/src/ply.rs`
8. `crates/io/src/mesh_cloud.rs`
9. `crates/io/src/archive.rs`
10. `crates/io/src/manifest.rs`

### Append-only checkpoint slice (`Stage 07`)

Append `flate2`, `serde_json`, `serde_yaml_ng`, and `laika-viewer-io` to root `Cargo.toml` and `src/lib.rs`:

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

### Bounded `.pb.gz` zip-bomb firewall and `#session=` URL codecs (`crates/io/src/laika_pb.rs:16:40`)

```rust
--8<-- "laika_viewer/crates/io/src/laika_pb.rs:16:40"
```

`unpack_gzip_if_needed` checks input length, returns `Cow::Borrowed(bytes)` when gzip magic `[0x1f, 0x8b]` is absent, and caps `GzDecoder` with `take((MAX_FILE_BYTES as u64).saturating_add(1))` so zip bombs fail `validate_bytes_len` at `128 MiB + 1` byte. `decode_session_pb` and `decode_session_json` attach orphan GUIDs under a root `TreeNode` in `ensure_session_tree` before running `validate_session`. `decode_hash_session` (`laika_pb.rs:102:190`) unescapes `%XX` bytes and decodes standard `+/` or URL-safe `-_` Base64 into `decode_session_pb`.

### Potree 2.0 layout, `22`-byte `hierarchy.bin` BFS, and `octree.bin` dequantizer (`crates/io/src/potree_meta.rs:107:202`, `crates/io/src/potree.rs:60:222`)

![3D Potree 2.0 octree child_mask subdivision and 22-byte hierarchy.bin proxy BFS decoder](../screenshots/tutorials/explain-07-formats.png)

```rust
--8<-- "laika_viewer/crates/io/src/potree_meta.rs:107:202"
```

```rust
--8<-- "laika_viewer/crates/io/src/potree.rs:60:222"
```

- `PotreeLayout::from_metadata` rejects non-`"DEFAULT"` compressed encodings, scales `bounding_box` by `unit_scale`, and accumulates `stride` (`1..=4,096 B`) across `position` (`Int32`, `Float32`, `Float64`), `rgb`/`rgba` (`uint16` or `uint8`), and `normal` (`Float32` or `Int8Unit`).
- `decode_potree2` parses `metadata_json` and traverses `hierarchy` in `HierarchyChunk` breadth-first order; each `RECORD_BYTES = 22` little-endian record unpacks `node_type = rec[0]`, `child_mask = rec[1]`, `point_count` (`u32`, `rec[2..6]`), `byte_offset` (`u64`, `rec[6..14]`), and `byte_size` (`u64`, `rec[14..22]`).
- Proxy records (`node_type == 2`) verify `checked_slice(hierarchy, byte_offset, byte_size, RECORD_BYTES)` and insert `byte_offset` into `visited_chunks` (`BTreeSet` seeded with `0`) to reject cyclic chunk pointers before pushing a child `HierarchyChunk`.
- Geometry nodes (`node_type ≤ 1`) enforce `byte_size == point_count * layout.stride`, read `octree`, map coordinates to millimetres via `(raw_pos[k] * pos_scale[k] + layout.offset[k]) * unit_scale`, normalize `uint16` RGB with `*chan >>= 8` when `saw_high_u16_color` is set, and queue child `HierarchySlot`s at `+half` along `X`/`Y`/`Z` for each set bit `octant & (4 >> k)` of `child_mask`.

### Interleaved `.ply` stride parser and `Session::graft` manifests (`crates/io/src/ply.rs:14:192`, `crates/io/src/manifest.rs:39:132`)

![Interleaved binary-LE .ply vertex stride, .obj signed ring indexing, and ManifestItem Session::graft assembly](../screenshots/tutorials/explain-07-ply-obj-manifest.png)

```rust
--8<-- "laika_viewer/crates/io/src/ply.rs:14:192"
```

`import_ply_bytes` scans up to `1,024` header lines, binds known `ROLES` (`x..z`, `nx..nz`, `red..alpha`) across all `8` PLY scalar widths (`1`, `2`, `4`, or `8 B`), and flips `in_vert = false` when trailing `element face` lines appear. In `binary_little_endian 1.0` mode, `body.get(..nv.checked_mul(stride)?)` slices the exact vertex block ahead of any face indices.

```rust
--8<-- "laika_viewer/crates/io/src/manifest.rs:39:132"
```

`ManifestItem::placement` validates finite 3-component `at` translations or affine 16-scalar column-major `xform` matrices (`[m[3], m[7], m[11], m[15] - 1.0] == [0.0; 4]`). `load_manifest_with` (`≤ 4 MiB` YAML, `≤ 100,000` items) decodes each `.pb`/`.pb.gz`, `.json`, Potree `metadata.json`, `.ply`, or `.xyz` item, left-multiplies `xf` onto top-level root children, and merges parts via `Session::graft`.

## Build

### Step 1 · `crates/io/Cargo.toml`

Declare the `L4` `laika-viewer-io` manifest linking `flate2`, `model`, `geometry`, `render`, `doc`, `laika_rs`, `serde`, `serde_json`, and `serde_yaml_ng`.

```toml
--8<-- "laika_viewer/crates/io/Cargo.toml"
```

### Step 2 · `crates/io/src/lib.rs`

Re-export all format codecs and pair Potree `metadata.json`, `hierarchy.bin`, and `octree.bin` buffers in `import_byte_batch`.

```rust
--8<-- "laika_viewer/crates/io/src/lib.rs"
```

### Step 3 · `crates/io/src/limits.rs`

Enforce `MAX_FILE_BYTES = 128 MiB`, `MAX_SCENE_OBJECTS = 500,000`, and finite bounded `world_xforms` in `validate_bytes_len` and `validate_session`.

```rust
--8<-- "laika_viewer/crates/io/src/limits.rs"
```

### Step 4 · `crates/io/src/laika_pb.rs`

Encode and decode `.pb`, `.pb.gz` (`take(MAX_FILE_BYTES + 1)`), `.json`, and `#session=<base64>` sessions with root `TreeNode` repair.

```rust
--8<-- "laika_viewer/crates/io/src/laika_pb.rs"
```

### Step 5 · `crates/io/src/potree_meta.rs`

Define `PotreeOptions` and `PotreeMetadata`, build `PotreeLayout::from_metadata` point strides, resolve sibling `.bin` paths, and construct default octree LODs in `build_default_lod`.

```rust
--8<-- "laika_viewer/crates/io/src/potree_meta.rs"
```

### Step 6 · `crates/io/src/potree.rs`

Decode `22`-byte `hierarchy.bin` chunks and `octree.bin` point records into `PointCloud` LOD arrays in `decode_potree2`, `load_potree2_with`, and `load_potree_path`.

```rust
--8<-- "laika_viewer/crates/io/src/potree.rs"
```

### Step 7 · `crates/io/src/ply.rs`

Import ASCII and `binary_little_endian 1.0` `.ply` point clouds (`≤ 5,000,000` vertices) with scaled RGB, normalized normals, and default octree LODs.

```rust
--8<-- "laika_viewer/crates/io/src/ply.rs"
```

### Step 8 · `crates/io/src/mesh_cloud.rs`

Import and export Wavefront `.obj` meshes (1-based positive and negative ring indices, world-transformed vertex offsets) and ASCII `.xyz` point clouds.

```rust
--8<-- "laika_viewer/crates/io/src/mesh_cloud.rs"
```

### Step 9 · `crates/io/src/archive.rs`

Serialize and restore `.laika` JSON project archives containing hex-encoded `laika_proto` session bytes, camera, `CPlane`, `DisplaySettings`, layers, and `EntityRecord`s.

```rust
--8<-- "laika_viewer/crates/io/src/archive.rs"
```

### Step 10 · `crates/io/src/manifest.rs`

Assemble multi-file YAML scene manifests via `Session::graft` (blocking `..` path traversal on disk) and dispatch `open_document_*` and `import_into_document_*`.

```rust
--8<-- "laika_viewer/crates/io/src/manifest.rs"
```

## Run and observe

Lint `laika-viewer-io`, run all `7` format and hostile-input unit tests, and check `wasm32` compilation:

```sh
cargo clippy -p laika-viewer-io --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-io -- --nocapture
cargo check -p laika-viewer-io --target wasm32-unknown-unknown
```

All `7` tests verify Potree 2.0 `node_type == 2` proxy octrees, `.ply` trailing face blocks, `.xyz` clouds, `.obj` ring bounds, `.pb`/`.pb.gz`/`.json`/`#session=` round-trips, `.laika` archives, and `assets/scenes/view_floor.yaml`.

## Predict and try

Work out two binary decoding results from `potree.rs` and `ply.rs`:

1. **Potree 2.0 octant bitmask and `uint16` RGB:** Given `offset = [1.0, 2.0, 3.0]`, `scale = [0.001, 0.001, 0.001]`, `boundingBox.min = [1.0, 2.0, 3.0]`, `boundingBox.max = [3.0, 4.0, 5.0]`, `unit_scale = 1000.0`, and root `child_mask = 0x80` (`octant = 7`, `half = 1000 mm`), what `child_min` and `xyz_mm` / RGBA values result from `int32` `[500, 0, 0]` and `uint16` LE bytes `[255, 255, 128, 128, 0, 1]` (`[65535, 32896, 256]`)?
2. **Trailing `.ply` faces:** When a `binary_little_endian 1.0` `.ply` declares `element vertex 1` (`3 × float32` + `3 × uint16` = `18 B`) followed by `element face 1` (`5 B`), how many body bytes does `import_ply_bytes` slice?

```sh
cargo xtest -p laika-viewer-io -- decodes_potree2_proxy_octree_mm_rgb_and_rejects_bad_offsets --nocapture
cargo xtest -p laika-viewer-io -- imports_ascii_and_binary_le_ply_with_rgb_normals_and_trailing_faces --nocapture
```

- `octant = 7` steps `+1000 mm` on all three axes (`child_min = [2000.0, 3000.0, 4000.0] mm`); point `[500, 0, 0]` maps to `[1500.0, 2000.0, 3000.0] mm`, and `[65535, 32896, 256] >> 8` yields RGBA `[255, 128, 1, 255]`.
- `import_ply_bytes` sets `in_vert = false` on `element face 1` and slices `body[..18]`, ignoring the `5` trailing face bytes.

## Question and answer

**Why does `unpack_gzip_if_needed` wrap `GzDecoder` in `.take((MAX_FILE_BYTES as u64).saturating_add(1))` instead of checking `bytes.len() <= MAX_FILE_BYTES` and calling `read_to_end`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** A `10 MiB` `.pb.gz` stream passes `bytes.len() <= 128 MiB` yet can inflate into `10 GiB` of zeros; compare capping `take` at `MAX_FILE_BYTES` vs `MAX_FILE_BYTES + 1`.

    **The answer:** `take(MAX_FILE_BYTES + 1)` stops inflation after at most `128 MiB + 1` bytes so a valid `128 MiB` stream succeeds (`out.len() == MAX_FILE_BYTES`), whereas any larger stream yields `MAX_FILE_BYTES + 1` bytes and fails `validate_bytes_len` instead of exhausting memory or silently truncating protobuf data.

## Validation

`laika-viewer-io` compiles warning-free on `x86_64` and `wasm32-unknown-unknown`, passes all `7` format and hostile-input tests, and carries zero UI dependencies (`L4`). `PotreeLayout::from_metadata` accepts `"DEFAULT"` uncompressed Potree 2.0 streams (returning `Error::not_supported` on Brotli/LZ encodings), and `import_ply_bytes` decodes ASCII and `binary_little_endian 1.0` clouds while rejecting `binary_big_endian`.
