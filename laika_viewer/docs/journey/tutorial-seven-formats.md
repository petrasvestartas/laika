# Tutorial 7 · Untrusted-Input Gates, Format Drivers, Potree 2.0 Octrees, PLY/OBJ/XYZ, and .laika Archives

## Goal

Build `laika-viewer-io` (`L4`, `12` files) with declarative `FormatDriver` dispatch and a 3-stage untrusted-input pipeline (`512 MiB` byte/gzip ceiling, bounded parsers, and coordinate finiteness guards) across `.laika`/`.session` archives, `laika_proto` `.pb`/`.pb.gz`/`.json`, `#session=` URLs, Potree 2.0 octrees, `.ply`, `.obj`, `.xyz`, and YAML scene manifests.

![Dense ribbed RGB Potree/LOD PointCloud dome shaded with sky-safe Reverse-Z Eye-Dome Lighting above a perforated BRep plinth in flat unlit CAD colour](../screenshots/tutorials/t07.png)

## How it works

`laika-viewer-io` sits at `L4` and validates untrusted `&[u8]` and `&str` payloads on desktop and `wasm32` through one declarative format table and a 3-stage boundary pipeline before any geometry enters `Document`:

1. **Declarative format registry (`driver.rs`, `lib.rs`):** `FORMAT_DRIVERS` lists all `8` format families (`laika`, `pb`, `json`, `obj`, `xyz`, `ply`, `potree`, `manifest`), driving `.laika` / `.session` archive recognition (`is_archive_name`), file-picker `accepted_extensions(is_open)`, Potree sibling `companion_urls`, and multi-file slice pairing in `import_byte_batch`.
2. **Stage 1 — `512 MiB` byte & gzip ceiling (`limits.rs`, `laika_pb.rs`):** `validate_bytes_len` rejects buffers above `MAX_FILE_BYTES = 512 MiB` upfront, `unpack_gzip_if_needed` caps `GzDecoder` with `.take(MAX_FILE_BYTES as u64 + 1)` against zip bombs, and `decode_base64_bounded` streams 4-sextet `#session=` URL fragments within the same byte cap.
3. **Stage 2 — Panic-free bounded parsers (`potree_meta.rs`, `potree.rs`, `ply_header.rs`, `ply.rs`, `mesh_cloud.rs`):** `PotreeLayout` and `decode_potree2` walk `22`-byte `hierarchy.bin` chunks (`≤ 12,000,000` points) while guarding `node_type == 2` proxy offsets via `visited_chunks`; `PlyVertexLayout::parse` (`≤ 1,024` header lines, `8` `PlyScalar` types) isolates `nv * stride` vertex blocks ahead of trailing `element face` sections for `import_ply_bytes`; `import_obj_str` and `import_xyz_str` enforce line and face-arity caps.
4. **Stage 3 — Coordinate & archive finiteness guards (`limits.rs`, `archive.rs`, `manifest.rs`):** `validate_session`, `ensure_bounded_mm` (`|c| ≤ 10¹⁰ mm`), and `ensure_finite3` verify every decoded point, rational NURBS weight, and `4×4` world transform; `LaikaArchive` restores `.laika` and `.session` camera, `CPlane`, layer, and GUID-keyed `EntityRecord` state in `O(N)`; `load_manifest_with` validates affine matrices, blocks `..` path traversal on disk, and grafts YAML scenes via `Session::graft`.

## Prerequisites and owned files

Requires [Tutorial 6](tutorial-six-document.md). Owns **12 files** in `crates/io/`:

1. `crates/io/Cargo.toml`
2. `crates/io/src/driver.rs`
3. `crates/io/src/limits.rs`
4. `crates/io/src/laika_pb.rs`
5. `crates/io/src/potree_meta.rs`
6. `crates/io/src/potree.rs`
7. `crates/io/src/ply_header.rs`
8. `crates/io/src/ply.rs`
9. `crates/io/src/mesh_cloud.rs`
10. `crates/io/src/archive.rs`
11. `crates/io/src/manifest.rs`
12. `crates/io/src/lib.rs`

### Append-only checkpoint slice (`Stage 07`)

Append `flate2`, `serde_json`, `serde_yaml_ng`, and `laika-viewer-io` to root `Cargo.toml` and `src/lib.rs`:

```toml
# Append to [workspace].members in root Cargo.toml:
    "crates/io",

# Append to [workspace.dependencies]:
laika-viewer-io = { path = "crates/io" }
flate2 = "1"
serde_json = { version = "1.0", features = ["float_roundtrip"] }
serde_yaml_ng = "0.10"

# Append to [dependencies] in root Cargo.toml:
laika-viewer-io.workspace = true
```

```rust
// Append to root src/lib.rs (not crates/*/src/lib.rs):
pub use laika_viewer_io as io;
```

## Core code walkthrough

Each code block below is a read-only excerpt that explains an idea. Type the full files in **Build**.

### Declarative `FormatDriver` table & the 3-stage untrusted-input pipeline (`crates/io/src/driver.rs:6:120`, `crates/io/src/limits.rs:7:43`, `crates/io/src/laika_pb.rs:16:40`, `102:169`)

Desktop CLI flags, MCP tools, and browser `<input type="file">` dialogs all open and import the same formats. Declaring extensions and capabilities once in `FORMAT_DRIVERS` keeps open/import behavior symmetric across `.laika` and `.session` archives, while every byte buffer passes through byte-ceiling, parser, and finiteness checks.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 6–120 of `crates/io/src/driver.rs`. Type the full file in [Step 2 · `driver.rs`](#step-2-cratesiosrcdriverrs).

```rust
--8<-- "laika_viewer/crates/io/src/driver.rs:6:120"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 7–43 of `crates/io/src/limits.rs`. Type the full file in [Step 3 · `limits.rs`](#step-3-cratesiosrclimitsrs).

```rust
--8<-- "laika_viewer/crates/io/src/limits.rs:7:43"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 16–40 of `crates/io/src/laika_pb.rs`. Type the full file in [Step 4 · `laika_pb.rs`](#step-4-cratesiosrclaika_pbrs).

```rust
--8<-- "laika_viewer/crates/io/src/laika_pb.rs:16:40"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 102–169 of `crates/io/src/laika_pb.rs`. Type the full file in [Step 4 · `laika_pb.rs`](#step-4-cratesiosrclaika_pbrs).

```rust
--8<-- "laika_viewer/crates/io/src/laika_pb.rs:102:169"
```

- **Declarative dispatch (`driver.rs`):** `FORMAT_DRIVERS` marks `.laika` and `.session` with `is_archive: true` (`is_archive_name`), excludes `.yaml`/`.yml` scene manifests when `is_open == false` (`accepted_extensions`), and resolves `[".../hierarchy.bin", ".../octree.bin"]` via `companion_urls` whenever a URL ends with `metadata.json`.
- **3-stage firewall (`limits.rs`, `laika_pb.rs`):** `validate_bytes_len` caps inputs at `512 MiB`, `unpack_gzip_if_needed` borrows uncompressed slices directly and bounds `GzDecoder` at `MAX_FILE_BYTES + 1` bytes, `decode_base64_bounded` unescapes `%XX` URLs into a 4-sextet `grp: [u8; 4]` accumulator, and `validate_session` checks `MAX_SCENE_OBJECTS = 500,000`, `world_xforms` entries, and inner geometry coordinates (`validate_geometry`).

### Potree 2.0 `PotreeLayout`, `hierarchy.bin` BFS & sibling slice pairing (`crates/io/src/potree_meta.rs:107:237`, `crates/io/src/potree.rs:60:222`, `crates/io/src/lib.rs:50:138`)

Potree 2.0 splits an octree across three sibling files: `metadata.json` (attribute schema and root bounds), `hierarchy.bin` (`22`-byte node records paginated into proxy chunks), and `octree.bin` (interleaved binary points). Decoding those slices in breadth-first chunk order builds a multi-resolution `PointCloud` directly in memory.

![3D Potree 2.0 octree child_mask subdivision and 22-byte hierarchy.bin proxy BFS decoder](../screenshots/tutorials/explain-07-formats.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 107–237 of `crates/io/src/potree_meta.rs`. Type the full file in [Step 5 · `potree_meta.rs`](#step-5-cratesiosrcpotree_metars).

```rust
--8<-- "laika_viewer/crates/io/src/potree_meta.rs:107:237"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 60–222 of `crates/io/src/potree.rs`. Type the full file in [Step 6 · `potree.rs`](#step-6-cratesiosrcpotreers).

```rust
--8<-- "laika_viewer/crates/io/src/potree.rs:60:222"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 50–138 of `crates/io/src/lib.rs`. Type the full file in [Step 12 · `lib.rs`](#step-12-cratesiosrclibrs).

```rust
--8<-- "laika_viewer/crates/io/src/lib.rs:50:138"
```

- **Pre-sized `ProtoCloud` & strides (`potree_meta.rs`):** `PotreeLayout::alloc_proto` bounds capacity by `meta.points.min(max_pts).min(oct_len / stride)` (`max_points = 12,000,000`), `from_metadata` validates `"DEFAULT"` uncompressed strides (`1..=4,096 B`), and `build_default_lod` builds `4,096`-point-leaf octrees for flat `.ply` and `.xyz` imports.
- **Proxy-guarded BFS (`potree.rs`) & batch pairing (`lib.rs`):** `decode_potree2` walks `22`-byte `hierarchy.bin` records (`as_chunks::<RECORD_BYTES>()`), tracks `visited_chunks` to reject cyclic `node_type == 2` proxy pointers, converts `node_type ≤ 1` points to millimetres, and shifts high-byte `uint16` RGB channels (`*chan >>= 8`). `import_byte_batch` and `load_potree_pair` borrow sibling `hierarchy.bin` and `octree.bin` `&[u8]` slices directly from `pairs`.

### `PlyVertexLayout` header parsing, `.ply`/`.obj` decoding, `.laika` archives & YAML manifests (`crates/io/src/ply_header.rs:75:202`, `crates/io/src/ply.rs:9:134`, `crates/io/src/mesh_cloud.rs:12:74`, `crates/io/src/archive.rs:73:154`, `crates/io/src/manifest.rs:41:137`)

Separating Stanford `.ply` header layout (`ply_header.rs`) from vertex body decoding (`ply.rs`) isolates property offsets and trailing `element face` sections cleanly before reading ASCII or little-endian binary rows.

![Interleaved binary-LE .ply vertex stride, .obj signed ring indexing, and ManifestItem Session::graft assembly](../screenshots/tutorials/explain-07-ply-obj-manifest.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 75–202 of `crates/io/src/ply_header.rs`. Type the full file in [Step 7 · `ply_header.rs`](#step-7-cratesiosrcply_headerrs).

```rust
--8<-- "laika_viewer/crates/io/src/ply_header.rs:75:202"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 9–134 of `crates/io/src/ply.rs`. Type the full file in [Step 8 · `ply.rs`](#step-8-cratesiosrcplyrs).

```rust
--8<-- "laika_viewer/crates/io/src/ply.rs:9:134"
```

- **`PlyScalar` & `PlyVertexLayout` (`ply_header.rs`, `ply.rs`):** `PlyVertexLayout::parse` scans up to `1,024` header lines (`≤ 12,000,000` vertices), maps `8` `PlyScalar` types to byte offsets, and flips `in_vertex = false` on trailing `element` sections. `import_ply_bytes` slices `body.get(..nv.checked_mul(layout.stride)?)` in `binary_little_endian 1.0` mode, validates `ensure_bounded_mm` coordinates, normalizes `uchar`, `ushort`, or `[0, 1]` float RGBA channels, and builds octree LODs.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 12–74 of `crates/io/src/mesh_cloud.rs`. Type the full file in [Step 9 · `mesh_cloud.rs`](#step-9-cratesiosrcmesh_cloudrs).

```rust
--8<-- "laika_viewer/crates/io/src/mesh_cloud.rs:12:74"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 73–154 of `crates/io/src/archive.rs`. Type the full file in [Step 10 · `archive.rs`](#step-10-cratesiosrcarchivers).

```rust
--8<-- "laika_viewer/crates/io/src/archive.rs:73:154"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 41–137 of `crates/io/src/manifest.rs`. Type the full file in [Step 11 · `manifest.rs`](#step-11-cratesiosrcmanifestrs).

```rust
--8<-- "laika_viewer/crates/io/src/manifest.rs:41:137"
```

- **Streaming `.obj` (`mesh_cloud.rs`):** `import_obj_str` clones a prototype `Point` on each `"v"` line and resolves positive `1`-based and negative relative `"f"` indices (`≤ 256` vertices per polygon) into `Mesh`, while `export_document_obj` writes world-transformed meshes, `BRep`s, and surfaces via `writeln!`.
- **`.laika` / `.session` symmetry (`archive.rs`, `manifest.rs`):** `save_laika_archive` and `load_laika_archive` round-trip `LaikaArchive` JSON envelopes (`format = "laika-viewer-project"`, `version = 1`), checking camera and `CPlane` finiteness and restoring `EntityRecord` overrides in `O(N)` via `saved_by_guid: HashMap<&str, &EntityRecord>`. `open_document_bytes` adopts the full archive (`doc.adopt_loaded`), whereas `import_into_document_bytes` grafts `archive.session` onto `doc.active_layer`.
- **Instance arrays in `.laika` (`archive.rs`):** `instance_arrays` stores each array's record guid and copy columns (`SavedArray`), skipped when empty so older archives load unchanged; loading validates every array, caps the copies at `MAX_COPIES` in total, and attaches each to the record that holds its geometry. The session protobuf keeps the geometry once, so arrays need no `laika_proto` change. `export_document_obj` writes every shown copy at its world placement.
- **YAML scene manifests (`manifest.rs`):** `ManifestItem::placement` validates finite `at` translations and affine `4×4` `xform` matrices (`[m[3], m[7], m[11], m[15] - 1.0] == [0.0; 4]`), `load_scene_manifest_path` rejects `..` and root path components, and `load_manifest_with` (`≤ 4 MiB`, `≤ 100,000` items) merges multi-format assets via `Session::graft`.

## Build

### Step 1 · `crates/io/Cargo.toml`

Declares the `L4` `laika-viewer-io` manifest linking `flate2`, `model`, `geometry`, `render`, `doc`, `laika_rs`, `serde`, `serde_json`, and `serde_yaml_ng`.

```toml
--8<-- "laika_viewer/crates/io/Cargo.toml"
```

### Step 2 · `crates/io/src/driver.rs`

Defines `FormatDriver`, `FORMAT_DRIVERS`, `.laika`/`.session` `is_archive_name`, `accepted_extensions`, and Potree `companion_urls`, with driver unit tests.

```rust
--8<-- "laika_viewer/crates/io/src/driver.rs"
```

### Step 3 · `crates/io/src/limits.rs`

Enforces `MAX_FILE_BYTES = 512 MiB`, `MAX_SCENE_OBJECTS = 500,000`, and finite bounded `world_xforms` and inner geometry in `validate_bytes_len` and `validate_session`.

```rust
--8<-- "laika_viewer/crates/io/src/limits.rs"
```

### Step 4 · `crates/io/src/laika_pb.rs`

Encodes and decodes `.pb`, `.pb.gz` (`take(MAX_FILE_BYTES + 1)`), `.json`, and streaming 4-sextet `#session=<base64>` sessions with root `TreeNode` repair.

```rust
--8<-- "laika_viewer/crates/io/src/laika_pb.rs"
```

### Step 5 · `crates/io/src/potree_meta.rs`

Defines `PotreeOptions` (`12M` max points) and `PotreeMetadata`, pre-sizes `ProtoCloud` in `PotreeLayout::alloc_proto`, builds `from_metadata` strides, and constructs octree LODs in `build_default_lod`.

```rust
--8<-- "laika_viewer/crates/io/src/potree_meta.rs"
```

### Step 6 · `crates/io/src/potree.rs`

Decodes `22`-byte `hierarchy.bin` chunks and `octree.bin` point records into `PointCloud` LOD arrays in `decode_potree2`, `load_potree2_with`, and `load_potree_path`.

```rust
--8<-- "laika_viewer/crates/io/src/potree.rs"
```

### Step 7 · `crates/io/src/ply_header.rs`

Parses ASCII and `binary_little_endian 1.0` `.ply` headers (`≤ 1,024` lines, `≤ 12,000,000` vertices) into `PlyScalar`, `PlyProperty`, and `PlyVertexLayout`.

```rust
--8<-- "laika_viewer/crates/io/src/ply_header.rs"
```

### Step 8 · `crates/io/src/ply.rs`

Decodes ASCII and little-endian binary `.ply` vertex, colour, and normal properties into `PointCloud` with bounded-coordinate checks and octree LODs.

```rust
--8<-- "laika_viewer/crates/io/src/ply.rs"
```

### Step 9 · `crates/io/src/mesh_cloud.rs`

Streams Wavefront `.obj` imports and `writeln!` exports alongside ASCII `.xyz` point-cloud import and export helpers.

```rust
--8<-- "laika_viewer/crates/io/src/mesh_cloud.rs"
```

### Step 10 · `crates/io/src/archive.rs`

Serializes and restores `.laika` / `.session` JSON project archives (`LaikaArchive`) with camera/`CPlane` finiteness guards and `O(N)` GUID-indexed `EntityRecord` restoration.

```rust
--8<-- "laika_viewer/crates/io/src/archive.rs"
```

### Step 11 · `crates/io/src/manifest.rs`

Assembles multi-file YAML scene manifests via `Session::graft` (blocking `..` path traversal on disk) and dispatches `open_document_*` and `import_into_document_*`.

```rust
--8<-- "laika_viewer/crates/io/src/manifest.rs"
```

### Step 12 · `crates/io/src/lib.rs`

Re-exports all format drivers, limits, and codecs and pairs Potree `metadata.json`, `hierarchy.bin`, and `octree.bin` `&[u8]` slices in `import_byte_batch` and `load_potree_pair`.

```rust
--8<-- "laika_viewer/crates/io/src/lib.rs"
```

## Run and observe

Lint `laika-viewer-io`, run all `8` format-driver and untrusted-input unit tests, and check `wasm32` compilation:

```sh
cargo clippy -p laika-viewer-io --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-io -- --nocapture
cargo check -p laika-viewer-io --target wasm32-unknown-unknown
```

All `8` unit tests verify `FormatDriver` archive/extension/companion helpers, Potree 2.0 `node_type == 2` proxy octrees, `.ply` trailing face blocks, `.xyz` clouds, `.obj` out-of-range face indices, `.pb`/`.pb.gz`/`.json`/`#session=` round-trips, `.laika` archives, and `assets/scenes/view_floor.yaml`.

## Predict and try

Work out two decoding and dispatch results from `driver.rs`, `potree.rs`, and `ply.rs`, then run the targeted filters:

1. **Potree 2.0 octant bitmask and `uint16` RGB (`potree.rs:190:213`):** Given `offset = [1.0, 2.0, 3.0]`, `scale = [0.001, 0.001, 0.001]`, `boundingBox.min = [1.0, 2.0, 3.0]`, `boundingBox.max = [3.0, 4.0, 5.0]`, `unit_scale = 1000.0`, and root `child_mask = 0x80` (`octant = 7`, `half = 1000 mm`), what `child_min` and `xyz_mm` / RGBA values result from `int32` `[500, 0, 0]` and `uint16` LE `[65535, 32896, 256]`?
2. **Trailing `.ply` faces (`ply_header.rs:143`, `ply.rs:15:21`):** When a `binary_little_endian 1.0` `.ply` declares `element vertex 1` (`3 × float32` + `3 × uint16` = `18 B`) followed by `element face 1` (`5 B`), how many body bytes does `import_ply_bytes` slice?

```sh
cargo xtest -p laika-viewer-io -- format_drivers_expose_archives_accept_strings_and_potree_companions --nocapture
cargo xtest -p laika-viewer-io -- decodes_potree2_proxy_octree_mm_rgb_and_rejects_bad_offsets --nocapture
cargo xtest -p laika-viewer-io -- imports_ascii_and_binary_le_ply_with_rgb_normals_and_trailing_faces --nocapture
```

- `octant = 7` steps `+1000 mm` on all three axes (`child_min = [2000.0, 3000.0, 4000.0] mm`); point `[500, 0, 0]` maps to `[1500.0, 2000.0, 3000.0] mm`, and `[65535, 32896, 256] >> 8` yields RGBA `[255, 128, 1, 255]`.
- `PlyVertexLayout::parse` sets `in_vertex = false` on `element face 1`, and `import_ply_bytes` slices `body[..18]`, ignoring the `5` trailing face bytes.

## Question and answer

**Why does `unpack_gzip_if_needed` wrap `GzDecoder` in `.take((MAX_FILE_BYTES as u64).saturating_add(1))` instead of checking `bytes.len() <= MAX_FILE_BYTES` and calling `read_to_end`?**

??? tip "Answer"
    A tiny compressed `.pb.gz` payload can inflate to gigabytes. Wrapping `GzDecoder` in `.take(MAX_FILE_BYTES + 1)` stops decompression after at most `512 MiB + 1` bytes so a valid `512 MiB` stream succeeds (`out.len() == MAX_FILE_BYTES`), whereas any larger stream yields `MAX_FILE_BYTES + 1` bytes and fails `validate_bytes_len` before exhausting memory.

## Validation

`laika-viewer-io` compiles warning-free on `x86_64` and `wasm32-unknown-unknown`, passes all `8` format-driver and untrusted-input tests, and carries zero UI dependencies (`L4`). `PotreeLayout::from_metadata` accepts `"DEFAULT"` uncompressed Potree 2.0 streams (returning `Error::not_supported` on Brotli/LZ encodings), and `PlyVertexLayout::parse` decodes ASCII and `binary_little_endian 1.0` clouds while rejecting `binary_big_endian`.
