# Tutorial 12 · Interactive Stage presentations, OpenType MATH TeX typesetter and BRG form-finding decks

## Goal

Build the `L6` `laika-viewer-stage` presentation crate (`61` files, every file `<= 278` lines) combining an embedded **OpenType `MATH` TeX typesetter** (`NewCMMath-Book.otf` via `ttf-parser` + `swash` glyph/halo atlas), **Longest-Common-Subsequence (`LCS`) formula morphing**, **pink/blue/yellow rounded-cell stiffness & equilibrium matrices**, a live **`compas_fd` Force Density & `compas_tna` Thrust Network Analysis** solver, and a **3D-Left / 2D-Right `Scene3` WebGPU bridge** with `16`-direction collision-avoiding 3D `$TeX$` labels across all `14` interactive YAML decks in `examples/stage/`.

![Interactive Thrust Network Analysis & Force Density Stage presentation: 3D form and force diagrams on the left, OpenType MATH TeX equations and matrices on the right](../screenshots/tutorials/t13.png)

## How it works

`laika-viewer-stage` authors interactive structural-mechanics and computer-graphics lectures on a virtual `1600 × 900` slide canvas (`Frame` letterboxes widescreen displays and automatically stacks 3D-on-top / 2D-below on upright portrait viewports) driven by four tightly coupled subsystems:

1. **OpenType `MATH` Table, `swash` Glyph Atlas & 4-Layer Spatial Halo Compositing (`font.rs`, `tex_box.rs`, `tex_frac_delim.rs`, `tex_stretch.rs`, `paint_atlas.rs`, `paint_slide.rs`):** `Fonts::embedded()` parses four bundled New Computer Modern `8.1.1` faces (`MATH`, `TEXT`, `BOLD`, `MONO`) via `ttf-parser` with zero runtime filesystem or network I/O, normalizing all `42` OpenType `MATH` constants (`AxisHeight`, `FractionNumeratorShiftUp`, `RadicalVerticalGap`, `SubSuperscriptGapMin`, and `MathVariants` `Part` connector overlaps) into `em` units. `Ctx` lays out Knuth `1/18 em` (`mu`) spaced horizontal atom lists, axis-centered fractions, stretched radicals, and multi-piece extensible delimiters into positioned `Prim` lists. On demand, `Atlas` rasterizes unhinted `swash` alpha masks into a shelf-packed `2048 × 2048` linear-filtered `egui` texture alongside Euclidean-dilated (`dilate_alpha`) readability halos, while `paint_slide.rs` composites the 3D pane in strict 4-layer order so white label halos sit *below* unclipped `24 px` (`0.60`-aspect) node-rim arrowheads and crisp glyph ink sits on top.
2. **LCS Formula Morphing & Coloured Rounded Matrices (`morph.rs`, `matrix.rs`):** When one equation transitions to the next (`becomes`, `then`, `morph`, `derive`, `fly`), `match_prims` pairs explicit selector mappings first, matches shared `{{part}}` TeX sub-formulas second, and runs dynamic-programming Longest-Common-Subsequence (`lcs`) over `64`-bit `Shape::ident()` glyph/rule keys last—so shared symbols glide smoothly along Perlin quintic `smootherstep` trajectories while outgoing primitives fade out and newly introduced terms fade in. `Stage::matrix` typesets rounded-cell matrices with vivid pink (`#ff5c9a`) positive cells, blue (`#4c9bff`) negative cells, neutral zero cells, yellow (`#ffc400`) active highlights, automatic BT.601 luminance ink contrast (`0.299 R + 0.587 G + 0.114 B`), and compact `pattern` squares whenever `rows > 14 || cols > 14`.
3. **Schek's `compas_fd` Force Density & Block's `compas_tna` Thrust Network Analysis (`net.rs`, `net_matrices.rs`, `eval.rs`, `deck_macros.rs`):** Chapters declare cable nets (`net:`) or parametric 3D points evaluated live through `eval::eval` (`mid`, `lerp`, `len`, `dist`, `unit`, `norm`, and `{=expr:.k}` TeX interpolation). Prescribing branch force-to-length ratios $q_k = f_k / \ell_k$ (Schek 1974; Linkwitz) linearizes nonlinear 3D cable-net statics into $D_N \mathbf{x}_N = \mathbf{p}_N - D_F \mathbf{x}_F$ with weighted Laplacian $D_N = C_N^T Q C_N$ and anchor coupling $D_F = C_N^T Q C_F$. `Net::solve` factors this system via Gaussian elimination (`eliminate`), exposing `15` named live matrices (`C`, `CN`, `CF`, `Q`, `q`, `L`, `l`, `f`, `DN`, `DF`, `U`, `xF`, `xN`, `p`, `b`), while `project` and `walk` macros construct Block's Thrust Network Analysis reciprocal form ($\Gamma$) and horizontal force ($\Gamma^*$) diagrams.
4. **Split 3D-Left / 2D-Right `Scene3` Bridge & Interactive Systems Decks (`spatial.rs`, `view.rs`, `labels.rs`):** Each frame, `Scene3::sync_camera` locks a dedicated `laika_viewer_doc::Document` into orthographic unlit flat CAD shading (`show_grid = false`, `shadows = false`) aligned to the left `rect_3d` pane and returns the exact `2 × 4` affine `Lens` (`a * p + b`) mapping 3D world metres onto the `1600 × 900` slide canvas. `Scene3::sync_objects` populates flat-colored `laika_rs` `Point`, `Line` (trimmed behind node rims and `24 px` arrowheads), and `Polyline` entities on the left WebGPU pane while `Stage::place_labels` scores `16` compass directions × `2` distance rings (`9 px` and `22 px`) so `$TeX$` `Text` anchors never cross cables—powering both structural BRG form-finding decks and viewer architecture decks such as `examples/stage/tutorials-interaction/11-clouds.yaml` (Potree octree screen-space error $\varepsilon_{\mathrm{px}} > 2\,\mathrm{px}$ and Reverse-Z Eye-Dome Lighting $S_{\mathrm{EDL}}(p)$).

![OpenType MATH glyph construction, LCS formula morphing, Force Density / TNA equilibrium, and 3D-Left / 2D-Right Lens synchronization](../screenshots/tutorials/explain-13-stage.png)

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

## Core code walkthrough

### OpenType `MATH` fraction & radical layout (`crates/stage/src/tex_frac_delim.rs:7:76`)

```rust
--8<-- "laika_viewer/crates/stage/src/tex_frac_delim.rs:7:76"
```

`Fonts::embedded()` (`font.rs`) normalizes all `42` OpenType `MATH` constants in `NewCMMath-Book.otf` by `units_per_em()` once at startup. Here in `tex_frac_delim.rs`, `Ctx::frac` centers the fraction rule (`rect(pad, axis + t / 2.0, w, t)`) directly on `c.axis` (`AxisHeight`) while enforcing `num_up_display` / `den_down_display` baseline shifts and `num_gap_display` / `den_gap_display` ink clearances; `Ctx::sqrt` typesets the radicand in cramped style (`st.cramp()`), stretches `'√'` vertically through `MathVariants` discrete glyphs or overlapped `Part` extenders (`stretch_v`), and joins its surd apex to a `radical_rule`-thick horizontal vinculum; and `delim_box` sizes `\left..\right` fences symmetrically around `c.axis`. Downstream in `paint_atlas.rs`, `Atlas` rasterizes unhinted `swash` coverage masks into a `2048 × 2048` alpha texture alongside Euclidean-dilated (`dilate_alpha`) readability halos.

### 4-layer spatial halo, `24 px` (`0.60`-aspect) arrowhead & glyph compositing (`crates/stage/src/paint_slide.rs:92:121`)

```rust
--8<-- "laika_viewer/crates/stage/src/paint_slide.rs:92:121"
```

When a 3D node carries both an incoming force vector (`P_i`) and an adjacent coordinate label (`i (0, 0, z_i)`), drawing haloed labels in one pass after arrowheads would paint the label's `dilate_alpha` white halo over the arrow tip. `paint_with_options` solves this cleanly with strict **4-layer spatial compositing** inside `rect_3d`: **(1)** WebGPU renders flat-colored 3D `Line`/`Polyline` shafts into the background viewport (`Scene3`), **(2)** `halo_prim` stamps every `Draw::Label` white/ground halo *first*, **(3)** `paint_spatial_markers` (`paint_logos.rs`) draws unclipped `24 px` (`ARROWHEAD_LENGTH = 24.0`, `ARROWHEAD_ASPECT = 0.60`) solid arrowheads trimmed cleanly to open-ring node circle rims (`trim_arrow_endpoints`), and **(4)** `prim` stamps crisp `swash` glyph ink on top—followed by `panel_draws` on the right-hand 2D paper column.

### Schek's (1974) Force Density equilibrium & TNA form/force duality (`crates/stage/src/net.rs:118:162`)

```rust
--8<-- "laika_viewer/crates/stage/src/net.rs:118:162"
```

With branch-node incidence blocks $C_N$ (free nodes) and $C_F$ (fixed anchors) storing `+1` at branch tails and `-1` at branch tips, prescribing constant force densities $q_k = f_k / \ell_k$ turns nonlinear 3D pin-jointed equilibrium into Schek's (1974) linear system $D_N \mathbf{x}_N = \mathbf{p}_N - D_F \mathbf{x}_F$. `Net::density` accumulates $D_N = C_N^T Q C_N$ and $D_F = C_N^T Q C_F$ directly over non-zero cable incidences, `Net::rhs` forms $\mathbf{b} = \mathbf{p}_N - D_F \mathbf{x}_F$ across $[x, y, z]$ simultaneously, and `Net::solve` factors $D_N \mathbf{x}_N = \mathbf{b}$ into upper-triangular $U$ (`eliminate`). `net_matrices.rs` exposes all `15` live pink/blue/yellow matrices (`C`, `CN`, `CF`, `Q`, `q`, `L`, `l`, `f`, `DN`, `DF`, `U`, `xF`, `xN`, `p`, `b`), while `deck_macros.rs` (`project`, `walk`) animates Block's Thrust Network Analysis (`compas_tna`) reciprocal duality $\Gamma \leftrightarrow \Gamma^*$, closing head-to-tail horizontal force polygons in lockstep with 3D funicular arch/vault thrusts.

### 3D-Left / 2D-Right `Scene3` `Lens` & interactive `11-clouds.yaml` deck (`crates/stage/src/spatial.rs:41:111`)

```rust
--8<-- "laika_viewer/crates/stage/src/spatial.rs:41:111"
```

`Scene3::sync_camera` locks `self.doc.camera` into orthographic unlit flat CAD shading, converts slide-space zoom (`cam.zoom * stage.user[2] * scene_side.k`) into physical camera distance in metres, shifts `target_m` along the camera's `(right, up)` basis so `stage.origin()` lands inside `rect_3d`, and returns the exact `2 × 4` affine `Lens` (`a * p + b`) projecting 3D metres onto `1600 × 900` slide coordinates—even while the user orbits the left WebGPU pane! `Scene3::sync_objects` emits flat-colored millimetre-scaled `Point`, `Line`, and `Polyline` entities on the left while `labels.rs` (`Stage::place_labels`) anchors `$TeX$` `Text` labels around `16` compass directions, paired with LCS-morphed derivations and matrices on the right. Beyond structural statics, the exact same split engine powers `examples/stage/tutorials-interaction/11-clouds.yaml`, pairing nested 3D octree `cuboid` wireframes (`rootBox`, `midBox`, `leafBox`) and eye ray $\mathbf{e} \to \text{NEAR\_C}$ on the left WebGPU pane with Potree octree screen-space error $\varepsilon_{\mathrm{px}} = \frac{s_{\mathrm{node}} \cdot f_{\mathrm{px}}}{\|\mathbf{c}_{\mathrm{node}} - \mathbf{e}\|} > \tau_{\mathrm{lod}}$ ($\tau_{\mathrm{lod}} = 2.0\,\mathrm{px}$) and Reverse-Z log-depth Eye-Dome Lighting $S_{\mathrm{EDL}}(p) = \exp\!\left(-k \sum_{q \in N_4(p)} \max(0, \log_2 z_p - \log_2 z_q)\right)$ on the right!

## Build

> **Part I — Crate Manifest, Embedded `NewCM` OpenType `MATH` Fonts & TeX Typesetter (`Steps 1–15`)**
> Parse bundled New Computer Modern `8.1.1` `.otf` tables (`MATH` constants + `MathVariants`) and build the complete zero-I/O TeX lexer, parser, Knuth `mu`-spaced box engine, extensible delimiter assembler, and prose/code layout facade.

### Step 1 · `crates/stage/Cargo.toml`

- **What you're building:** `L6` `laika-viewer-stage` manifest linking `laika_rs`, `laika-viewer-{model,geometry,doc}`, `egui`, `ttf-parser` (`opentype-layout`), `swash`, `serde`, `serde_yaml_ng`, and `png`.
- **Key invariant:** Keeping `eframe` and `winit` out of `crates/stage` lets every deck run headlessly in native `cargo xtest` and compile cleanly for `wasm32-unknown-unknown`.
- **Watch out for:** Inherit `[lints] workspace = true` (`unsafe_code = "deny"`, zero `unwrap`/`expect`/`panic` in production modules).

```toml
--8<-- "laika_viewer/crates/stage/Cargo.toml"
```

### Step 2 · `crates/stage/src/lib.rs`

- **What you're building:** Crate root wiring all `60` Stage submodules and re-exporting `Fonts`, `Atlas`, `Frame`, `Picture`, `paint_expr_at`, `Presentation`, `Stage`, `Scene3`, and `matrix_name_key`.
- **Key invariant:** `paint_expr_at` and `Atlas` are exported at the crate root so [Tutorial 13](tutorial-twelve-web.md)'s `CadTextPainter` can render haloed `$TeX$` annotations directly over standard 3D CAD viewports too.
- **Watch out for:** Gate `deck_tests` and `tests` behind `#[cfg(test)]`.

```rust
--8<-- "laika_viewer/crates/stage/src/lib.rs"
```

### Step 3 · `crates/stage/src/font_types.rs`

- **What you're building:** `FontId` indices (`MATH = 0`, `TEXT = 1`, `BOLD = 2`, `MONO = 3`), bundled asset filenames `FILES`, `Constants` storing all `42` OpenType `MATH` parameters normalized to `em`, glyph ink-box `Metrics`, and extensible `Part` / `Construction` descriptors.
- **Key invariant:** Expressing every metric in font-size-independent `em` (`1.0 == font_size_px`) keeps `tex_*` layout `100%` resolution-independent until final pixel rasterization.
- **Watch out for:** Distinguish glyph typographic advance `adv` from tight ink bounding box `[x0, y0, x1, y1]` so delimiter centering and collision checks measure true ink bounds.

```rust
--8<-- "laika_viewer/crates/stage/src/font_types.rs"
```

### Step 4 · `crates/stage/src/font.rs`

- **What you're building:** `Fonts::embedded()` embedding the four `NewCM` `8.1.1` `.otf` subsets via `include_bytes!`, parsing `NewCMMath-Book.otf`'s OpenType `MATH` constants, `MathGlyphInfo` (italic corrections & top-accent attachments), and `MathVariants` tables with `ttf-parser`.
- **Key invariant:** Zero runtime filesystem or network font loading—native tests and WebAssembly share bit-identical glyph IDs and `MATH` constants.
- **Watch out for:** Divide every raw font design-unit value by `face.units_per_em()` once during construction.

```rust
--8<-- "laika_viewer/crates/stage/src/font.rs"
```

### Step 5 · `crates/stage/src/tex_types.rs`

- **What you're building:** TeX token (`Tok`), math font `Variant`, Knuth display/text/script/scriptscript `Style` hierarchy, `8`-class math atom `Class`, AST `Node`, and laid-out output primitives (`Shape`, `Prim`, `Expr`).
- **Key invariant:** `Shape::ident()` hashes `(FontId, glyph_id)` or rule aspect into a deterministic `u64` so `morph.rs` can pair identical symbols across steps via `LCS`.
- **Watch out for:** Track `cramped: bool` on `Style` so radicands and denominators lower superscripts (`sup_up_cramped`) without colliding with fraction rules or vincula.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_types.rs"
```

### Step 6 · `crates/stage/src/tex_symbols.rs`

- **What you're building:** Control-word lookup tables (`\alpha`, `\Gamma`, `\cdot`, `\iff`, `\partial`, ...), `\big`..`\Bigg` manual fence scales, Mathematical Alphanumeric italic/bold-italic codepoint mappers (`map_char`), and Knuth's `8 × 8` inter-atom `mu` spacing table (`spacing`).
- **Key invariant:** `spacing(left, right, level)` suppresses `medium` (`4 mu`) and `thick` (`5 mu`) binary/relation spaces automatically in script and scriptscript styles (`level >= 2`).
- **Watch out for:** Map ASCII Latin letters to Unicode Mathematical Italic (`U+1D434..`) in math mode while keeping digits upright (`U+0030..U+0039`), remembering `ℎ` (`U+210E`) for italic `'h'`.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_symbols.rs"
```

### Step 7 · `crates/stage/src/tex_lexer.rs`

- **What you're building:** Zero-copy TeX tokenizer (`lex`) emitting `Tok` streams while preserving spaces inside `\text{...}` / `\operatorname{...}`, recognizing `{{part}}` morph tags (`PartOpen` / `PartClose`), normalizing part keys (`normalize_key`), and parsing `#rrggbb[aa]` hex colours.
- **Key invariant:** `normalize_key` strips whitespace so `{{ \mathbf{C}_N }}` and `{{\mathbf{C}_N}}` resolve to the exact same morph/highlight selector key.
- **Watch out for:** Switch lexer mode right after `\text` or `\color` so braced prose words and colour names are not split into single-letter math variables.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_lexer.rs"
```

### Step 8 · `crates/stage/src/tex_commands.rs`

- **What you're building:** Control-sequence dispatcher (`Parser::command`) for `\frac` / `\dfrac` / `\tfrac`, `\sqrt`, `\left`..`\right`, font switches (`\mathbf`, `\mathrm`, `\boldsymbol`), accents (`\hat`, `\vec`, `\widetilde`), `\overbrace` / `\underbrace`, `\boxed`, `\cancel`, `\xrightarrow`, and `\color` / `\textcolor`.
- **Key invariant:** Unrecognized control words never panic—they record their name in `Parser::unknown` (asserted empty across all `14` decks in `deck_tests.rs`) and render a visible fallback token.
- **Watch out for:** Consume `\limits` / `\nolimits` modifiers immediately after big operators (`\sum`, `\int`) so display-style limit placement stays controllable.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_commands.rs"
```

### Step 9 · `crates/stage/src/tex_parse.rs`

- **What you're building:** Recursive-descent TeX parser turning `Tok` slices into `Node` ASTs, flattening `{{part}}` spans into indexed `PartPush` / `PartPop` markers, and binding `^` / `_` scripts onto bases, big operators, and extensible arrows.
- **Key invariant:** Allowing `^` and `_` in either order (`x_i^2` or `x^2_i`) merges both into a single `Node::Scripts` atom so `tex_frac_delim.rs` enforces joint `sub_sup_gap` clearance.
- **Watch out for:** Gracefully close any unclosed `\left` or `{` group at end-of-input so partial live-edited strings never loop or panic.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_parse.rs"
```

### Step 10 · `crates/stage/src/tex_box.rs`

- **What you're building:** Horizontal math-list layout (`Ctx::list`) assembling `em`-unit `MBox` containers, reclassifying unary `Class::Bin` minus signs to `Class::Ord`, inserting `1/18 em` (`mu`) spaces, propagating `color` and `part` stacks, and recording `&` / first-`=` alignment offsets.
- **Key invariant:** Reclassifying `Bin` to `Ord` at list start or after `Open`/`Rel`/`Op`/`Bin`/`Punct` turns `-D_F` in `= p_N - D_F x_F` vs `eq: '-D_F x_F'` into tight unary vs spaced binary minus automatically.
- **Watch out for:** Record the first top-level `Class::Rel` (`=`) x-offset in `Expr::align` so `layout.rs` aligns multi-line derivations cleanly on `=`.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_box.rs"
```

### Step 11 · `crates/stage/src/tex_stretch.rs`

- **What you're building:** Vertical (`stretch_v`) and horizontal (`stretch_h`) stretchy glyph construction using `NewCMMath-Book.otf`'s `MathVariants` table, plus axis-centered display operators (`op_glyph`).
- **Key invariant:** `stretch_v` steps through discrete optical variants first and switches to multi-piece `Part` assembly (top, middle, bottom, and repeated extenders overlapped by `min_connector_overlap`) for tall matrices and radicals.
- **Watch out for:** Overlap adjacent `Part` glyphs by at least `min_connector_overlap` so subpixel anti-aliasing never leaves hairline gaps inside tall brackets.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_stretch.rs"
```

### Step 12 · `crates/stage/src/tex_frac_delim.rs`

- **What you're building:** OpenType `MATH` layout for `frac` (axis-centered fraction rules), `sqrt` (stretched surd + `radical_rule` vinculum), `delim_box` (`\left..\right`), `scripts` (italic-corrected superscripts/subscripts with `sub_sup_gap` push-apart), and `limits_box` (`\sum` upper/lower limits).
- **Key invariant:** In `Ctx::frac`, `rect(pad, axis + t / 2.0, w, t)` locks every fraction bar's vertical midpoint onto `f.c.axis` (`AxisHeight`, verified by `fraction_rule_sits_on_the_math_axis`).
- **Watch out for:** Add `bb.italic` to superscript x-positions while keeping subscripts tucked at `bw` (except on big integrals) for authentic TeX kerning.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_frac_delim.rs"
```

### Step 13 · `crates/stage/src/tex_nodes.rs`

- **What you're building:** `Ctx::node` dispatcher aligning math accents via OpenType `TopAccentAttachment`, drawing over/underlines, assembling horizontal `\overbrace` / `\underbrace` with script labels, striking diagonal `\cancel` slashes, stretching `\xrightarrow` bodies, zeroing `\phantom` ink, and framing `\boxed` conclusions.
- **Key invariant:** `\phantom` measures the exact `MBox` width, height, and depth of its sub-formula while discarding `items`, keeping multi-step equation columns aligned without visible ink.
- **Watch out for:** Center wide accents (`\widehat`, `\widetilde`) via `stretch_h` over the base box's width while single-character accents align to `TopAccentAttachment`.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_nodes.rs"
```

### Step 14 · `crates/stage/src/tex_prose.rs`

- **What you're building:** Public layout entry points: `typeset` for display/inline formulas, `prose` for greedy word-wrapped narration mixing `NewCM10-Book`, `**bold**`, and inline `$...$` math on shared baselines, and `code` for `NewCMMono10-Book` listings with dimmed `#` comments.
- **Key invariant:** Inline `$...$` spans inside `prose` share the exact baseline (`y = 0`) of surrounding `NewCM10-Book` words so mixed sentences like `spacing drops below $2\,\mathrm{px}$` never jump vertically.
- **Watch out for:** Support named palette colours (`pink`, `blue`, `accent`) alongside `#rrggbb` hex strings inside `\color{...}`.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_prose.rs"
```

### Step 15 · `crates/stage/src/tex.rs`

- **What you're building:** Clean public `tex` facade re-exporting `Expr`, `Prim`, `Rgba`, `Shape`, `hex`, `normalize_key`, `typeset`, `prose`, and `code`.
- **Key invariant:** Downstream modules (`matrix`, `layout`, `labels`, `paint`, and `CadTextPainter`) depend only on `Expr` and `Prim` without touching internal parser or `MBox` state.
- **Watch out for:** Keep `normalize_key` public so YAML `{{part}}` selectors and runtime `Expr::part` queries canonicalize keys identically.

```rust
--8<-- "laika_viewer/crates/stage/src/tex.rs"
```

> **Part II — Quintic Tweening, Live Expression Evaluator & `compas_fd` Force Density Solver (`Steps 16–19`)**
> Build C2-smooth motion curves, dynamic `{=expr:.k}` geometric evaluation, Schek's (1974) linear Force Density solver, and the `15`-matrix inspection generator.

### Step 16 · `crates/stage/src/tween.rs`

- **What you're building:** Perlin's C2-continuous quintic `smootherstep` (`smooth(t) = 6t^5 - 15t^4 + 10t^3`), symmetric `there_and_back` highlight pulses, premultiplied-alpha colour blending (`mix`), and generic `Tween<T>` / `Lerp`.
- **Key invariant:** Blending `Rgba` in premultiplied alpha space prevents dark grey fringes when fading coloured primitives into or out of transparent `[r, g, b, 0.0]` endpoints!
- **Watch out for:** Clamp normalized time `t` to `[0.0, 1.0]` and guard zero-duration tweens (`dur <= 0.0`) so instant step jumps (`rebuild`) evaluate cleanly at `t = 1.0`.

```rust
--8<-- "laika_viewer/crates/stage/src/tween.rs"
```

### Step 17 · `crates/stage/src/eval.rs`

- **What you're building:** Live geometric expression evaluator (`mid`, `lerp`, `len`, `dist`, `unit`, `norm`, `sqrt`, `abs`, `.x`/`.y`/`.z`) over named 3D `Points`, resolving `Pos` coordinates and expanding `{=expr:.k}` placeholders inside dynamic TeX strings.
- **Key invariant:** Normalizing tiny negative values (`|v| < 0.5 * 10^-prec`) to `+0.0` before formatting prevents flickering `-0.00` signs during equilibrium animations.
- **Watch out for:** Guard division by zero and vector normalization of degenerate zero-length segments so intermediate morph frames never emit `NaN`.

```rust
--8<-- "laika_viewer/crates/stage/src/eval.rs"
```

### Step 18 · `crates/stage/src/net.rs`

- **What you're building:** `compas_fd` Force Density Method solver (`Schek 1974`, `Linkwitz`): `Net` stores free/fixed nodes, branch connectivity `(name, a, b)`, force densities `q`, and loads `p`, builds $C$ and $D = C^T Q C$, and solves $D_N \mathbf{x}_N = \mathbf{p}_N - D_F \mathbf{x}_F$ via Gaussian elimination (`eliminate`).
- **Key invariant:** Because force densities $q_k = f_k / \ell_k > 0$ make $D_N = C_N^T Q C_N$ symmetric positive-definite on every connected anchored cable net, `Net::solve` finds exact 3D equilibrium in one linear solve independent of initial free-node coordinates!
- **Watch out for:** Solve all three `[x, y, z]` right-hand columns simultaneously during forward elimination and back-substitution in `eliminate`.

```rust
--8<-- "laika_viewer/crates/stage/src/net.rs"
```

### Step 19 · `crates/stage/src/net_matrices.rs`

- **What you're building:** `Net::matrix(which)` materializing all `15` named Force Density matrices (`C`, `CN`, `CF`, `Q`, `q`, `L`, `l`, `f`, `DN`, `DF`, `U`, `xF`, `xN`, `p`, `b`) with TeX subscript headers (`tex_name`).
- **Key invariant:** Automatically sets `pattern = rows > 14 || cols > 14` so large meshes (like the `10 × 10` cushion's `180 × 100` incidence matrix `C`) render as crisp pink/blue sparsity diagrams instead of `18,000` tiny text cells!
- **Watch out for:** Format integer-valued topological entries (`-1`, `0`, `1`, `4`) without trailing `.00` decimals while formatting solved coordinates and forces compactly.

```rust
--8<-- "laika_viewer/crates/stage/src/net_matrices.rs"
```

> **Part III — Declarative YAML Deck AST, Palettes & Structural Teaching Macros (`Steps 20–31`)**
> Parse `index.yaml` manifests and chapter `.yaml` files, expanding `$hole` block templates and domain-specific structural macros (`fill`, `reveal`, `project`, `walk`, `node`, `eliminate`, `multiply`) into timed primitive `Action` lists.

### Step 20 · `crates/stage/src/deck_types.rs`

- **What you're building:** Declarative YAML presentation AST (`Index`, `Chapter`, `Grid`, `Slide`, `Step`, `Action`, `Kind`, `ObjSpec`, `Content`, `RowItem`, `MatrixSpec`, `FlatSpec`, `CameraSpec`, `Pos`, `Scalar`, `Theme`, and `Override`) plus `PINNED` 3D image markers.
- **Key invariant:** Separating immutable parsed `Chapter` ASTs from mutable `Stage` playback state lets `Stage::rebuild` jump to any `(chapter, step)` deterministically in microseconds.
- **Watch out for:** Represent 3D coordinates as symbolic `Pos` expressions (`[Scalar; 3]` or formula strings) so points coupled via `mid(A, B)` re-evaluate live as nodes move.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_types.rs"
```

### Step 21 · `crates/stage/src/deck_values.rs`

- **What you're building:** Panic-free `serde_yaml_ng::Value` extractors (`text`, `num`, `strings`, `pair`, `triple`), compact `3`-decimal float formatting (`num_text`), `Pos` / `CameraSpec` decoders, and recursive chapter `image:` asset discovery (`pictures`).
- **Key invariant:** `pictures` scans every chapter's YAML tree upfront so `StageHost` on `wasm32` can prefetch all referenced PNG diagrams before playback begins.
- **Watch out for:** Accept both YAML numbers and strings in `text()` and `Scalar` decoders so `eq: 'x = 1'` and numeric matrix literals parse without quoting surprises.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_values.rs"
```

### Step 22 · `crates/stage/src/deck_palette.rs`

- **What you're building:** Canonical `Theme::Light` (`#ffffff` paper) and `Theme::Dark` (`#000000` ground) colour tokens—including `pos` pink (`#ff5c9a`), `neg` blue (`#4c9bff`), `yellow` (`#ffc400`), `load` (`#007bc4`), and pastel washes—plus per-chapter `palette:` override merging.
- **Key invariant:** Every semantic token (`bg`, `ink`, `faint`, `accent`, `pos`, `neg`, `zero`, `yellow`) exists in both `Light` and `Dark` tables so pressing `T` swaps themes live at any step!
- **Watch out for:** Re-apply chapter `palette:` overrides on top of the selected base theme whenever `set_theme` toggles between `Light` and `Dark`.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_palette.rs"
```

### Step 23 · `crates/stage/src/deck_matrix_flat.rs`

- **What you're building:** Parsers for YAML `matrix:` blocks (either named `Net` matrices like `matrix: CN` or custom TeX row tables with cell colour overrides) and 2D orthographic `drawing:` diagrams (`FlatSpec`: lines, arrows, polygons, circles, points, and labels).
- **Key invariant:** Named `Net` matrices (`CN`, `CF`, `DN`, `U`, ...) bind lazily to the chapter's `Net` so cell values reflect the current cable densities and loads.
- **Watch out for:** Preserve explicit `name:` TeX captions (e.g. `\mathbf{C}_N`) on `MatrixSpec` so `actions_style.rs` can co-highlight matrix titles when formula terms are coloured.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_matrix_flat.rs"
```

### Step 24 · `crates/stage/src/deck_content.rs`

- **What you're building:** Parser for all `14` Stage content variants (`point`, `line`, `arrow`, `polyline`, `polygon`, `cuboid`, `drawing`, `label`, `tex`, `text`, `code`, `image`, `matrix`, `row`) into `ObjSpec` records, including 3D-pinned labels and `eq` / `then` shorthands.
- **Key invariant:** `cuboid: [P0, P1]` expands cleanly into a 3D bounding wireframe box—used directly by `examples/stage/tutorials-interaction/11-clouds.yaml` to draw nested `rootBox`, `midBox`, and `leafBox` octree octants!
- **Watch out for:** Support both scalar `eq: 'x = 1'` with sibling `align:`/`color:` keys and nested map `eq: {tex: '...', align: left}` syntax (`nested_tex_and_equation_options_keep_their_content`).

```rust
--8<-- "laika_viewer/crates/stage/src/deck_content.rs"
```

### Step 25 · `crates/stage/src/deck_net.rs`

- **What you're building:** Chapter `net:` compiler (`grid: [n, m]` or explicit `free` / `fixed` / `cables` maps), `show: net` / 6-stop `show: forces` colour-and-width-ranked cable visualizers, and `solve:` -> synchronized 3D node `Move` actions.
- **Key invariant:** `solve:` computes `net.solve()` at compile time and emits parallel `Kind::Move` actions on every free node plus updated `Net` coordinates so attached cables, loads, and `{=expr}` formulas glide smoothly into equilibrium!
- **Watch out for:** Rank cable widths and 6-stop tension colours across `[f_min, f_max]` so high-tension boundary cables stand out visually from slack interior branches.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_net.rs"
```

### Step 26 · `crates/stage/src/deck_fill.rs`

- **What you're building:** Chapter `blocks:` template expander (`$hole` parameter substitution in `filled`) plus the `fill` and `reveal` pedagogical macros that fly 3D node coordinates or `+1`/`-1` connectivity signs into `MatrixSpec` rows while pulsing the corresponding 3D cables.
- **Key invariant:** Performing `$hole` substitution on the YAML `Value` tree before action compilation lets reusable teaching blocks expand into arbitrary multi-action sequences.
- **Watch out for:** Stagger per-row `delay:` offsets in `fill` / `reveal` so matrix assembly reads cleanly at human eye speed without dragging on large tables.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_fill.rs"
```

### Step 27 · `crates/stage/src/deck_macros.rs`

- **What you're building:** Five structural-mechanics teaching macros compiled into timed primitive actions: `project` (Monge Cartesian axis drop-lines and components), `walk` (head-to-tail 3D / TNA reciprocal force-polygon closure $\Gamma \leftrightarrow \Gamma^*$), `node` (free-node valence star highlight), `eliminate` (Gaussian pivot row sweep), and `multiply` (row-by-column inner-product animation).
- **Key invariant:** Lowering domain macros (`walk`, `project`, `eliminate`) into standard `Add`/`Move`/`Fly`/`Color`/`Indicate` primitives keeps the `Stage` runtime orthogonal and compact.
- **Watch out for:** Close `walk` force polygons back onto the starting vertex when nodal equilibrium holds ($\sum \mathbf{f}_i + \mathbf{p} = \mathbf{0}$) so students see geometric equilibrium closure directly!

```rust
--8<-- "laika_viewer/crates/stage/src/deck_macros.rs"
```

### Step 28 · `crates/stage/src/deck_actions.rs`

- **What you're building:** Parser for all `19` primitive YAML action verbs (`add`, `remove`, `morph`, `derive`, `fly`, `indicate`, `box`, `color`, `move`, `camera`, `wait`, `set`, `dim`, `undim`, `clear`, `show`, `hide`, `play`, `write`) with `with:`, `delay:`, and `duration:` modifiers.
- **Key invariant:** Actions default to sequential execution (`with = false`), while `with: true` runs an action in parallel with its predecessor inside `run_step.rs`.
- **Watch out for:** Assign sensible verb-specific default durations (e.g. `morph` / `move` vs brisk `color` / `indicate`) whenever `duration:` is omitted in YAML.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_actions.rs"
```

### Step 29 · `crates/stage/src/deck_step.rs`

- **What you're building:** Step compiler turning each slide `steps:` entry into an ordered `Step` of `Action`s—expanding `$block` calls, step-level equation shorthands (`eq`, `then`, `becomes`), structural shorthands (`show`, `solve`, `fill`, `reveal`), and explicit `do:` lists.
- **Key invariant:** Tracking `eq_id` across steps lets `then:` and `becomes:` automatically morph the active display equation without repeating object IDs in YAML.
- **Watch out for:** Reset or update `eq_id` cleanly when `clear` removes the right-hand 2D equation stack on a new slide.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_step.rs"
```

### Step 30 · `crates/stage/src/deck_parse.rs`

- **What you're building:** Top-level `index.yaml` (`index`) and chapter `.yaml` (`chapter`) parsers assembling chapter palettes, named 3D points, `Net` instances, reference grids, camera defaults, `split` ratios (`default 0.50`), and `Slide` / `Step` trees.
- **Key invariant:** Supports both multi-chapter `index.yaml` directories (`examples/stage/force-density-matrices/index.yaml`) and standalone single-chapter `.yaml` files (`11-clouds.yaml`).
- **Watch out for:** Return descriptive `Err(String)` diagnostics with the chapter filename whenever YAML syntax or required keys fail validation.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_parse.rs"
```

### Step 31 · `crates/stage/src/deck.rs`

- **What you're building:** Public `deck` module facade re-exporting `Index`, `Chapter`, `Slide`, `Step`, `Action`, `Kind`, `Content`, `Theme`, `default_palette`, and `index` / `chapter` / `pictures` parsers.
- **Key invariant:** Keeps the `11` `deck_*` parser/macro implementation files private behind one stable module boundary.
- **Watch out for:** Export `default_palette` so external callers (`CadTextPainter`) resolve `\color{accent}` identically to Stage slides.

```rust
--8<-- "laika_viewer/crates/stage/src/deck.rs"
```

> **Part IV — `1600 × 900` Stage Runtime, `16`-Slot Label Placement, Rounded Matrices & LCS Morphing (`Steps 32–50`)**
> Execute step timelines, project 3D geometry through `Lens`, place collision-free 3D TeX labels, typeset luminance-contrasted pink/blue/yellow matrices, morph formulas via `LCS`, and verify zero-overlap slide bounds.

### Step 32 · `crates/stage/src/run_types.rs`

- **What you're building:** Authoring canvas constants (`W = 1600.0`, `H = 900.0`, `TOP`, `BOTTOM`, `MARGIN`), pixel-space `DPrim` and `Draw` display commands, active `Fx` / `Anim` effects (`Appear`, `Morph`, `Transfer`, `Pulse`, `Box`, `Vanish`), and the `Stage` runtime struct.
- **Key invariant:** `Stage::spatial` partitions each synthesized `Vec<Draw>` into `draws[..stage.spatial]` (clipped to `rect_3d`) and `draws[stage.spatial..]` (drawn on the right-hand 2D column).
- **Watch out for:** Store `stage.lens: Option<Lens>` so `View::project` seamlessly upgrades from standalone CPU orthographic math to the live WebGPU `Scene3` camera matrix whenever `StageHost` is attached.

```rust
--8<-- "laika_viewer/crates/stage/src/run_types.rs"
```

### Step 33 · `crates/stage/src/object.rs`

- **What you're building:** Live `Obj` state management—evaluating `{=expr}` templates against tweened 3D `PointSet` coordinates and resolving sub-object selectors (`M[r,c]`, `M[r,:]`, `eq{part}`, `row/item`) into primitive index slices.
- **Key invariant:** Re-typesetting dynamic `{=expr}` formulas on each frame keeps numerical readouts (`\ell = 4.25`) synchronized with moving 3D points at `60 fps`.
- **Watch out for:** Preserve per-primitive colour overrides across dynamic `{=expr}` refreshes when group keys match.

```rust
--8<-- "laika_viewer/crates/stage/src/object.rs"
```

### Step 34 · `crates/stage/src/view.rs`

- **What you're building:** Orthographic camera state (`Cam`), log-zoom camera interpolation (`Cam::lerp`), `View::project` (delegating to `Lens { a, b }` when bound), and `Stage::camera_for` automatic 3D bounding-box `fit:` framing.
- **Key invariant:** Interpolating `zoom` in logarithmic space (`z0.ln()` -> `z1.ln()`) produces constant perceived magnification speed across wide zoom transitions.
- **Watch out for:** Pad `camera_for` bounding boxes generously inside `split * W` so 3D node rings and outer compass labels never clip against the 3D/2D divider.

```rust
--8<-- "laika_viewer/crates/stage/src/view.rs"
```

### Step 35 · `crates/stage/src/geometry.rs`

- **What you're building:** `Spatial` / `SpatialKind` 3D scene descriptors, `laika_rs`-backed 3D primitive evaluation (`Point::lerp`, `Line::lerp`, `Polyline::morph`), 12-edge `cuboid` wireframe expansion, and exact Liang–Barsky segment-rectangle intersection length (`clip_len`).
- **Key invariant:** `clip_len(p0, p1, rect)` computes the exact pixel chord length of any projected 3D cable inside a candidate label box—used both at runtime by `labels.rs` and as a `< 0.5 px` hard assertion in `deck_tests.rs`!
- **Watch out for:** Resample mismatched vertex counts cleanly in `Polyline::morph` so curves with different subdivision densities morph without snapping.

```rust
--8<-- "laika_viewer/crates/stage/src/geometry.rs"
```

### Step 36 · `crates/stage/src/labels.rs`

- **What you're building:** `Stage::place_labels` 3D TeX label placer scoring `16` compass directions × `2` distance rings (`9 px` inner and `22 px` outer, pushed perpendicular to attached cable directions) against prior labels, projected cables (`clip_len`), node discs, and viewport margins.
- **Key invariant:** Granting the previous frame's winning slot a `-15` hysteresis bonus prevents labels from flipping erratically between nearly tied angles while orbiting the 3D camera!
- **Watch out for:** Bias cable-midpoint labels (`attach = Some(line_id)`) toward the two normals perpendicular to the projected segment so branch names (`\mathbf{f}_1`, `q_a`) sit cleanly beside their cables.

```rust
--8<-- "laika_viewer/crates/stage/src/labels.rs"
```

### Step 37 · `crates/stage/src/matrix.rs`

- **What you're building:** `Stage::matrix` compiling `MatrixSpec` tables into rounded-cell `Expr` primitives with pink (`#ff5c9a`) positive cells, blue (`#4c9bff`) negative cells, neutral zero cells, automatic BT.601 luminance-contrasted cell ink, `> 14 × 14` sparsity `pattern` squares, TeX row/column headers, and group index maps (`r,c`, `r,:`, `:,c`, `cells`, `entries`, `name`).
- **Key invariant:** Computing perceived cell luminance `L = 0.299 R + 0.587 G + 0.114 B` and choosing whichever of `ink` or `bg` maximizes contrast guarantees crisp digit legibility in both `Light` and `Dark` themes and over yellow (`#ffc400`) pivot highlights!
- **Watch out for:** Tag the bottom caption under `<id>/name` so `matrix_name_key` can co-highlight `\mathbf{C}_N` below the matrix whenever `{{\mathbf{C}_N}}` is coloured in an equation.

```rust
--8<-- "laika_viewer/crates/stage/src/matrix.rs"
```

### Step 38 · `crates/stage/src/layout.rs`

- **What you're building:** Right-hand 2D column layout engine (`Stage::relayout`) caching compiled TeX `Expr`s, arranging horizontal `row:` items, aligning consecutive `=` equation groups onto a shared relation axis, auto-scaling wide blocks to fit column margins, and scrolling tall derivation stacks smoothly.
- **Key invariant:** Equations with `Expr::align` in consecutive steps share a common horizontal `=` x-anchor so multi-line algebraic derivations read down a straight vertical spine.
- **Watch out for:** Auto-scale oversized equations or matrix rows down proportionally (`scale <= 1.0`) so no primitive ever overflows `W - MARGIN`.

```rust
--8<-- "laika_viewer/crates/stage/src/layout.rs"
```

### Step 39 · `crates/stage/src/morph.rs`

- **What you're building:** Three-tier primitive correspondence (`match_prims`: explicit `map:` rules -> shared `{{part}}` spans -> dynamic-programming `lcs` over `Shape::ident()`), `lerp_prim`, and `Stage::morph_to`.
- **Key invariant:** Pairing shared `{{part}}` groups *before* running global `lcs` ensures algebraic sub-terms (like `\mathbf{C}_N^T \mathbf{Q} \mathbf{C}_F \mathbf{x}_F` collapsing into `\mathbf{D}_F \mathbf{x}_F`) stay grouped instead of cross-matching stray subscripts across the slide.
- **Watch out for:** Hide destination primitives while `Fx::Morph` is in flight (`hide_for_morph`) and reveal them atomically at `t = 1.0` so glyphs are never double-drawn at half-opacity.

```rust
--8<-- "laika_viewer/crates/stage/src/morph.rs"
```

### Step 40 · `crates/stage/src/actions_apply.rs`

- **What you're building:** Structural action executor (`Stage::apply` for `Add`, `Remove`, `Clear`, `Morph`, and `Set`), snapshotting vanishing objects for smooth fade-outs and updating individual matrix cells (`M[r,c]`) in place.
- **Key invariant:** When `Set` updates a single matrix cell (`U[k,j]`), `actions_apply.rs` recomputes both the rounded cell's sign fill (pink/blue/zero) and its BT.601 luminance-contrasted digit colour in place.
- **Watch out for:** Bump `stage.epoch` whenever 3D spatial objects are added, removed, or cleared so `Scene3::sync_objects` knows to rebuild the WebGPU `Document`.

```rust
--8<-- "laika_viewer/crates/stage/src/actions_apply.rs"
```

### Step 41 · `crates/stage/src/actions_style.rs`

- **What you're building:** Styling, highlight, visibility, motion, and camera executor (`Indicate`, `Box`, `Color`, `Move`, `Camera`, `Dim`/`Undim`, `Show`/`Hide`, `Play`), plus `matrix_name_key` automatic matrix-caption co-highlighting.
- **Key invariant:** Colouring a formula part like `eq{{\mathbf{C}_N}}` automatically checks visible matrices via `matrix_name_key` and co-highlights the matching `\mathbf{C}_N` matrix title in the same colour!
- **Watch out for:** Increment `stage.cam_serial` and clear manual `stage.user` orbit offsets whenever a scripted `Camera` action fires so chapter camera framing lands accurately.

```rust
--8<-- "laika_viewer/crates/stage/src/actions_style.rs"
```

### Step 42 · `crates/stage/src/actions_transfer.rs`

- **What you're building:** `apply_derive` (appending a derived equation below the source while flying matched symbols down) and `apply_fly` (copying primitives from equations, 3D labels, or matrix cells across the slide into target slots via `Fx::Transfer`).
- **Key invariant:** Unlike `morph` (which replaces the source object), `derive` and `fly` keep the source equation or 3D label visible while a matched copy glides smoothly into the new equation or matrix row!
- **Watch out for:** Run `relayout()` *before* capturing destination `DPrim` coordinates so flying symbols land on the exact post-scroll target baseline.

```rust
--8<-- "laika_viewer/crates/stage/src/actions_transfer.rs"
```

### Step 43 · `crates/stage/src/flat.rs`

- **What you're building:** 2D orthographic `drawing:` renderer (`Stage::flat_draws`) plus shared `ARROWHEAD_LENGTH = 24.0`, `ARROWHEAD_ASPECT = 0.60`, `trim_arrow_endpoints`, `48`-segment circles, and paper-cored open-ring vertices for Monge projections and TNA force polygons.
- **Key invariant:** `trim_arrow_endpoints` shortens both arrow tails and tips to open-node circle rims so `24.0 × 14.4 px` (`0.60`-aspect) arrowheads kiss node rings cleanly without piercing their hollow paper cores!
- **Watch out for:** Scale `ARROWHEAD_LENGTH` down (`min(rem * 0.45)`) on very short vectors so tiny force components never invert their shafts.

```rust
--8<-- "laika_viewer/crates/stage/src/flat.rs"
```

### Step 44 · `crates/stage/src/draw.rs`

- **What you're building:** Pixel-space primitive emitter (`prims_of`), `24`-vertex anti-aliased rounded-rectangle contour builder (`rounded`), outgoing object `snapshot`, and animated `box:` highlight frame calculator (`box_outline`).
- **Key invariant:** `prims_of` folds object position, scale, `Appear` fade-in, `Pulse` scale-and-tint, and per-primitive `colors` tweens into flat `Vec<DPrim>` slices ready for both `paint_prims` and `check.rs` overlap verification.
- **Watch out for:** Expand `box_outline` around true glyph/rule ink bounds with uniform padding so `\boxed`-style step callouts hug equations tightly.

```rust
--8<-- "laika_viewer/crates/stage/src/draw.rs"
```

### Step 45 · `crates/stage/src/run_overlays.rs`

- **What you're building:** `append_morph_overlays` synthesizing in-flight `Fx::Vanish`, `Fx::Morph`, and `Fx::Transfer` `Draw` primitives along quintic `smooth` trajectories.
- **Key invariant:** Paired symbols interpolate `(x, y, size, color)` continuously via `lerp_prim`, while unmatched `outs` fade out in the first half and unmatched `ins` fade in smoothly.
- **Watch out for:** Partition spatial morph overlays vs 2D panel morph overlays cleanly so 3D labels stay clipped to `rect_3d` while flying terms targeting the 2D column cross freely.

```rust
--8<-- "laika_viewer/crates/stage/src/run_overlays.rs"
```

### Step 46 · `crates/stage/src/run_frame.rs`

- **What you're building:** Full-frame synthesizer (`Stage::frame(now)`): refreshes dynamic `{=expr}` text, evaluates 3D `objects3` (reference grid, ghost equilibrium trails, cables, arrows, nodes), runs `place_labels`, and emits ordered spatial + 2D `Vec<Draw>` commands.
- **Key invariant:** Evaluates `objects3` *before* `place_labels` so 3D cable segments and node discs at timestamp `now` are available for exact Liang–Barsky label collision avoidance!
- **Watch out for:** Record `self.spatial = draws.len()` immediately after emitting all 3D-side draws so `paint_slide.rs` splits spatial vs 2D draws at the exact index.

```rust
--8<-- "laika_viewer/crates/stage/src/run_frame.rs"
```

### Step 47 · `crates/stage/src/run_step.rs`

- **What you're building:** Step action scheduler (`Stage::begin`, `duration`, `finish`, `tick`, `animating`) sequencing sequential actions and parallel `with: true` groups against a millisecond clock `now`.
- **Key invariant:** Pressing `Space` / `ArrowRight` while an animation is mid-flight calls `finish(now)` first—snapping queued actions cleanly to their settled end-state before starting the next step so rapid stepping never corrupts state!
- **Watch out for:** Prune completed `Fx` overlays inside `tick` so `stage.animating()` drops to `false` as soon as every tween settles (letting idle slides render `0` extra frames).

```rust
--8<-- "laika_viewer/crates/stage/src/run_step.rs"
```

### Step 48 · `crates/stage/src/run_nav.rs`

- **What you're building:** `Stage` lifecycle and navigation (`new`, `next`, `prev`, `slide`, `chapter_go`, deterministic `rebuild(chapter, step)`, 1-based URL deep-linking `open_at`, and live `set_theme`).
- **Key invariant:** `set_theme(theme, now)` swaps `Light` / `Dark` palettes and replays `rebuild(self.chapter, self.step)` in place—preserving the exact chapter, step, and camera angle (`decks_play_through_at_60fps_and_swap_themes`)!
- **Watch out for:** Translate 1-based human URL query indices (`?chapter=7&step=1`) cleanly into 0-based internal slice indices inside `open_at` with bounds clamping.

```rust
--8<-- "laika_viewer/crates/stage/src/run_nav.rs"
```

### Step 49 · `crates/stage/src/check.rs`

- **What you're building:** Ink bounding-box analyzer (`Stage::bounds`, `bbox`, `item_boxes`) and automated 2D/label collision detector (`Stage::overlaps`).
- **Key invariant:** `Stage::overlaps` inspects settled `DPrim` ink rectangles across every 2D block and 3D label, allowing `deck_tests.rs` to fail CI immediately if any equation, matrix, or label collides or overflows `1600 × 900`!
- **Watch out for:** Measure actual glyph ink metrics (`Fonts::metrics`) rather than nominal font advances so tall extensible brackets and subscripts are checked accurately.

```rust
--8<-- "laika_viewer/crates/stage/src/check.rs"
```

### Step 50 · `crates/stage/src/run.rs`

- **What you're building:** Public `run` facade re-exporting `Stage`, `Draw`, `DPrim`, `W`, and `H`.
- **Key invariant:** Encapsulates all `18` runtime, layout, morph, action, and collision-checking modules behind `Stage`.
- **Watch out for:** Keep `W` (`1600.0`) and `H` (`900.0`) public so viewport `Frame` mappers and bounds tests reference one canonical aspect ratio.

```rust
--8<-- "laika_viewer/crates/stage/src/run.rs"
```

> **Part V — `swash` Glyph/Halo Atlas, 4-Layer Slide Compositor & 3D `Scene3` WebGPU Bridge (`Steps 51–59`)**
> Rasterize unhinted `swash` glyphs and Euclidean `dilate_alpha` halos into a `2048 × 2048` texture atlas, composite the 4-layer spatial + 2D slide, and synchronize 3D `laika_rs` geometry with WebGPU via `Scene3`.

### Step 51 · `crates/stage/src/paint_atlas.rs`

- **What you're building:** `2048 × 2048` shelf-packed `egui` alpha texture `Atlas`—rasterizing unhinted `swash` outline coverage masks (`rasterize_mask`), dilating subpixel Euclidean contour halos (`dilate_alpha`), decoding PNG `Picture`s, and loading embedded ETH Zurich & BRG marks.
- **Key invariant:** Rasterizing with `hint(false)` and `TextureOptions::LINEAR` allows smooth subpixel glyph translation and scaling during `60 fps` LCS formula morphs without hinting grid-snap jitter!
- **Watch out for:** Pad each shelf slot by `1 px` transparent border so bilinear UV sampling never bleeds ink from neighboring glyphs in the atlas.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_atlas.rs"
```

### Step 52 · `crates/stage/src/paint_frame.rs`

- **What you're building:** Responsive coordinate mapper (`Frame::new` letterboxing `1600 × 900` on landscape monitors and `Frame::stacked` splitting portrait mobile/tablet screens into top `rect_3d` and bottom `rect_2d`).
- **Key invariant:** `whole.side(0.0)` and `whole.side(W)` return sub-frames for the 3D and 2D halves that work identically in both side-by-side landscape and top-over-bottom portrait layouts!
- **Watch out for:** Snap stationary glyph positions to physical device pixels (`snap = !stage.animating()`) for razor-sharp resting text while leaving animated frames un-snapped for silky motion.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_frame.rs"
```

### Step 53 · `crates/stage/src/paint_prims.rs`

- **What you're building:** Batched `egui::Mesh` quad emitter (`Out`, `prim`, `halo_prim`, `draw`) coalescing `swash` glyph quads, `4.5 px` Euclidean halos, rounded matrix cells, stroked/dashed paths, and `Picture` quads.
- **Key invariant:** Accumulating consecutive atlas-textured glyphs and halos into a single `egui::Mesh` draws an entire slide of equations and matrices in minimal GPU draw calls.
- **Watch out for:** Flush the pending glyph `Mesh` (`out.flush()`) whenever switching to non-atlas `egui::Shape` primitives or custom `Picture` textures so painter z-order is strictly preserved!

```rust
--8<-- "laika_viewer/crates/stage/src/paint_prims.rs"
```

### Step 54 · `crates/stage/src/paint_logos.rs`

- **What you're building:** Bottom-right ETH Zurich | Block Research Group institutional marks (`logos`), 3D projected open-ring nodes & `24 px` (`ARROWHEAD_ASPECT = 0.60`) arrowheads (`paint_spatial_markers`), and `paint_expr_at` for external 3D CAD views.
- **Key invariant:** `paint_spatial_markers` projects 3D endpoints through `stage.view(stage.now)` (backed by `Scene3`'s `Lens`) and trims arrowheads to node circle rims via `trim_arrow_endpoints` so 2D vector heads align to sub-pixel precision with 3D WebGPU shafts!
- **Watch out for:** Tint institutional logos with `stage.palette("ink")` so they invert automatically between black ink on white paper and white ink on dark ground.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_logos.rs"
```

### Step 55 · `crates/stage/src/paint_slide.rs`

- **What you're building:** Full-slide compositor (`paint` and `paint_with_options`): 2D ground fill, hairline 3D/2D divider, 4-layer clipped `rect_3d` overlay (`halos` -> `paint_spatial_markers` -> `glyph ink`), 2D equations/matrices, chapter header, cross-fading `say` narration, bottom progress bar, and error banner.
- **Key invariant:** Stamping `halo_prim` *before* `paint_spatial_markers` and `prim` *after* guarantees that `dilate_alpha` white label halos sit underneath `24 px` (`0.60`-aspect) arrowheads instead of clipping their tips!
- **Watch out for:** Clip `spatial` draws strictly to `whole.rect_3d(screen, stage.split)` so zoomed 3D labels or markers never bleed onto the right-hand 2D derivation column.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_slide.rs"
```

### Step 56 · `crates/stage/src/paint.rs`

- **What you're building:** Public `paint` facade re-exporting `Atlas`, `Frame`, `Picture`, `dilate_alpha`, `picture`, `c32`, `paint`, `paint_with_options`, and `paint_expr_at`.
- **Key invariant:** Exposes `paint_with_options(..., with_3d_markers)` so WebGPU-backed `Presentation::paint_mode` enables crisp 2D node rings and arrowheads over `Scene3` while pure-2D callers use `paint`.
- **Watch out for:** Keep `dilate_alpha` exported for unit testing halo monotonicity and symmetry in `tests.rs`.

```rust
--8<-- "laika_viewer/crates/stage/src/paint.rs"
```

### Step 57 · `crates/stage/src/spatial_geom.rs`

- **What you're building:** 3D geometry utilities for `Scene3`: straight-alpha over background blending (`over`), partial-reveal polyline arc-length trimming (`trim_polyline`), and zoom-adaptive world-space dashed segment subdivision (`push_dashed_segment`).
- **Key invariant:** Subdividing dashed 3D drop-lines and octree helper rays using zoom-adaptive metre lengths (`7 px` dash, `5 px` gap) keeps dash cadence visually constant as the user zooms `rect_3d`!
- **Watch out for:** Pre-composite translucent spatial line colours over `bg` via `over(sp.color, bg)` so unlit CAD wireframes match the slide palette's exact pastel appearance.

```rust
--8<-- "laika_viewer/crates/stage/src/spatial_geom.rs"
```

### Step 58 · `crates/stage/src/spatial.rs`

- **What you're building:** `Scene3` stateful 3D bridge synchronizing `Stage`'s orthographic camera (`sync_camera` -> `Lens`) and `objects3` list (`sync_objects` -> millimetre-scaled `laika_rs` `Point`, `Line`, and `Polyline` entities) into `self.doc: Document`.
- **Key invariant:** Dirty-checks `(epoch, objects3, bg, zoom_bucket, scale_bits)` so stationary steps allocate zero `laika_rs` objects and trigger `0` redundant `ViewportTarget` GPU passes!
- **Watch out for:** Trim `SpatialKind::Arrow` 3D line shafts back by `t0` (tail node radius) and `t1 + head * 0.88` (tip node radius + `24 px` arrowhead body) in `sync_objects` so thick WebGPU shafts never poke through the tapered tip of the `0.60`-aspect arrowhead!

```rust
--8<-- "laika_viewer/crates/stage/src/spatial.rs"
```

### Step 59 · `crates/stage/src/presentation.rs`

- **What you're building:** High-level `Presentation` controller uniting `Fonts`, `Stage`, `Atlas`, and `Frame`, handling keyboard shortcuts (`Space`/`→`/`←` step, `↓`/`↑` slide, `1..9` chapter, `R` camera reset, `T` light/dark theme) and loading decks from disk (`load_local`) or memory (`from_sources`).
- **Key invariant:** `from_sources` accepts prefetched `(index_yaml, chapters, pictures)` buffers with zero `std::fs` calls, allowing identical deck initialization from native files and browser `fetch` in [Tutorial 13](tutorial-twelve-web.md).
- **Watch out for:** Return `self.stage.animating()` from `paint_mode` so `LaikaWorkbench` schedules `request_repaint()` while animations are in flight and idles cleanly at `0%` GPU once settled.

```rust
--8<-- "laika_viewer/crates/stage/src/presentation.rs"
```

> **Part VI — Unit Suite & Full 14-Deck Corpus Playthrough Verification (`Steps 60–61`)**
> Lock OpenType `MATH` axis rules, `{=expr}` formatting, halo dilation, luminance-contrasted matrices, and zero-error / zero-overlap `60 fps` playthroughs across every deck in `examples/stage/`.

### Step 60 · `crates/stage/src/tests.rs`

- **What you're building:** `7` focused unit tests verifying OpenType `MATH` fraction-axis alignment, `{{part}}` key preservation, unknown-command reporting, nested `eq`/`then` YAML options, `{=expr}` evaluation, `Light`/`Dark` palette symmetry, pink/blue/yellow matrix contrast, `dilate_alpha` halos, and landscape/portrait `Presentation::paint`.
- **Key invariant:** Runs in milliseconds on CPU with zero GPU adapter required.
- **Watch out for:** Assert `(centre - f.c.axis).abs() < 1e-3` on `\frac{a}{b}` so any drift in OpenType `MATH` coordinate signs is caught immediately.

```rust
--8<-- "laika_viewer/crates/stage/src/tests.rs"
```

### Step 61 · `crates/stage/src/deck_tests.rs`

- **What you're building:** Full-corpus verification stepping through **every chapter and every step** of all `14` decks in `examples/stage/` (`equilibrium`, `force-density*`, `foppl-spatial-joint`, `thrust-network_analysis_*`, and `tutorials-{foundations,interaction,systems}` including `11-clouds.yaml`).
- **Key invariant:** Enforces zero TeX/eval `stage.errors` across all `14` decks, full `16 ms` (`60 fps`) tween settlement, lossless `Light`/`Dark` theme swapping, `\mathbf{C}_N` / `\mathbf{C}_F` matrix-title co-highlighting, zero settled 2D/label `overlaps()`, and `<= 0.5 px` TNA label-to-cable `clip_len` clearance!
- **Watch out for:** Guard the `16 ms` animation loop with a `2,000`-frame (`32 s`) cap so an accidentally infinite tween fails fast with the exact `(deck, chapter, step)` diagnostic.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_tests.rs"
```

## Run and observe

Because `crates/stage` is a windowing-free `L6` engine (`Trunk.toml`, `index.html`, `StageHost`, and `CadTextPainter` are wired into the browser `?stage=` split deck next in **[Tutorial 13](tutorial-twelve-web.md)**!), verify `Stage 12` directly with native lints, the `13`-test unit + `14`-deck corpus playthrough suite, and `wasm32` target checks:

```sh
# 1. Lint all 61 files in laika-viewer-stage with zero warnings and zero unwrap/unsafe:
cargo clippy -p laika-viewer-stage --all-targets --target x86_64-unknown-linux-gnu -- -D warnings

# 2. Run all 13 unit + 14-deck 60 fps playthrough, overlap, and TNA clearance tests:
cargo xtest -p laika-viewer-stage -- --nocapture

# 3. Run the 5-node Schek (1974) Force Density equilibrium solver test directly:
cargo xtest -p laika-viewer-stage -- five_nodes_rest_at_the_weighted_average --nocapture

# 4. Step deterministically through every chapter & slide of all 14 YAML decks (including 11-clouds.yaml):
cargo xtest -p laika-viewer-stage -- decks_rest_cleanly_at_every_step --nocapture

# 5. Verify clean WebAssembly compilation ahead of Tutorial 13's Trunk bundle:
cargo check -p laika-viewer-stage --target wasm32-unknown-unknown
```

In **[Tutorial 13](tutorial-twelve-web.md)**, `src/stage_host.rs` (`StageHost`) and `src/text_overlay.rs` (`CadTextPainter`) implement `StageIntegration` on `LaikaWorkbench`, mounting `Scene3` + `ViewportTarget::draw_passive_rect` on the left WebGPU pane and `Presentation::paint_mode` on the right 2D pane so every `?stage=<deck>` URL (`?stage=thrust-network_analysis_one_node`, `?stage=force-density-matrices`, `?stage=tutorials-interaction`) runs interactively in Chrome WebGPU!

## Predict and try

Before running `five_nodes_rest_at_the_weighted_average` (`crates/stage/src/net.rs:169:192`), solve its 5-node spatial cable net **by hand** using Schek's (1974) linear Force Density equation $D_N \mathbf{x}_N = \mathbf{p}_N - D_F \mathbf{x}_F$:

- **Given:** One free node $P_0$ connected by four cables $a, b, c, d$ of unit force density $q_1 = q_2 = q_3 = q_4 = 1\,\text{kN/m}$ to four fixed anchors $\mathbf{x}_1 = [0, 0, 0]$, $\mathbf{x}_2 = [5, 0, 3]$, $\mathbf{x}_3 = [0, 7, 3]$, $\mathbf{x}_4 = [7, 5, 0]\,\text{m}$, under vertical downward load $\mathbf{p}_0 = [0, 0, -5]\,\text{kN}$ (starting from arbitrary initial guess $[3.6, 3.4, 1.9]$).
- **1. Stiffness & coupling blocks:** With $C_N = [1, 1, 1, 1]^T$, $C_F = -I_4$, and $Q = I_4$,
  $$D_N = C_N^T Q C_N = \sum_{k=1}^4 q_k = [4], \qquad D_F = C_N^T Q C_F = [-1, -1, -1, -1].$$
- **2. Right-hand side & equilibrium coordinate $\mathbf{x}_0$:**
  $$\mathbf{b} = \mathbf{p}_0 - D_F \mathbf{x}_F = [0, 0, -5] + (\mathbf{x}_1 + \mathbf{x}_2 + \mathbf{x}_3 + \mathbf{x}_4) = [12,\, 12,\, 1] \implies \mathbf{x}_0 = \frac{1}{4}[12,\, 12,\, 1] = [3.0,\, 3.0,\, 0.25]\,\text{m}.$$
- **3. Exact cable force $f_a$ on branch $P_0 \to P_1$:** Because $3^2 + 3^2 + 0.25^2 = 18 + \tfrac{1}{16} = \tfrac{289}{16} = \left(\tfrac{17}{4}\right)^2$, cable $a$ has exact rational length $\ell_a = \tfrac{17}{4} = 4.25\,\text{m}$ and tension $f_a = q_a \ell_a = 4.25\,\text{kN}$!

Verify both predictions—plus the `> 14 × 14` sparsity pattern switch (`180 × 100` `C` matrix on `Net::grid(10, 10)`)—right from your terminal:

```sh
cargo xtest -p laika-viewer-stage -- five_nodes_rest_at_the_weighted_average --nocapture
cargo xtest -p laika-viewer-stage -- a_grid_has_the_cables_of_its_rows_and_columns --nocapture
```

Notice that changing $P_0$'s initial guess `[3.6, 3.4, 1.9]` to `[999.0, -500.0, 42.0]` produces the exact same `[3.0, 3.0, 0.25]` equilibrium in one linear solve because $D_N$ and $\mathbf{b}$ depend only on topology $C$, force densities $q$, external load $\mathbf{p}_N$, and fixed anchor positions $\mathbf{x}_F$!

## Question and answer

**Why does `Stage` pair OpenType `MATH` glyph primitives by Longest-Common-Subsequence (`lcs`) over `Shape::ident()` after matching `{{part}}` spans, instead of cross-fading whole equation bitmaps?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider morphing $\mathbf{C}_N^T \mathbf{Q} \mathbf{C}_N \mathbf{x}_N + \mathbf{C}_N^T \mathbf{Q} \mathbf{C}_F \mathbf{x}_F = \mathbf{p}_N$ into $\mathbf{D}_N \mathbf{x}_N = \mathbf{p}_N - \mathbf{D}_F \mathbf{x}_F$. Cross-fading two raster images blurs every symbol in place and obscures which algebraic terms were substituted or moved across `=`.

    **The answer:** Because `tex_box.rs` emits each glyph and fraction rule as a vector-positioned `Prim` with a deterministic `(font, gid)` identity and optional `{{part}}` tag, `match_prims` pairs $\mathbf{x}_N$, $=$, $\mathbf{p}_N$, and $\mathbf{x}_F$ directly between steps and interpolates `(x, y, size, color)` via `lerp_prim`—re-rasterizing crisp `swash` glyphs at target pixel sizes while shared terms physically glide across the equality sign!

## Validation

Verified via `cargo clippy -p laika-viewer-stage --all-targets --target x86_64-unknown-linux-gnu -- -D warnings` (`0` warnings, `0` `unwrap`/`unsafe` in production modules), `cargo xtest -p laika-viewer-stage` (`13/13` unit and `14`-deck corpus playthrough, `60 fps` settlement, zero-overlap, and TNA segment-clearance tests passing), and `cargo check -p laika-viewer-stage --target wasm32-unknown-unknown`.
