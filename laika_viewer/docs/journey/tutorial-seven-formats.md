# Tutorial 7 · Hostile-Input Gates, Potree 2.0 Octrees, PLY/OBJ/XYZ, and .laika Archives

## Goal

Build `laika-viewer-io` (`L4`) to parse and serialize `laika_proto` `.pb`/`.pb.gz`/`.json` sessions, `#session=` URLs, Potree 2.0 octrees (`metadata.json`, `hierarchy.bin`, `octree.bin`), `.ply`, `.obj`, and `.xyz` files, YAML manifests, and `.laika` archives under `512 MiB` input caps without intermediate allocation spikes.

![Dense ribbed RGB Potree/LOD PointCloud dome shaded with sky-safe Reverse-Z Eye-Dome Lighting above a perforated BRep plinth in flat unlit CAD colour](../screenshots/tutorials/t07.png)

## How it works

`laika-viewer-io` validates untrusted `&[u8]` and `&str` buffers on desktop and `wasm32` before geometry enters `Document`:

- `limits.rs` enforces `MAX_FILE_BYTES = 512 MiB` and `MAX_SCENE_OBJECTS = 500,000`, checking every scalar in `session.world_xforms()` for finiteness within `10 × MAX_COORD_MM`.
- `laika_pb.rs` caps `.pb.gz` inflation via `GzDecoder::new(bytes).take(MAX_FILE_BYTES as u64 + 1)`, repairs missing root `TreeNode`s in `ensure_session_tree`, and decodes `#session=<base64>` fragments directly from 4-sextet `[0_u8; 4]` quanta.
- `potree_meta.rs` parses `PotreeMetadata` (`metadata.json`, `max_points = 12,000,000`), pre-reserves `ProtoCloud` buffers in `PotreeLayout::alloc_proto`, builds `1..=4,096 B` point strides in `from_metadata`, and computes single-pass `4,096`-point-leaf octree LODs in `build_default_lod`.
- `potree.rs` walks `22`-byte records in `hierarchy.bin` via `HierarchyChunk` and `HierarchySlot` queues, guards proxy `node_type == 2` chunks against cycles, and dequantizes `octree.bin` into `PointCloud` in `decode_potree2`.
- `ply.rs` parses ASCII and `binary_little_endian 1.0` `.ply` headers (`≤ 1,024` lines, `≤ 12,000,000` vertices) across `8` scalar types, slices exact `nv * stride` vertex blocks ahead of trailing `element face` sections, and decodes integer RGB/RGBA directly into `colors: Vec<i32>`.
- `mesh_cloud.rs` streams Wavefront `.obj` vertices and signed-index faces directly into `Mesh` via a zero-`String`-alloc prototype `Point`, streams `writeln!` `.obj` exports, and parses/exports ASCII `.xyz` clouds.
- `archive.rs` packs hex-encoded `laika_proto` bytes and viewer state into JSON `.laika` project archives, validating camera/`CPlane` finiteness and restoring `EntityRecord`s in `O(N)` via a GUID `HashMap`.
- `manifest.rs` validates affine 4×4 `ManifestItem::placement` matrices, blocks `..` and root path traversal on disk loads, and merges multi-file YAML scenes via `Session::graft`.
- `lib.rs` re-exports all codecs and pairs `(metadata.json, hierarchy.bin, octree.bin)` by zero-copy `&[u8]` slice lookup in `import_byte_batch` and `load_potree_pair`.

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

### `512 MiB` byte gates, `.pb.gz` zip-bomb firewall, and streaming `#session=` Base64 (`crates/io/src/limits.rs:7:43`, `crates/io/src/laika_pb.rs:16:40`, `crates/io/src/laika_pb.rs:102:169`)

```rust
--8<-- "laika_viewer/crates/io/src/limits.rs:7:43"
```

```rust
--8<-- "laika_viewer/crates/io/src/laika_pb.rs:16:40"
```

```rust
--8<-- "laika_viewer/crates/io/src/laika_pb.rs:102:169"
```

`validate_bytes_len` enforces `MAX_FILE_BYTES = 512 MiB` before allocation, while `unpack_gzip_if_needed` returns `Cow::Borrowed(bytes)` when `[0x1f, 0x8b]` is absent and caps `GzDecoder` with `take((MAX_FILE_BYTES as u64).saturating_add(1))` so zip bombs fail at `512 MiB + 1` bytes. `decode_base64_bounded` unescapes `%XX` fragments and packs standard `+/` or URL-safe `-_` characters into a 4-byte `grp: [u8; 4]` accumulator, emitting 3 bytes per quantum directly into `out` without an intermediate sextet `Vec<u8>`.

### Potree 2.0 pre-reserved `ProtoCloud`, `hierarchy.bin` BFS, and zero-copy batch pairing (`crates/io/src/potree_meta.rs:107:237`, `crates/io/src/potree.rs:60:222`, `crates/io/src/lib.rs:83:134`)

![3D Potree 2.0 octree child_mask subdivision and 22-byte hierarchy.bin proxy BFS decoder](../screenshots/tutorials/explain-07-formats.png)

```rust
--8<-- "laika_viewer/crates/io/src/potree_meta.rs:107:237"
```

```rust
--8<-- "laika_viewer/crates/io/src/potree.rs:60:222"
```

```rust
--8<-- "laika_viewer/crates/io/src/lib.rs:83:134"
```

- `PotreeLayout::alloc_proto` bounds capacity by `meta.points.min(max_pts).min(oct_len / stride)` (`max_points = 12,000,000`) so `coords`, `colors`, and `normals` allocate once; `from_metadata` rejects non-`"DEFAULT"` compressed encodings and accumulates `1..=4,096 B` strides, and `build_default_lod` scans `cloud.coords().chunks_exact(3)` in a single pass before calling `cloud.build_lod(..., 4_096)`.
- `decode_potree2` traverses `22`-byte `hierarchy.bin` records (`as_chunks::<RECORD_BYTES>()`) in breadth-first `HierarchyChunk` order, rejecting cyclic `node_type == 2` proxy offsets via `visited_chunks`, mapping `node_type ≤ 1` points to millimetres, and shifting `uint16` RGB channels in place (`*chan >>= 8`) when `saw_high_u16_color` is set.
- `load_potree_pair` (`lib.rs`) borrows sibling `hierarchy.bin` and `octree.bin` buffers directly as `&[u8]` slices from `pairs` without copying multi-hundred-megabyte octree payloads.

### Direct `.ply` stride decoding, streaming `.obj`, `O(N)` `.laika` restore, and manifests (`crates/io/src/ply.rs:14:204`, `crates/io/src/mesh_cloud.rs:12:120`, `crates/io/src/archive.rs:49:119`, `crates/io/src/manifest.rs:39:132`)

![Interleaved binary-LE .ply vertex stride, .obj signed ring indexing, and ManifestItem Session::graft assembly](../screenshots/tutorials/explain-07-ply-obj-manifest.png)

```rust
--8<-- "laika_viewer/crates/io/src/ply.rs:14:204"
```

`import_ply_bytes` scans up to `1,024` header lines (`≤ 12,000,000` vertices), flips `in_vert = false` on trailing `element face` sections, and slices `body.get(..nv.checked_mul(stride)?)` in `binary_little_endian 1.0` mode. Integer `uchar`/`ushort` RGBA values append directly into `colors: Vec<i32>` (shifting high-byte `ushort` channels in place via `chunks_exact_mut(4)`), allocating `f_cols` only when color properties are floating-point.

```rust
--8<-- "laika_viewer/crates/io/src/mesh_cloud.rs:12:120"
```

```rust
--8<-- "laika_viewer/crates/io/src/archive.rs:49:119"
```

```rust
--8<-- "laika_viewer/crates/io/src/manifest.rs:39:132"
```

- `import_obj_str` clones a single `Point::with_name(0.0, 0.0, 0.0, "")` (`proto_pt.pointcolor.name = String::new()`) per `"v"` line to avoid per-vertex `String`/GUID allocations, pushing vertices and resolved positive/negative `"f"` rings directly into `Mesh`; `export_document_obj` reserves per-mesh capacity and streams `writeln!` / `write!` into `out`.
- `load_laika_archive` checks `archive.camera` (`distance_m > 0.0`) and `archive.cplane.origin_mm` for finiteness, indexes `archive.records` into `saved_by_guid: HashMap<&str, &EntityRecord>` for `O(N)` metadata restoration, and calls `doc.rebuild_record_index()`.
- `ManifestItem::placement` validates finite `at` vectors or affine 16-scalar `xform` matrices (`[m[3], m[7], m[11], m[15] - 1.0] == [0.0; 4]`), and `load_manifest_with` (`≤ 4 MiB` YAML, `≤ 100,000` items) merges multi-format items via `Session::graft`.

## Build

### Step 1 · `crates/io/Cargo.toml`

Declare the `L4` `laika-viewer-io` manifest linking `flate2`, `model`, `geometry`, `render`, `doc`, `laika_rs`, `serde`, `serde_json`, and `serde_yaml_ng`.

```toml
--8<-- "laika_viewer/crates/io/Cargo.toml"
```

### Step 2 · `crates/io/src/lib.rs`

Re-export all format codecs and pair Potree `metadata.json`, `hierarchy.bin`, and `octree.bin` `&[u8]` slices in `import_byte_batch` and `load_potree_pair`.

```rust
--8<-- "laika_viewer/crates/io/src/lib.rs"
```

### Step 3 · `crates/io/src/limits.rs`

Enforce `MAX_FILE_BYTES = 512 MiB`, `MAX_SCENE_OBJECTS = 500,000`, and finite bounded `world_xforms` in `validate_bytes_len` and `validate_session`.

```rust
--8<-- "laika_viewer/crates/io/src/limits.rs"
```

### Step 4 · `crates/io/src/laika_pb.rs`

Encode and decode `.pb`, `.pb.gz` (`take(MAX_FILE_BYTES + 1)`), `.json`, and streaming 4-sextet `#session=<base64>` sessions with root `TreeNode` repair.

```rust
--8<-- "laika_viewer/crates/io/src/laika_pb.rs"
```

### Step 5 · `crates/io/src/potree_meta.rs`

Define `PotreeOptions` (`12M` max points) and `PotreeMetadata`, pre-reserve `ProtoCloud` in `PotreeLayout::alloc_proto`, build `from_metadata` point strides, and construct single-pass octree LODs in `build_default_lod`.

```rust
--8<-- "laika_viewer/crates/io/src/potree_meta.rs"
```

### Step 6 · `crates/io/src/potree.rs`

Decode `22`-byte `hierarchy.bin` chunks and `octree.bin` point records into `PointCloud` LOD arrays in `decode_potree2`, `load_potree2_with`, and `load_potree_path`.

```rust
--8<-- "laika_viewer/crates/io/src/potree.rs"
```

### Step 7 · `crates/io/src/ply.rs`

Import ASCII and `binary_little_endian 1.0` `.ply` point clouds (`≤ 12,000,000` vertices) directly into `colors: Vec<i32>` with normalized normals and default octree LODs.

```rust
--8<-- "laika_viewer/crates/io/src/ply.rs"
```

### Step 8 · `crates/io/src/mesh_cloud.rs`

Stream Wavefront `.obj` imports and `writeln!` exports with zero per-vertex `String` allocations, and import/export ASCII `.xyz` point clouds.

```rust
--8<-- "laika_viewer/crates/io/src/mesh_cloud.rs"
```

### Step 9 · `crates/io/src/archive.rs`

Serialize and restore `.laika` JSON project archives with camera/`CPlane` finiteness guards and `O(N)` GUID-indexed `EntityRecord` restoration.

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

??? tip "Answer"
    `take(MAX_FILE_BYTES + 1)` stops inflation after at most `512 MiB + 1` bytes so a valid `512 MiB` stream succeeds (`out.len() == MAX_FILE_BYTES`), whereas any larger stream yields `MAX_FILE_BYTES + 1` bytes and fails `validate_bytes_len` instead of exhausting memory or silently truncating protobuf data.

## Validation

`laika-viewer-io` compiles warning-free on `x86_64` and `wasm32-unknown-unknown`, passes all `7` format and hostile-input tests, and carries zero UI dependencies (`L4`). `PotreeLayout::from_metadata` accepts `"DEFAULT"` uncompressed Potree 2.0 streams (returning `Error::not_supported` on Brotli/LZ encodings), and `import_ply_bytes` decodes ASCII and `binary_little_endian 1.0` clouds while rejecting `binary_big_endian`.
