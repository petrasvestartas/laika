# Tutorial 7 · Hostile-Input Gates, Potree 2.0 Octrees, PLY/OBJ/XYZ, and .laika Archives

## Goal

Build the `L4` `laika-viewer-io` crate (`limits`, `laika_pb`, `potree`, `ply`, `mesh_cloud`, `archive`, and `manifest`) to decode and serialize `laika_proto` `.pb`/`.pb.gz`/`.json` sessions, `#session=<base64>` URL fragments, Potree 2.0 octree point clouds (`metadata.json` + `hierarchy.bin` + `octree.bin`), ASCII and binary little-endian `.ply` scans, Wavefront `.obj` meshes, `.xyz` clouds, multi-file YAML scene manifests, and `.laika` project archives behind strict byte, count, and finiteness guards.

![Dense ribbed RGB Potree/LOD PointCloud dome shaded with sky-safe Reverse-Z Eye-Dome Lighting above a perforated BRep plinth in flat unlit CAD colour](../screenshots/tutorials/t07.png)

## How it works

Every external file, drag-and-drop payload, or URL fragment entering a CAD viewer is untrusted input: compressed archives can expand into multi-gigabyte zip bombs, binary octree headers can contain cyclic chunk pointers or out-of-bounds byte slices, `.obj` faces can reference negative or nonexistent vertex indices, and YAML manifests can attempt `..` path traversal outside their asset directory. `laika-viewer-io` places a deterministic validation firewall ahead of `Document`, operating on pure `&[u8]` and `&str` buffers so desktop filesystem loaders and browser WebAssembly `fetch` / multi-file pickers share `100%` of the decoding logic:

1. **Byte, Zip-Bomb, and Transform Firewalls (`limits.rs`, `laika_pb.rs`):** Every buffer is capped at `MAX_FILE_BYTES = 128 MiB` before allocation. Gzip-compressed `.pb.gz` streams (`[0x1f, 0x8b]`) are piped through `GzDecoder::new(bytes).take(MAX_FILE_BYTES as u64 + 1)` so an adversarial payload aborts the instant its inflated length crosses `128 MiB + 1` byte. Decoded `Session` graphs run `ensure_session_tree` to attach orphan GUIDs under a guaranteed root `TreeNode`, followed by `validate_session` (`<= 500,000` objects and finite `world_xforms()` bounded within `10 × MAX_COORD_MM`).
2. **Potree 2.0 Octrees (`potree.rs`, `lib.rs`):** `decode_potree2` parses `metadata.json` to assemble a dynamic per-point byte stride (`int32`, `float32`, or `float64` positions; `uint16` LAS or `uint8` RGB/RGBA; `float32` or `int8` normals), traverses `22`-byte records in `hierarchy.bin` (`node_type`, 8-bit `child_mask` along `4/2/1` octant axes, and cycle-guarded `node_type == 2` proxy sub-chunks), dequantizes coordinates into CAD millimetres `p_mm = (q_i32 * scale + offset) * unit_scale`, and populates `ProtoCloud` `lod_*` octree arrays directly for progressive GPU splat rendering. On WebAssembly and multi-file drag-and-drop, `import_byte_batch` pairs `(metadata.json, hierarchy.bin, octree.bin)` in memory while suppressing standalone `.bin` entries.
3. **Stanford `.ply`, Wavefront `.obj`, `.xyz`, `.laika`, and YAML Manifests (`ply.rs`, `mesh_cloud.rs`, `archive.rs`, `manifest.rs`):** `import_ply_bytes` maps all `8` PLY scalar types into a byte-stride table and slices exact `nv * stride` vertex blocks so trailing `element face` sections are skipped cleanly; `import_obj_str` resolves 1-based positive and negative relative indices while `export_document_obj` bakes world `Xform`s with cumulative vertex offsets; `ManifestItem::placement` verifies affine 4×4 matrices before grafting parts via `Session::graft`; and `LaikaArchive` wraps hex-encoded `laika_proto` bytes inside diff-friendly JSON alongside camera, `CPlane`, `DisplaySettings`, and `Layer` metadata.

## Prerequisites and owned files

Requires [Tutorial 6](tutorial-six-document.md). Owns **9 files** in `crates/io/`:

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

### Bounded `.pb.gz` zip-bomb firewall and `#session=` URL codecs (`crates/io/src/laika_pb.rs:16:40`)

```rust
--8<-- "laika_viewer/crates/io/src/laika_pb.rs:16:40"
```

`unpack_gzip_if_needed` validates the compressed slice length first, returns `Cow::Borrowed(bytes)` with zero copying when the two-byte gzip magic `[0x1f, 0x8b]` is absent, and otherwise wraps `GzDecoder::new(bytes)` in `Read::take((MAX_FILE_BYTES as u64).saturating_add(1))`. Reading at most one byte past `128 MiB` lets `validate_bytes_len(out.len(), label)` reject a zip bomb deterministically without allocating unbounded memory. Immediately after `Session::pb_loads` (and identically after `Session::jsonload` in `decode_session_json`), `ensure_session_tree` creates a root `TreeNode` if the serialized session omitted one and attaches any unparented `session.order()` GUIDs under `root`, before `validate_session` checks `<= 500,000` objects and finite world transforms. In the same module, `decode_hash_session` (`laika_pb.rs:102:190`) parses `#session=<payload>` URL fragments through `percent_unescape` (`%XX` hex escapes) and `decode_base64_bounded` (supporting both standard `+/` and URL-safe `-_` alphabets, rejecting data after `=` padding or truncated `len % 4 == 1` quanta, and feeding the resulting bytes directly into `decode_session_pb`, including `.pb.gz` payloads).

### Potree 2.0 `22`-byte `hierarchy.bin` proxy BFS and `octree.bin` dequantizer (`crates/io/src/potree.rs:114:238`)

![3D Potree 2.0 octree child_mask subdivision and 22-byte hierarchy.bin proxy BFS decoder](../screenshots/tutorials/explain-07-formats.png)

```rust
--8<-- "laika_viewer/crates/io/src/potree.rs:114:238"
```

After `decode_potree2` scans `PotreeMetadata.attributes` (`potree.rs:133:162`) to compute total byte stride `bpp` (`1..=4,096`) and attribute offsets for `position` (`int32`, `float32`, or `float64`), `rgb`/`rgba` (`uint16` or `uint8`), and `normal`/`normals` (`float32` or `int8 / 127.0`), it traverses `hierarchy.bin` in chunk-local breadth-first order starting from `(0, first_chunk_size)`:

- Every hierarchy chunk is verified by `sub(hier, co, cl, REC_LEN)` to lie within bounds and have a byte length divisible by `REC_LEN = 22`. Within a chunk, `loc` tracks the breadth-first queue of expected `(min_mm, size_mm, level, parent_idx, allow)` descriptors matching each record index `ri`.
- Each `22`-byte little-endian record unpacks `nt = r[0]` (`0` = inner octree node, `1` = leaf node, `2` = proxy pointer to a child hierarchy chunk), `mask = r[1]` (8-bit child occupancy bitmask), `np = u32` point count (`r[2..6]`), `bo = u64` byte offset (`r[6..14]`), and `bs = u64` byte size (`r[14..22]`).
- When `nt == 2` (proxy chunk), `decode_potree2` validates `sub(hier, bo, bs, REC_LEN)` and inserts `bo` into `seen: BTreeSet<u64>` (pre-seeded with `0`), rejecting cyclic proxy graphs before pushing `(bo, bs, mn, sz, lv, par, true)` onto the outer chunk queue `q`.
- For geometry nodes (`nt <= 1`), `bs == np * bpp` is enforced before reading `octree.bin`. Quantized `int32` coordinates (`pk == 0`) are dequantized into guarded CAD millimetres via `(d[k] * scale[k] + offset[k]) * unit_scale` (while `float32`/`float64` coordinates set `sc = [1.0; 3]` and evaluate `(d[k] + offset[k]) * unit_scale`), `uint16` LAS RGB channels (`0..65535`) set `hi = true` whenever metadata `max` or any sample exceeds `255` so the post-loop pass normalizes `c >>= 8` into `0..255`, and the node's spatial octree metadata (`lod_min`, `lod_size`, `lod_spacing = rsp * 0.5^lv`, `lod_level`, `lod_first`, `lod_count`, and compacted `8`-slot `lod_children`) is written directly into `ProtoCloud`.
- Finally, iterating set bits `o in 0..8` of `mask` computes each child octant's min-corner by stepping `+h` (`h = sz * 0.5`) along `X` on `o & 4`, `Y` on `o & 2`, and `Z` on `o & 1` (`o & (4 >> k)`), and `req(loc.len() == n_rec)` verifies that the chunk contains zero orphan or trailing records.

### Interleaved `.ply` stride state machine, signed `.obj` rings, and `Session::graft` manifests (`crates/io/src/ply.rs:14:192`)

![Interleaved binary-LE .ply vertex stride, .obj signed ring indexing, and ManifestItem Session::graft assembly](../screenshots/tutorials/explain-07-ply-obj-manifest.png)

```rust
--8<-- "laika_viewer/crates/io/src/ply.rs:14:192"
```

Stanford `.ply` scans mix arbitrary custom per-vertex scalar attributes (`intensity`, `confidence`, `time`) alongside positions, normals, and colors, and hybrid surface reconstructions append an `element face` polygon table after the vertex block. `import_ply_bytes` scans up to `1,024` header lines, accepts `format ascii 1.0` and `format binary_little_endian 1.0` (returning `Error::not_supported` on `binary_big_endian` or vertex `property list` declarations), and accumulates `(scalar_kind, byte_offset)` descriptors across all `8` PLY scalar types (`int8`/`uint8` `1 B`, `int16`/`uint16` `2 B`, `int32`/`uint32`/`float32` `4 B`, `float64` `8 B`) while binding known property names (`x..z`, `nx..nz`, `red/r..alpha/a`) into the 10-entry `ROLES` lookup `slots`. When a subsequent `element face` line appears, `in_vert` flips to `false` so face properties do not corrupt the vertex stride, and in binary mode `body.get(..nv.checked_mul(stride)?)` slices the exact vertex buffer cleanly ahead of any trailing face bytes.

Multi-file architectural scenes—such as the `654`-object vaulted timber floor in `assets/scenes/view_floor.yaml` (`493` `Element`s and `161` `Polyline`s)—are assembled by `manifest.rs` (`manifest.rs:39:132`):

```rust
--8<-- "laika_viewer/crates/io/src/manifest.rs:39:132"
```

`ManifestItem::placement` validates either a 16-element column-major `xform` (rejecting non-finite entries and non-affine projective bottom rows where `[m[3], m[7], m[11], m[15] - 1.0]` is nonzero) or a 3-component `at` translation. `load_manifest_with` (`<= 4 MiB` YAML, `<= 100,000` items) decodes each `.pb`/`.pb.gz`, `.json`, Potree `metadata.json`, `.ply`, or `.xyz` item into a part `Session`, applies optional per-item `point_size` overrides, left-multiplies `xf` onto each top-level child under `part.tree.root()`, and merges every part into one unified `Session` via `Session::graft`.

## Build

### Step 1 · `crates/io/Cargo.toml`

Declare the `L4` `laika-viewer-io` manifest linking `flate2`, `model`, `geometry`, `render`, `doc`, `laika_rs`, `serde`, `serde_json` (configured at workspace level with `float_roundtrip` for exact `f64` round-tripping), and `serde_yaml_ng`.

```toml
--8<-- "laika_viewer/crates/io/Cargo.toml"
```

### Step 2 · `crates/io/src/lib.rs`

`lib.rs` re-exports all format codecs (`archive`, `laika_pb`, `limits`, `manifest`, `mesh_cloud`, `ply`, `potree`), gating filesystem-path wrappers (`open_document_path`, `import_into_document_path`, `load_scene_manifest_path`, `load_potree_path`) behind `#[cfg(not(target_arch = "wasm32"))]`. It also implements `import_byte_batch`, which processes multi-file `(name, &[u8])` drops in memory: when any entry matches `is_potree2_metadata_path` (`metadata.json`), standalone `.bin` entries are skipped in the outer loop and resolved by case-insensitive basename (`hierarchy.bin`, `octree.bin`) inside `load_potree_pair` via `load_potree2_with`, while `snap: &mut bool` ensures a multi-file batch records at most one `snapshot_for_undo()`.

```rust
--8<-- "laika_viewer/crates/io/src/lib.rs"
```

### Step 3 · `crates/io/src/limits.rs`

`limits.rs` defines the two top-level resource caps—`MAX_FILE_BYTES = 128 * 1024 * 1024` (`128 MiB`) and `MAX_SCENE_OBJECTS = 500_000`—together with `validate_bytes_len` and `validate_session`. `validate_session` inspects `session.order().len()` and checks all `16` scalars of every matrix in `session.world_xforms()` for finiteness and magnitude `<= MAX_COORD_MM * 10.0` before any coordinate reaches GPU rebasing.

```rust
--8<-- "laika_viewer/crates/io/src/limits.rs"
```

### Step 4 · `crates/io/src/laika_pb.rs`

`laika_pb.rs` implements `encode_session_pb`, `unpack_gzip_if_needed` (`[0x1f, 0x8b]` header detection + `.take(MAX_FILE_BYTES + 1)` zip-bomb guard), `decode_session_pb`, `encode_session_json`, `decode_session_json`, `ensure_session_tree` (creating `"root"` or `&session.name` when `session.tree.root()` is empty and parenting orphan GUIDs), RFC 4648 `encode_base64`, `decode_base64_bounded` (handling standard `+/`, URL-safe `-_`, whitespace, and `%XX` percent-encoding via `percent_unescape`), and `decode_hash_session` for `#session=` browser deep links.

```rust
--8<-- "laika_viewer/crates/io/src/laika_pb.rs"
```

### Step 5 · `crates/io/src/potree.rs`

`potree.rs` implements the complete Potree 2.0 octree loader (`PotreeOptions` defaulting to `unit_scale: 1_000.0` mm/m, `max_points: 5_000_000`, `max_nodes: 250_000`, `point_size: 3.0`), `PotreeMetadata` serde types, sibling path helpers (`is_potree2_metadata_path`, `potree2_sibling_paths`), `build_default_lod` (computing `max_axis_span / 128.0` and building a `4,096`-point-leaf `PointCloud::build_lod` octree for unstructured `.ply` and `.xyz` clouds), `decode_potree2`, callback-driven `load_potree2_with`, and native `load_potree_path` (accepting either a Potree directory or `metadata.json` path).

```rust
--8<-- "laika_viewer/crates/io/src/potree.rs"
```

### Step 6 · `crates/io/src/ply.rs`

`ply.rs` implements `import_ply_bytes` across ASCII and `binary_little_endian 1.0` `.ply` clouds (`<= 5,000,000` vertices, `<= 1,024` header lines), supporting all `8` PLY scalar types (`ply_scalar` / `read_ply_le`), the 10-role property mapper `ROLES`, trailing `element face` skipping, unit-float `[0.0, 1.0]` (`* 255.0`) and `16`-bit (`>> 8`) RGB scaling, finite normal normalization (`normalize_or_zero`), default `point_size = 3.0`, and `build_default_lod`, plus filename stem and directory label helpers (`file_stem_label`, `load_potree_named`).

```rust
--8<-- "laika_viewer/crates/io/src/ply.rs"
```

### Step 7 · `crates/io/src/mesh_cloud.rs`

`mesh_cloud.rs` handles text-based mesh and point-cloud interchange (`MAX_TEXT_LINES = 5_000_000`):

- **Wavefront `.obj` (`import_obj_str`, `export_document_obj`):** `import_obj_str` parses `v x y z` vertices through `ensure_bounded_mm` and resolves `f` polygon rings (`v`, `v/vt`, `v//vn`, `v/vt/vn`) supporting both 1-based positive indices (`idx - 1`) and negative relative indices (`verts.len() as i64 + idx`, referring backward from the most recently defined vertex), while returning structured `Error`s on `idx == 0` or out-of-range references. `export_document_obj` extracts or tessellates `Mesh`, `BRep`, `NurbsSurface`, and `Element` geometries, transforms local vertices into world millimetres via `session.world_xforms()`, emits named `o <name>` groups, and advances a 1-based `vertex_offset` across objects so multi-part scenes open at exact world coordinates in external DCC tools.
- **ASCII `.xyz` (`import_xyz_str`, `export_pointcloud_xyz`):** `import_xyz_str` parses `x y z [r g b [nx ny nz]]` rows, distinguishing decimal unit float RGB (`0.0..=1.0` containing `.`) from integer byte RGB (`0..=255`), normalizes optional normal triples, sets `point_size = 3.0`, and builds default octree LOD via `build_default_lod`.

```rust
--8<-- "laika_viewer/crates/io/src/mesh_cloud.rs"
```

### Step 8 · `crates/io/src/archive.rs`

`archive.rs` defines the native `.laika` project format (`LaikaArchive` with `format = "laika-viewer-project"` and `version = 1`) plus lightweight YAML readers (`parse_scene_manifest`, `parse_stage_deck_summary`). `save_laika_archive` serializes `doc.session` into exact binary `laika_proto` bytes and hex-encodes them (`encode_hex`) inside pretty-printed UTF-8 JSON alongside `OrbitCamera`, `CPlane`, `SnapConfig`, `GizmoSettings`, `DisplaySettings`, `Layer`s, `active_layer`, and `EntityRecord`s. `load_laika_archive` verifies the header and version, decodes even-length ASCII hex (`decode_hex`) through `decode_session_pb`, indexes the `Session`, restores viewer state and layers, and matches saved `EntityRecord` attributes (`name`, `layer`, `visible`, `locked`, `face_color`, `edge_color`, `alpha`, `text`, `text_size_pt`) by persistent `Session` GUID.

```rust
--8<-- "laika_viewer/crates/io/src/archive.rs"
```

### Step 9 · `crates/io/src/manifest.rs`

`manifest.rs` unifies YAML scene assembly (`LoadedScene`, `ManifestItem::placement`, `load_manifest_with`, `load_scene_manifest_path`) with multi-format document entry points (`open_document_bytes`, `import_into_document_bytes`, `open_document_path`, `import_into_document_path`). On native targets, `load_scene_manifest_path` inspects every `Path::components()` entry of each manifest item and rejects `Component::ParentDir` (`..`), `Component::RootDir`, and `Component::Prefix` so a hostile `.yaml` manifest cannot read arbitrary files outside its scene tree. Opening a document replaces the active `Session` on `LayerId::DEFAULT` and frames the camera (`fit_if_non_empty`), whereas importing appends geometry onto `doc.active_layer` via `Document::append_session` without disturbing existing objects.

```rust
--8<-- "laika_viewer/crates/io/src/manifest.rs"
```

## Run and observe

Lint `laika-viewer-io`, run all `7` format and hostile-input unit tests, and verify `wasm32-unknown-unknown` compilation:

```sh
cargo clippy -p laika-viewer-io --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-io -- --nocapture
cargo check -p laika-viewer-io --target wasm32-unknown-unknown
```

All `7` tests pass—covering Potree 2.0 `node_type == 2` proxy octrees and bad-offset rejection, ASCII and binary little-endian `.ply` clouds with trailing `element face` blocks, unit-float and byte `.xyz` clouds, hostile `.obj` index bounds, lossless `.pb` / `.pb.gz` / `.json` / `#session=` round-trips, `.laika` project archives, and the multi-hundred-object `assets/scenes/view_floor.yaml` assembly.

## Predict and try

Before running the Potree 2.0 and `.ply` tests below, work out two binary decoding results by hand:

1. **Potree 2.0 octant bitmask, dequantization, and LAS `uint16` RGB:** Suppose `metadata.json` declares `offset = [1.0, 2.0, 3.0]`, `scale = [0.001, 0.001, 0.001]`, `boundingBox.min = [1.0, 2.0, 3.0]`, `boundingBox.max = [3.0, 4.0, 5.0]` (in SI metres with `unit_scale = 1000.0` mm/m, so root `min = [1000, 2000, 3000] mm` and `size = 2000 mm`), and root `child_mask = 0x80` (`1 << 7`, octant `o = 7`).
   - What child min-corner `cm` does `o = 7` (`o & 4 != 0`, `o & 2 != 0`, `o & 1 != 0`) produce when `h = size * 0.5 = 1000 mm`?
   - What millimetre coordinates and 8-bit RGBA tuple result from quantized `int32` `[500, 0, 0]` and little-endian `uint16` RGB bytes `[255, 255, 128, 128, 0, 1]` (`[65535, 32896, 256]`)?
2. **Trailing `.ply` faces:** When a `binary_little_endian 1.0` `.ply` header declares `element vertex 1` (`3 × float32` + `3 × uint16` = `18` bytes) followed by `element face 1` (`5` trailing face index bytes), how many bytes does `import_ply_bytes` read from the binary body?

Verify with:

```sh
cargo xtest -p laika-viewer-io -- decodes_potree2_proxy_octree_mm_rgb_and_rejects_bad_offsets --nocapture
cargo xtest -p laika-viewer-io -- imports_ascii_and_binary_le_ply_with_rgb_normals_and_trailing_faces --nocapture
```

- **Potree 2.0 octant & point values:** Octant `o = 7` steps `+1000 mm` along all three axes (`4`, `2`, and `1`), placing child node `1` at `lod_min = [2000.0, 3000.0, 4000.0] mm` with `lod_size = 1000.0 mm`. Point `[500, 0, 0]` maps to `([500 * 0.001 + 1.0, 2.0, 3.0]) * 1000.0 = [1500.0, 2000.0, 3000.0] mm`, and `uint16` `[65535, 32896, 256] >> 8` yields RGBA `[255, 128, 1, 255]`.
- **Exact `.ply` vertex slice:** `import_ply_bytes` flips `in_vert = false` on `element face 1` and slices `body[..nv * stride]` = `body[..18]`, ignoring the `5` trailing face bytes without error.

## Question and answer

**Why does `unpack_gzip_if_needed` wrap `GzDecoder` in `.take((MAX_FILE_BYTES as u64).saturating_add(1))` instead of checking `bytes.len() <= MAX_FILE_BYTES` on the input slice and calling `read_to_end` directly?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider how DEFLATE compression encodes long runs of repeated zero bytes: a `10 MiB` `.pb.gz` file easily passes `bytes.len() <= 128 MiB`, yet can decompress into `10 GiB` of zeros. Then ask why the cap is `MAX_FILE_BYTES + 1` rather than `MAX_FILE_BYTES`.

    **The answer:** Checking only the compressed input size leaves `read_to_end` vulnerable to decompression bombs that exhaust process or browser WASM linear memory. Bounding `GzDecoder` with `take(MAX_FILE_BYTES + 1)` stops decompression after at most `128 MiB + 1` bytes: a legitimate payload of exact size `MAX_FILE_BYTES` succeeds (`out.len() == MAX_FILE_BYTES`), whereas any larger stream produces `out.len() == MAX_FILE_BYTES + 1` and is immediately rejected by `validate_bytes_len` instead of being silently truncated into a corrupt protobuf buffer.

## Validation

`laika-viewer-io` compiles warning-free on native `x86_64` and `wasm32-unknown-unknown`, passes all `7` unit tests across Potree 2.0, `.ply`, `.xyz`, `.obj`, `.pb`/`.pb.gz`/`.json`/`#session=`, `.laika`, and `view_floor.yaml`, and maintains zero UI or windowing dependencies (`L4`). Two intentional format boundaries apply: `decode_potree2` supports Potree 2.0 `"DEFAULT"` uncompressed attribute streams (returning `Error::not_supported` on Brotli/LZ-compressed Potree encodings), and `import_ply_bytes` decodes ASCII and `binary_little_endian` vertex clouds while rejecting `binary_big_endian` payloads explicitly.
