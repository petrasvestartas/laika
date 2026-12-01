# Tutorial 12 · Interactive Stage presentations, OpenType MATH TeX typesetter and BRG form-finding decks

## Goal

Build the `L6` `laika-viewer-stage` presentation crate (`61` files, every file `<= 278` lines) combining an embedded **OpenType `MATH` TeX typesetter** (`NewCMMath-Book.otf` via `ttf-parser` + `swash` glyph/halo atlas), **Longest-Common-Subsequence (`LCS`) formula morphing**, **pink/blue/yellow rounded-cell stiffness & equilibrium matrices**, a live **`compas_fd` Force Density & `compas_tna` Thrust Network Analysis** solver, and a **3D-Left / 2D-Right `Scene3` WebGPU bridge** with `16`-direction collision-avoiding 3D TeX labels across all `14` interactive YAML decks in `examples/stage/`.

![Interactive Thrust Network Analysis & Force Density Stage presentation: 3D form and force diagrams on the left, OpenType MATH TeX equations and matrices on the right](../screenshots/tutorials/t13.png)

## How it works

`laika-viewer-stage` authors interactive structural-mechanics lectures on a virtual `1600 × 900` slide canvas (`Frame` letterboxes widescreen displays and automatically stacks 3D-on-top / 2D-below on upright portrait viewports) driven by four tightly coupled subsystems:

1. **OpenType `MATH` Table & `swash` Glyph Rasterization (`font.rs`, `tex_box.rs`, `tex_frac_delim.rs`, `tex_stretch.rs`):** `Fonts::embedded()` parses four bundled New Computer Modern `8.1.1` faces (`MATH`, `TEXT`, `BOLD`, `MONO`) via `ttf-parser` with zero runtime filesystem or network I/O, reading `42` OpenType `MATH` constants (`AxisHeight`, `FractionNumeratorShiftUp`, `RadicalVerticalGap`, `SubSuperscriptGapMin`, and `MathVariants` `Part` connector overlaps) in `em` units. `Ctx` lays out Knuth `1/18 em` (`mu`) spaced horizontal atom lists, axis-centered fractions, radicals, and multi-piece extensible delimiters into positioned `Prim` lists, which `Atlas` rasterizes on demand via `swash` into a shelf-packed `2048 × 2048` linear-filtered `egui` texture alongside Euclidean-dilated (`dilate_alpha`) readability halos.
2. **LCS Formula Morphing & Coloured Rounded Matrices (`morph.rs`, `matrix.rs`):** When one equation transitions to the next (`becomes`, `then`, `morph`, `derive`, `fly`), `match_prims` pairs explicit selector mappings first, matches shared `{{part}}` TeX sub-formulas second, and runs dynamic-programming Longest-Common-Subsequence (`lcs`) over `Shape::ident()` glyph/rule keys last—so shared symbols glide smoothly along Perlin quintic `smootherstep` trajectories while outgoing primitives fade out and newly introduced terms fade in. `Stage::matrix` typesets rounded-cell matrices with vivid pink (`#ff5c9a`) positive cells, blue (`#4c9bff`) negative cells, neutral zero cells, yellow (`#ffc400`) active highlights, automatic BT.601 luminance ink contrast (`0.299 R + 0.587 G + 0.114 B`), and compact `pattern` squares above `14 × 14`.
3. **Live `compas_fd` Force Density & `compas_tna` Thrust Network Analysis (`net.rs`, `net_matrices.rs`, `eval.rs`):** Chapters declare cable nets (`net:`) or parametric 3D points evaluated live through `eval::eval` (`mid`, `lerp`, `len`, `dist`, `unit`, `norm`, and `{=expr:.k}` TeX interpolation). `Net::solve` partitions free (`N`) and anchored (`F`) nodes, forms the branch-node incidence blocks $C_N, C_F$ and weighted Laplacian stiffness $D_N = C_N^T Q C_N$, and solves $D_N \mathbf{x}_N = \mathbf{p}_N - C_N^T Q C_F \mathbf{x}_F$ via Gaussian elimination (`eliminate`), exposing `15` named matrices (`C`, `CN`, `CF`, `Q`, `q`, `L`, `l`, `f`, `DN`, `DF`, `U`, `xF`, `xN`, `p`, `b`) while `project` and `walk` macros construct reciprocal horizontal/vertical Thrust Network Analysis form ($\Gamma$) and force ($\Gamma^*$) diagrams.
4. **Split 3D-Left / 2D-Right `Scene3` & Collision-Avoiding 3D TeX Labels (`spatial.rs`, `view.rs`, `labels.rs`):** Each frame, `Scene3::sync_camera` aligns an orthographic `laika_viewer_doc::Document` camera to the left `rect_3d` viewport and returns the exact `2 × 4` affine `Lens` (`a * p + b`) from 3D world metres onto the `1600 × 900` slide canvas, while `Scene3::sync_objects` populates millimetre-scaled `laika_rs` `Point`, `Line`, and `Polyline` entities. Using that live `Lens`, `Stage::place_labels` scores `16` compass directions × `2` distance rings (`9 px` and `22 px`) against projected cable segments (Liang–Barsky `clip_len`), node discs, slide margins, and prior label boxes—keeping every 3D TeX label locked onto orbited WebGPU geometry without crossing cables.

![OpenType MATH glyph construction, LCS formula morphing, Force Density / TNA equilibrium, and 3D-Left / 2D-Right Lens synchronization](../screenshots/tutorials/explain-13-stage.png)

### OpenType `MATH` constants & variant assembly (`crates/stage/src/font.rs:70:132`)

```rust
--8<-- "laika_viewer/crates/stage/src/font.rs:70:132"
```

`Fonts::from_faces` normalizes every `MathValue` in `NewCMMath-Book.otf` by `units_per_em()` (`upem`) once at startup. Downstream, `tex_frac_delim.rs` centers fraction rules directly on `c.axis` (`AxisHeight`) with `c.num_up_display` / `c.den_down_display` shifts and `c.radical_gap_display` clearances, `tex_stretch.rs` (`Ctx::pick` and `Ctx::assemble`) steps through discrete `MathVariants` glyphs before overlapping repeatable `extender` `Part` connectors by `min_connector_overlap`, `tex_box.rs` reclassifies unary `−` atoms and inserts Knuth `mu` spaces, and `paint_atlas.rs` (`Atlas::slot` / `Atlas::halo_slot`) rasterizes unhinted `swash` alpha masks into `stage-glyphs`.

### LCS formula morphing & luminance-contrasted matrices (`crates/stage/src/morph.rs:59:122`)

```rust
--8<-- "laika_viewer/crates/stage/src/morph.rs:59:122"
```

`match_prims` runs a three-tier correspondence pass between source and destination `Expr` primitive arrays: explicit YAML `map:` rules (`M[r,c]` cell slices or `{part}` braces) pair first, matching normalized `{{part}}` spans pair second, and unconstrained primitives pair via `lcs(&ia, &ib)` on `64`-bit `Shape::ident()` keys (`font`, `gid`, or rule geometry), partitioning every symbol into gliding `pairs`, fading-out `outs`, and fading-in `ins`. In `matrix.rs`, `Stage::matrix` tags every rounded cell rectangle and TeX entry into `r,c`, `r,:`, `:,c`, `cells`, `entries`, `labels`, and `name` groups so `fly`, `color`, `eliminate`, and `multiply` actions can highlight or extract individual matrix rows, columns, and pivots while automatically flipping digit ink between `ink` and `bg` for crisp legibility over pink (`+`), blue (`−`), or yellow cells.

### Force Density equilibrium & graphic-statics evaluation (`crates/stage/src/net.rs:118:162`)

```rust
--8<-- "laika_viewer/crates/stage/src/net.rs:118:162"
```

Given branch-node incidence sub-matrices $C_N$ (free nodes) and $C_F$ (fixed anchors) with `+1` at branch tails and `-1` at branch tips, `Net::density` accumulates $D_{NF} = C_N^T Q C_F$ and $D_N = C_N^T Q C_N$ directly over non-zero cable incidences, `Net::rhs` forms $\mathbf{b} = \mathbf{p}_N - D_F \mathbf{x}_F$ across all three Cartesian axes simultaneously, and `Net::solve` factors $D_N \mathbf{x}_N = \mathbf{b}$ into upper-triangular $U$ (`eliminate`) to recover exact 3D equilibrium positions. `net_matrices.rs` turns every intermediate quantity (`C`, `CN`, `CF`, `Q`, `q`, `L`, `l`, `f`, `DN`, `DF`, `U`, `xF`, `xN`, `p`, `b`) into a live `MatrixSpec`, while `eval.rs` (`{=len(A,B):.2}`, `mid`, `lerp`, `unit`) updates dynamic TeX formulas and Thrust Network Analysis force-polygon closures ($\Gamma \leftrightarrow \Gamma^*$) at `60 fps`.

### Orthographic `Scene3` `Lens` & collision-avoiding 3D labels (`crates/stage/src/spatial.rs:41:111`)

```rust
--8<-- "laika_viewer/crates/stage/src/spatial.rs:41:111"
```

`Scene3::sync_camera` locks `doc.camera` into orthographic projection, converts slide-space zoom (`cam.zoom * scene_side.k`) into physical camera distance in metres, offsets `doc.camera.target_m` along the camera's `(right, up)` basis so `stage.origin()` lands cleanly inside `rect_3d`, and returns the exact `2 × 4` affine `Lens` mapping 3D world coordinates `[x, y, z]` into `1600 × 900` slide coordinates—even while the user orbits or zooms the 3D viewport! `view.rs` (`View::project`) feeds that `Lens` into `labels.rs` (`Stage::place_labels`), which tests `32` candidate slots (`16` angles × `9 px` inner / `22 px` outer rings, pushed clear of attached cable normals) and penalizes label-label overlaps, Liang–Barsky cable crossings (`clip_len`), node-disc collisions, and viewport boundary overruns while granting the previous frame's winner a `-15` hysteresis bonus so labels never jitter during camera orbit.

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md), [Tutorial 2](tutorial-two-geometry.md), [Tutorial 6](tutorial-six-document.md), and [Tutorial 9](tutorial-nine-ui.md). Owns **61 files** in `crates/stage/` in bottom-up dependency order (every file `<= 278` lines):

1. `crates/stage/Cargo.toml`
2. `crates/stage/src/lib.rs`
3. `crates/stage/src/font_types.rs`
4. `crates/stage/src/font.rs`
5. `crates/stage/src/tex_types.rs`
6. `crates/stage/src/tex_symbols.rs`
7. `crates/stage/src/tex_lexer.rs`
8. `crates/stage/src/tex_commands.rs`
9. `crates/stage/src/tex_parse.rs`
10. `crates/stage/src/tex_box.rs`
11. `crates/stage/src/tex_stretch.rs`
12. `crates/stage/src/tex_frac_delim.rs`
13. `crates/stage/src/tex_nodes.rs`
14. `crates/stage/src/tex_prose.rs`
15. `crates/stage/src/tex.rs`
16. `crates/stage/src/tween.rs`
17. `crates/stage/src/eval.rs`
18. `crates/stage/src/net.rs`
19. `crates/stage/src/net_matrices.rs`
20. `crates/stage/src/deck_types.rs`
21. `crates/stage/src/deck_values.rs`
22. `crates/stage/src/deck_palette.rs`
23. `crates/stage/src/deck_matrix_flat.rs`
24. `crates/stage/src/deck_content.rs`
25. `crates/stage/src/deck_net.rs`
26. `crates/stage/src/deck_fill.rs`
27. `crates/stage/src/deck_macros.rs`
28. `crates/stage/src/deck_actions.rs`
29. `crates/stage/src/deck_step.rs`
30. `crates/stage/src/deck_parse.rs`
31. `crates/stage/src/deck.rs`
32. `crates/stage/src/run_types.rs`
33. `crates/stage/src/object.rs`
34. `crates/stage/src/view.rs`
35. `crates/stage/src/geometry.rs`
36. `crates/stage/src/labels.rs`
37. `crates/stage/src/matrix.rs`
38. `crates/stage/src/layout.rs`
39. `crates/stage/src/morph.rs`
40. `crates/stage/src/actions_apply.rs`
41. `crates/stage/src/actions_style.rs`
42. `crates/stage/src/actions_transfer.rs`
43. `crates/stage/src/flat.rs`
44. `crates/stage/src/draw.rs`
45. `crates/stage/src/run_overlays.rs`
46. `crates/stage/src/run_frame.rs`
47. `crates/stage/src/run_step.rs`
48. `crates/stage/src/run_nav.rs`
49. `crates/stage/src/check.rs`
50. `crates/stage/src/run.rs`
51. `crates/stage/src/paint_atlas.rs`
52. `crates/stage/src/paint_frame.rs`
53. `crates/stage/src/paint_prims.rs`
54. `crates/stage/src/paint_logos.rs`
55. `crates/stage/src/paint_slide.rs`
56. `crates/stage/src/paint.rs`
57. `crates/stage/src/spatial_geom.rs`
58. `crates/stage/src/spatial.rs`
59. `crates/stage/src/presentation.rs`
60. `crates/stage/src/tests.rs`
61. `crates/stage/src/deck_tests.rs`

### Append-only checkpoint slice (`Stage 12`)

Append `"crates/stage"` plus `laika-viewer-stage`, `ttf-parser`, and `swash` to root `Cargo.toml` (`serde_yaml_ng` is already present from [Tutorial 7](tutorial-seven-formats.md)), and append `pub use laika_viewer_stage as stage;` to `src/lib.rs`:

```toml
# Append to [workspace].members in Cargo.toml:
    "crates/stage",

# Append to [workspace.dependencies]:
laika-viewer-stage = { path = "crates/stage" }
ttf-parser = { version = "0.25", default-features = false, features = ["opentype-layout"] }
swash = "=0.2.10"

# Append to [dependencies]:
laika-viewer-stage.workspace = true
```

```rust
// Append to src/lib.rs:
pub use laika_viewer_stage as stage;
```

## Build

### Step 1 · `crates/stage/Cargo.toml`

Declares the `L6` `laika-viewer-stage` manifest linking `laika_rs`, `laika-viewer-{model,geometry,doc}`, `egui`, `ttf-parser`, `swash`, `serde`, `serde_yaml_ng`, and `png` under strict workspace lints (`unsafe_code = "deny"`, zero `unwrap`/`expect`/`panic` in production code). Keeping `eframe` and `winit` out of `crates/stage` lets every deck compile identically for headless native tests and `wasm32-unknown-unknown`.

```toml
--8<-- "laika_viewer/crates/stage/Cargo.toml"
```

### Step 2 · `crates/stage/src/lib.rs`

Wires all `60` internal and public Stage modules (`font`, `tex`, `eval`, `net`, `deck`, `run`, `paint`, `spatial`, `presentation`, and test suites) and re-exports the primary entry points (`Fonts`, `Atlas`, `Frame`, `Picture`, `paint_expr_at`, `Presentation`, `Stage`, `Scene3`, and `matrix_name_key`).

```rust
--8<-- "laika_viewer/crates/stage/src/lib.rs"
```

### Step 3 · `crates/stage/src/font_types.rs`

Defines `FontId` indices (`MATH = 0`, `TEXT = 1`, `BOLD = 2`, `MONO = 3`), asset filenames `FILES`, `Constants` storing all `42` OpenType `MATH` layout parameters normalized to `em`, glyph ink-box `Metrics`, and extensible `Part` / `Construction` descriptors.

```rust
--8<-- "laika_viewer/crates/stage/src/font_types.rs"
```

### Step 4 · `crates/stage/src/font.rs`

Embeds the four `NewCM` `8.1.1` `.otf` subsets via `include_bytes!`, parses `NewCMMath-Book.otf`'s OpenType `MATH` constants and `MathVariants` tables with `ttf-parser`, and caches per-glyph horizontal advances, ink bounding boxes, italic corrections, and top-accent attachment coordinates in `em`.

```rust
--8<-- "laika_viewer/crates/stage/src/font.rs"
```

### Step 5 · `crates/stage/src/tex_types.rs`

Defines the TeX token (`Tok`), math font `Variant`, Knuth display/text/script/scriptscript `Style` hierarchy, `8`-class math atom `Class`, AST `Node`, and laid-out output primitives (`Shape`, `Prim`, `Expr`) with deterministic `64`-bit `Shape::ident()` keys for LCS morphing.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_types.rs"
```

### Step 6 · `crates/stage/src/tex_symbols.rs`

Maps Greek letters, binary operators, arrows, and relation control words (`\alpha`, `\Gamma`, `\cdot`, `\iff`, ...) to Unicode codepoints, defines `\big`..`\Bigg` delimiter scales and Mathematical Alphanumeric italic/bold-italic planes (`map_char`), and encodes Knuth's `8 × 8` inter-atom `mu` spacing table (`spacing`).

```rust
--8<-- "laika_viewer/crates/stage/src/tex_symbols.rs"
```

### Step 7 · `crates/stage/src/tex_lexer.rs`

Tokenizes TeX strings into `Tok` streams while preserving verbatim spaces inside `\text{...}` / `\operatorname{...}`, recognizing double-braced `{{part}}` morph tags (`PartOpen` / `PartClose`), normalizing part keys (`normalize_key`), and parsing `#rrggbb[aa]` hex colours.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_lexer.rs"
```

### Step 8 · `crates/stage/src/tex_commands.rs`

Dispatches backslash control sequences (`Parser::command`) for `\frac` / `\dfrac` / `\tfrac`, `\sqrt`, `\left`..`\right`, font switches (`\mathbf`, `\mathrm`, `\boldsymbol`), accents (`\hat`, `\vec`, `\widetilde`), `\overbrace` / `\underbrace`, `\boxed`, `\cancel`, `\xrightarrow`, and `\color` / `\textcolor`, logging any unrecognized command in `Parser::unknown`.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_commands.rs"
```

### Step 9 · `crates/stage/src/tex_parse.rs`

Implements the recursive-descent TeX parser turning `Tok` slices into `Node` ASTs, flattening `{{part}}` sub-formulas into indexed `PartPush` / `PartPop` markers and binding `^` / `_` scripts cleanly onto bases, `\limits` big operators, and extensible arrows.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_parse.rs"
```

### Step 10 · `crates/stage/src/tex_box.rs`

Lays out horizontal `Node` lists into `em`-unit `MBox` containers (`Ctx::list`), reclassifying lone `Class::Bin` minus signs to `Class::Ord`, inserting Knuth `3 mu` / `4 mu` / `5 mu` inter-atom spaces, propagating `color` and `part` tags, and recording `&` / first-relation alignment offsets.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_box.rs"
```

### Step 11 · `crates/stage/src/tex_stretch.rs`

Implements vertical (`stretch_v`) and horizontal (`stretch_h`) stretchy glyph construction using `NewCMMath-Book.otf`'s `MathVariants` table—selecting discrete size variants when tall/wide enough and otherwise assembling repeatable extender `Part` glyphs with `min_connector_overlap` compression, plus axis-centered display operators (`op_glyph`).

```rust
--8<-- "laika_viewer/crates/stage/src/tex_stretch.rs"
```

### Step 12 · `crates/stage/src/tex_frac_delim.rs`

Positions OpenType `MATH` fractions (`frac` with rules centered on `AxisHeight`), radicals (`sqrt` pairing stretched surds with `radical_rule` vincula), `\left..\right` delimiters (`delim_box`), italic-corrected superscripts/subscripts (`scripts` enforcing `sub_sup_gap`), and centered display limits (`limits_box`).

```rust
--8<-- "laika_viewer/crates/stage/src/tex_frac_delim.rs"
```

### Step 13 · `crates/stage/src/tex_nodes.rs`

Dispatches every `Node` variant during layout (`Ctx::node`), aligning math accents via OpenType `TopAccentAttachment`, drawing over/underbars, assembling horizontal curly braces with optional script labels, striking diagonal `\cancel` lines, stretching `\xrightarrow` bodies, zeroing `\phantom` ink, and framing `\boxed` equations.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_nodes.rs"
```

### Step 14 · `crates/stage/src/tex_prose.rs`

Provides the three public TeX layout entry points: `typeset` for display/inline formulas, `prose` for greedy word-wrapped narration paragraphs mixing `NewCM10-Book`, `**bold**`, and inline `$...$` math on shared baselines, and `code` for `NewCMMono10-Book` listings with dimmed `#` comments.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_prose.rs"
```

### Step 15 · `crates/stage/src/tex.rs`

Re-exports the clean public `tex` API (`Expr`, `Prim`, `Rgba`, `Shape`, `hex`, `normalize_key`, `typeset`, `prose`, and `code`) consumed by matrices, slide layout, labels, and tests.

```rust
--8<-- "laika_viewer/crates/stage/src/tex.rs"
```

### Step 16 · `crates/stage/src/tween.rs`

Implements Perlin's C2-continuous quintic `smootherstep` (`6t^5 - 15t^4 + 10t^3`), symmetric `there_and_back` highlight pulses, premultiplied-alpha colour blending (`mix`), and the generic `Tween<T>` / `Lerp` interpolator used by 3D points, 2D slide blocks, colours, and cameras.

```rust
--8<-- "laika_viewer/crates/stage/src/tween.rs"
```

### Step 17 · `crates/stage/src/eval.rs`

Evaluates arithmetic and geometric expressions (`mid`, `lerp`, `len`, `dist`, `unit`, `norm`, `sqrt`, `abs`, `x`/`y`/`z`) over live named 3D `Points`, resolving `Pos` coordinates and expanding `{=expr:.k}` placeholders inside dynamic TeX strings without `-0.000` sign flicker.

```rust
--8<-- "laika_viewer/crates/stage/src/eval.rs"
```

### Step 18 · `crates/stage/src/net.rs`

Implements the `compas_fd` Force Density Method equilibrium solver (`Schek 1974`, `Linkwitz`): `Net` stores free/fixed nodes, branch connectivity, force densities `q`, and loads `p`, builds $C$ and $D = C^T Q C$, and solves $D_N \mathbf{x}_N = \mathbf{p}_N - D_F \mathbf{x}_F$ via in-place Gaussian elimination (`eliminate`).

```rust
--8<-- "laika_viewer/crates/stage/src/net.rs"
```

### Step 19 · `crates/stage/src/net_matrices.rs`

Materializes all `15` named Force Density matrices (`C`, `CN`, `CF`, `Q`, `q`, `L`, `l`, `f`, `DN`, `DF`, `U`, `xF`, `xN`, `p`, `b`) from a `Net`—automatically switching matrices larger than `14 × 14` to compact sparsity `pattern` views—and formats node/cable identifiers as TeX subscripts (`tex_name`).

```rust
--8<-- "laika_viewer/crates/stage/src/net_matrices.rs"
```

### Step 20 · `crates/stage/src/deck_types.rs`

Defines the declarative YAML presentation AST (`Index`, `Chapter`, `Grid`, `Slide`, `Step`, `Action`, `Kind`, `ObjSpec`, `Content`, `RowItem`, `MatrixSpec`, `FlatSpec`, `CameraSpec`, `Pos`, `Scalar`, `Theme`, and `Override`) plus `PINNED` 3D image markers.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_types.rs"
```

### Step 21 · `crates/stage/src/deck_values.rs`

Provides panic-free `serde_yaml_ng::Value` readers (`text`, `num`, `strings`, `pair`, `triple`), compact `3`-decimal float formatting (`num_text`), `Pos` / `CameraSpec` decoders, and recursive chapter `image:` asset discovery (`pictures`).

```rust
--8<-- "laika_viewer/crates/stage/src/deck_values.rs"
```

### Step 22 · `crates/stage/src/deck_palette.rs`

Defines the canonical `Theme::Light` (`#ffffff` paper) and `Theme::Dark` (`#000000` ground) colour tokens—including `pos` pink (`#ff5c9a`), `neg` blue (`#4c9bff`), `yellow` (`#ffc400`), `load` (`#007bc4`), and pastel washes—and merges per-chapter `palette:` overrides.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_palette.rs"
```

### Step 23 · `crates/stage/src/deck_matrix_flat.rs`

Parses YAML `matrix:` specifications (resolving either named `Net` matrices or custom TeX row tables with per-cell colour overrides) and 2D orthographic `drawing:` primitives (`FlatSpec`: lines, arrows, polygons, circles, points, and labels).

```rust
--8<-- "laika_viewer/crates/stage/src/deck_matrix_flat.rs"
```

### Step 24 · `crates/stage/src/deck_content.rs`

Parses all `14` Stage content variants (`point`, `line`, `arrow`, `polyline`, `polygon`, `cuboid`, `drawing`, `label`, `tex`, `text`, `code`, `image`, `matrix`, `row`) into `ObjSpec` records, supporting 3D-pinned labels/images and `eq` / `then` equation shorthands.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_content.rs"
```

### Step 25 · `crates/stage/src/deck_net.rs`

Compiles chapter-level `net:` declarations (`grid: [n, m]` or explicit `free` / `fixed` / `cables` maps), generates `show: net` and 6-stop `show: forces` colour/width-ranked cable visualizations, and expands `solve:` into synchronized 3D node-motion `Move` actions.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_net.rs"
```

### Step 26 · `crates/stage/src/deck_fill.rs`

Expands reusable chapter `blocks:` templates (`$hole` parameter substitution in `filled`) and compiles the `fill` and `reveal` pedagogical macros that fly 3D node coordinates or connectivity signs into `MatrixSpec` rows while pulsing corresponding 3D cables.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_fill.rs"
```

### Step 27 · `crates/stage/src/deck_macros.rs`

Expands five domain-specific structural teaching macros into timed primitive actions: `project` (Monge axis drop-lines and components), `walk` (head-to-tail 3D/TNA force-polygon closure), `node` (free-node valence highlight), `eliminate` (Gaussian pivot row sweep), and `multiply` (row-by-column inner-product animation).

```rust
--8<-- "laika_viewer/crates/stage/src/deck_macros.rs"
```

### Step 28 · `crates/stage/src/deck_actions.rs`

Parses all `19` primitive YAML action verbs (`add`, `remove`, `morph`, `derive`, `fly`, `indicate`, `box`, `color`, `move`, `camera`, `wait`, `set`, `dim`, `undim`, `clear`, `show`, `hide`, `play`, `write`) along with per-action `with:`, `delay:`, and `duration:` timing modifiers.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_actions.rs"
```

### Step 29 · `crates/stage/src/deck_step.rs`

Compiles each slide `steps:` mapping into an ordered `Step` of `Action`s—expanding `$block` macro invocations, step-level shorthands (`eq`, `then`, `becomes`, `show`, `solve`, `fill`, `reveal`, ...), and explicit `do:` action lists while tracking the chapter's active equation ID.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_step.rs"
```

### Step 30 · `crates/stage/src/deck_parse.rs`

Parses `index.yaml` manifests (`index`) and chapter `.yaml` files (`chapter`), assembling chapter palettes, named 3D points, `Net` instances, reference grids, camera defaults, `split` ratios, and `Slide` / `Step` trees.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_parse.rs"
```

### Step 31 · `crates/stage/src/deck.rs`

Re-exports the public `deck` module surface (`Index`, `Chapter`, `Slide`, `Step`, `Action`, `Kind`, `Content`, `Theme`, palette builders, and `index` / `chapter` / `pictures` parsers).

```rust
--8<-- "laika_viewer/crates/stage/src/deck.rs"
```

### Step 32 · `crates/stage/src/run_types.rs`

Defines the `1600 × 900` authoring canvas metrics (`W`, `H`, `TOP`, `BOTTOM`, `MARGIN`), pixel-space `DPrim` and `Draw` display commands, active `Fx` / `Anim` effects (`Appear`, `Morph`, `Transfer`, `Pulse`, `Box`, `Vanish`), and the central `Stage` runtime struct.

```rust
--8<-- "laika_viewer/crates/stage/src/run_types.rs"
```

### Step 33 · `crates/stage/src/object.rs`

Manages live `Obj` instances on a `Stage` slide—evaluating `{=expr}` templates against tweened 3D `PointSet` coordinates and resolving sub-object selectors (`M[r,c]`, `M[r,:]`, `eq{part}`, `row/item`) for targeted styling and morphing.

```rust
--8<-- "laika_viewer/crates/stage/src/object.rs"
```

### Step 34 · `crates/stage/src/view.rs`

Implements orthographic camera interpolation (`Cam::lerp` with log-space zoom), `View::project` (delegating to the GPU `Lens` when bound), and `Stage::camera_for` automatic 3D bounding-box framing inside the active `split` viewport.

```rust
--8<-- "laika_viewer/crates/stage/src/view.rs"
```

### Step 35 · `crates/stage/src/geometry.rs`

Defines `Spatial` / `SpatialKind` 3D scene descriptors, evaluates smoothly morphed 3D geometry via `laika_rs` (`Point::lerp`, `Line::lerp`, `Polyline::morph`) and 12-edge `cuboid` wireframes, and computes exact Liang–Barsky segment-rectangle intersection lengths (`clip_len`).

```rust
--8<-- "laika_viewer/crates/stage/src/geometry.rs"
```

### Step 36 · `crates/stage/src/labels.rs`

Places 3D-anchored TeX labels (`Stage::place_labels`) by scoring `16` angles × `2` distance rings (`9 px` and `22 px`, cleared perpendicular to attached cables) against prior labels, projected cables (`clip_len`), node discs, and slide boundaries with a `-15` stability bonus for the current slot.

```rust
--8<-- "laika_viewer/crates/stage/src/labels.rs"
```

### Step 37 · `crates/stage/src/matrix.rs`

Compiles `MatrixSpec` tables into rounded-cell `Expr` primitives (`Stage::matrix`) with pink (`+`) and blue (`−`) sign fills, automatic BT.601 luminance-contrasted cell ink, `> 14 × 14` sparsity pattern squares, row/column TeX headers, bottom titles, and slice group maps.

```rust
--8<-- "laika_viewer/crates/stage/src/matrix.rs"
```

### Step 38 · `crates/stage/src/layout.rs`

Lays out the 2D right-hand slide column (`Stage::relayout`), caching compiled TeX `Expr`s, arranging horizontal `row:` items, aligning consecutive `=` equation groups on a shared relation axis, auto-scaling wide blocks to fit column margins, and scrolling tall stacks smoothly.

```rust
--8<-- "laika_viewer/crates/stage/src/layout.rs"
```

### Step 39 · `crates/stage/src/morph.rs`

Implements Longest-Common-Subsequence (`lcs`) primitive matching (`match_prims`), shape/colour interpolation (`lerp_prim`), and `Stage::morph_to` so formulas, `row:` blocks, and 3D curves morph smoothly across steps.

```rust
--8<-- "laika_viewer/crates/stage/src/morph.rs"
```

### Step 40 · `crates/stage/src/actions_apply.rs`

Executes structural step actions (`Stage::apply` for `Add`, `Remove`, `Clear`, `Morph`, and `Set`), snapshotting vanishing blocks for smooth fade-outs and updating individual matrix cells (`M[r,c]`) in place with luminance-aware text recolouring.

```rust
--8<-- "laika_viewer/crates/stage/src/actions_apply.rs"
```

### Step 41 · `crates/stage/src/actions_style.rs`

Executes styling, highlight, visibility, motion, and camera actions (`Indicate`, `Box`, `Color`, `Move`, `Camera`, `Dim`/`Undim`, `Show`/`Hide`, `Play`), including automatic co-highlighting of matching matrix titles (`matrix_name_key`) when formula parts are coloured.

```rust
--8<-- "laika_viewer/crates/stage/src/actions_style.rs"
```

### Step 42 · `crates/stage/src/actions_transfer.rs`

Implements `apply_derive` and `apply_fly`, matching source primitives from equations, 3D labels, or matrix cells via `match_prims` and launching `Fx::Morph` or `Fx::Transfer` animations so terms visibly fly across the slide into their destination slots.

```rust
--8<-- "laika_viewer/crates/stage/src/actions_transfer.rs"
```

### Step 43 · `crates/stage/src/flat.rs`

Materializes 2D orthographic `drawing:` constructions (`Stage::flat_draws`)—growing lines, Session Viewer `24.0 × 0.60` full-width solid arrowheads trimmed cleanly to node circle rims, filled polygons, `48`-segment circles, paper-cored open-ring vertices, and offset TeX labels for Monge projections and force polygons.

```rust
--8<-- "laika_viewer/crates/stage/src/flat.rs"
```

### Step 44 · `crates/stage/src/draw.rs`

Converts live `Obj` state into pixel-space `DPrim` vectors (`prims_of`), builds `24`-vertex rounded rectangle contours (`rounded`), snapshots outgoing objects (`snapshot`), and computes tight animated `box:` highlight frames (`box_outline`).

```rust
--8<-- "laika_viewer/crates/stage/src/draw.rs"
```

### Step 45 · `crates/stage/src/run_overlays.rs`

Appends active `Fx::Vanish`, `Fx::Morph`, and `Fx::Transfer` animation overlays (`append_morph_overlays`) onto each synthesized frame, interpolating paired `DPrim` shapes along quintic `smooth` curves while cross-fading unmatched primitives.

```rust
--8<-- "laika_viewer/crates/stage/src/run_overlays.rs"
```

### Step 46 · `crates/stage/src/run_frame.rs`

Synthesizes one complete display frame (`Stage::frame`) at timestamp `now`: refreshing dynamic `{=expr}` formulas, building the 3D `objects3` list (reference grid, ghost trails, cables, arrows, nodes), running `place_labels`, and emitting 2D column `Draw` primitives plus morph overlays.

```rust
--8<-- "laika_viewer/crates/stage/src/run_frame.rs"
```

### Step 47 · `crates/stage/src/run_step.rs`

Schedules sequential and parallel (`with: true`) actions within each slide step (`Stage::begin`, `duration`, `finish`) and advances active tweens and queued actions on every millisecond clock tick (`Stage::tick`).

```rust
--8<-- "laika_viewer/crates/stage/src/run_step.rs"
```

### Step 48 · `crates/stage/src/run_nav.rs`

Implements `Stage` lifecycle and navigation (`new`, `next`, `prev`, `slide`, `chapter_go`, deterministic step `rebuild`, 1-based URL deep-linking via `open_at`, and live `Light`/`Dark` ground swapping via `set_theme` without losing step progress).

```rust
--8<-- "laika_viewer/crates/stage/src/run_nav.rs"
```

### Step 49 · `crates/stage/src/check.rs`

Computes exact ink bounding boxes (`Stage::bounds`, `bbox`, `item_boxes`) across glyphs, rules, strokes, and pictures, and detects unintended 2D/label collisions (`Stage::overlaps`) enforced across the deck corpus in `cargo test`.

```rust
--8<-- "laika_viewer/crates/stage/src/check.rs"
```

### Step 50 · `crates/stage/src/run.rs`

Re-exports the concise public `run` facade (`Stage`, `Draw`, `DPrim`, `W`, and `H`).

```rust
--8<-- "laika_viewer/crates/stage/src/run.rs"
```

### Step 51 · `crates/stage/src/paint_atlas.rs`

Manages the `2048 × 2048` shelf-packed `egui` glyph & halo texture `Atlas`—rasterizing unhinted `swash` outline coverage masks (`rasterize_mask`), dilating subpixel Euclidean contour halos (`dilate_alpha`), decoding straight-RGBA PNG `Picture`s, and embedding ETH Zurich and BRG marks.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_atlas.rs"
```

### Step 52 · `crates/stage/src/paint_frame.rs`

Maps the `1600 × 900` slide space onto arbitrary desktop or mobile viewports (`Frame::new` letterboxing widescreen monitors and `Frame::stacked` splitting upright portrait screens into a top 3D viewport `rect_3d` and bottom 2D column `rect_2d`).

```rust
--8<-- "laika_viewer/crates/stage/src/paint_frame.rs"
```

### Step 53 · `crates/stage/src/paint_prims.rs`

Batches textured `swash` glyph quads and `4.5 px` Euclidean background halos into a single `egui::Mesh` (`Out`) alongside anti-aliased rounded cell rectangles, stroked/dashed paths, and embedded PNG `Picture` quads.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_prims.rs"
```

### Step 54 · `crates/stage/src/paint_logos.rs`

Paints the bottom-right ETH Zurich | Block Research Group institutional marks (`logos`), trims 3D projected arrow tips to open-node circle rims (`paint_spatial_markers`, `ARROWHEAD_ASPECT = 0.60`), and exposes `paint_expr_at` so external 3D CAD views can stamp haloed OpenType `MATH` TeX labels directly onto any `egui::Painter`.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_logos.rs"
```

### Step 55 · `crates/stage/src/paint_slide.rs`

Renders a full `Stage` frame (`paint_with_options`) with 4-layer spatial compositing (`3D WebGPU lines` -> `Draw::Label halos` -> `paint_spatial_markers` (`0.60`-aspect arrowheads + open-ring nodes) -> `Draw::Label glyph ink`) so adjacent node label halos (`i (0, 0, z_i)`) never clip incoming arrowheads (`P_i`), followed by the 2D paper column, headers, `say` narration, and progress bar.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_slide.rs"
```

### Step 56 · `crates/stage/src/paint.rs`

Re-exports the public `paint` API (`Atlas`, `Frame`, `Picture`, `dilate_alpha`, `picture`, `c32`, `paint`, `paint_with_options`, and `paint_expr_at`).

```rust
--8<-- "laika_viewer/crates/stage/src/paint.rs"
```

### Step 57 · `crates/stage/src/spatial_geom.rs`

Provides 3D geometry helpers for `Scene3`: alpha-over-ground colour premultiplication (`over`), partial-reveal polyline trimming (`trim_polyline`), and zoom-adaptive world-space dashed line subdivision (`push_dashed_segment`).

```rust
--8<-- "laika_viewer/crates/stage/src/spatial_geom.rs"
```

### Step 58 · `crates/stage/src/spatial.rs`

Implements `Scene3`, synchronizing `Stage`'s orthographic camera and `objects3` list (`Point`, `Line`, `Arrow` shafts trimmed cleanly behind node rims and `24 px` `0.60`-aspect heads via `trim_arrow_endpoints`, dashed segments, and `Polyline`s scaled by `MM_PER_METRE`) into a dedicated `laika_viewer_doc::Document` and returning the live `2 × 4` `Lens`.

```rust
--8<-- "laika_viewer/crates/stage/src/spatial.rs"
```

### Step 59 · `crates/stage/src/presentation.rs`

Unites `Stage`, `Atlas`, and `Frame` inside `Presentation`, handling keyboard navigation (`Space`/`→`/`←` step, `↓`/`↑` slide, `1..9` chapter, `R` camera reset, `T` light/dark theme toggle) and loading multi-chapter YAML + PNG decks from disk (`load_local`) or prefetched memory (`from_sources`).

```rust
--8<-- "laika_viewer/crates/stage/src/presentation.rs"
```

### Step 60 · `crates/stage/src/tests.rs`

Verifies OpenType `MATH` fraction-axis alignment, `{{part}}` key preservation, unknown-command reporting, nested `eq`/`then` YAML options, `{=expr}` evaluation, light/dark palette symmetry, pink/blue/yellow matrix luminance contrast, Euclidean `dilate_alpha` halos, and landscape/portrait `Presentation::paint` execution.

```rust
--8<-- "laika_viewer/crates/stage/src/tests.rs"
```

### Step 61 · `crates/stage/src/deck_tests.rs`

Steps deterministically through every chapter and step of all `14` Stage decks in `examples/stage/`—including full `60 fps` `16 ms` playthroughs, `Light`/`Dark` theme swaps, `CN`/`CF` matrix header co-highlighting, zero settled 2D/label overlaps, and sub-pixel TNA label-to-cable segment clearance.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_tests.rs"
```

## Run and observe

Run all `13` unit and full-corpus playthrough tests across `examples/stage/*`, lint `laika-viewer-stage` under `-D warnings`, and verify clean `wasm32` compilation:

```sh
cargo test -p laika-viewer-stage --target x86_64-unknown-linux-gnu
cargo clippy -p laika-viewer-stage --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo check -p laika-viewer-stage --target wasm32-unknown-unknown
```

Serve the WebAssembly bundle (`trunk serve --port 8770`) and open the interactive Block Research Group form-finding decks directly in Chrome WebGPU:

- **Thrust Network Analysis (`compas_tna`):** `http://127.0.0.1:8770/?stage=thrust-network_analysis_one_node&data=off` — step with `Space` or `ArrowRight` through the 3D compression tripod, horizontal reciprocal polygon $\Gamma^*$, and boxed vertical-thrust tangent relation while orbiting the left WebGPU viewport live!
- **Force Density Matrices (`compas_fd`):** `http://127.0.0.1:8770/?stage=force-density-matrices&data=off` — step across chapters `1..7` (`1`–`7` keys) to watch `C` split into pink/blue `CN` and `CF` blocks, assemble $D_N = C_N^T Q C_N$, solve the `10 × 10` (`100`-node) upward-loaded cable cushion, and press `T` to toggle white paper and dark ground live.

## Predict and try

Open `http://127.0.0.1:8770/?stage=force-density-matrices&data=off&chapter=7&step=1`, press `ArrowRight` to solve the `10 × 10` cable-net pillow, and drag the left 3D viewport to orbit:

- Because `Net::matrix` switches automatically to `pattern: true` whenever `rows > 14 || cols > 14`, the `180 × 100` incidence matrix $\mathbf{C}$ renders as a crisp rounded sparsity diagram of pink (`+1`) and blue (`-1`) non-zeros rather than `18,000` tiny text cells.
- While you orbit the 3D cushion on the left WebGPU viewport, `Scene3::sync_camera` recomputes `Lens { a, b }` every frame from `doc.camera.basis()`, keeping every 3D open-ring node marker and haloed TeX label glued to its exact 3D vertex without crossing adjacent cables.

## Question and answer

**Why does `Stage` pair OpenType `MATH` glyph primitives by Longest-Common-Subsequence (`lcs`) over `Shape::ident()` after matching `{{part}}` spans, instead of cross-fading whole equation bitmaps?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider morphing $\mathbf{C}_N^T \mathbf{Q} \mathbf{C}_N \mathbf{x}_N + \mathbf{C}_N^T \mathbf{Q} \mathbf{C}_F \mathbf{x}_F = \mathbf{p}_N$ into $\mathbf{D}_N \mathbf{x}_N = \mathbf{p}_N - \mathbf{D}_F \mathbf{x}_F$. Cross-fading two raster images blurs every symbol in place and obscures which algebraic terms were substituted or moved across `=`.

    **The answer:** Because `tex_box.rs` emits each glyph and fraction rule as a vector-positioned `Prim` with a deterministic `(font, gid)` identity and optional `{{part}}` tag, `match_prims` pairs $\mathbf{x}_N$, $=$, $\mathbf{p}_N$, and $\mathbf{x}_F$ directly between steps and interpolates `(x, y, size, color)` via `lerp_prim`—re-rasterizing crisp `swash` glyphs at target pixel sizes while shared terms physically glide across the equality sign!

## Validation

Verified via `cargo test -p laika-viewer-stage --target x86_64-unknown-linux-gnu` (`13/13` unit and `14`-deck corpus playthrough, `60 fps` settlement, zero-overlap, and TNA segment-clearance tests passing), `cargo clippy -p laika-viewer-stage --all-targets -- -D warnings` (`0` warnings, `0` `unwrap`/`unsafe` in production modules), `cargo check -p laika-viewer-stage --target wasm32-unknown-unknown`, and interactive browser verification on `?stage=thrust-network_analysis_one_node&data=off` and `?stage=force-density-matrices&data=off`.
