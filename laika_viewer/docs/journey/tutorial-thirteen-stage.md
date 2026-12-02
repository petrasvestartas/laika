# Tutorial 12 · Stage mathematical presentations, OpenType MATH TeX, FD and TNA

## Goal

Build the `L6` `laika-viewer-stage` crate (`61` files) uniting an embedded **OpenType `MATH` TeX typesetter** (`NewCMMath-Book.otf` parsed via `ttf-parser` and rasterized into a `2048 × 2048` `swash` glyph and Euclidean-halo atlas), **3-pass Longest-Common-Subsequence (`LCS`) formula morphing**, **luminance-contrasted rounded matrices**, a **Schek (1974) Force Density (`compas_fd`) and Block (2007) Thrust Network Analysis (`compas_tna`) engine**, and a **3D-Left / 2D-Right `Scene3` WebGPU bridge** (`split = 0.46` default) with `16`-direction × `2`-ring collision-avoiding 3D TeX labels across all `14` interactive `index.yaml` presentation decks in `examples/stage/`.

![Interactive Thrust Network Analysis & Force Density Stage presentation: 3D form and force diagrams on the left, OpenType MATH TeX equations and matrices on the right](../screenshots/tutorials/t13.png)

## How it works

`laika-viewer-stage` authors interactive structural-mechanics and computer-graphics lectures on a virtual `1600 × 900` slide canvas (`Frame` letterboxes landscape monitors and stacks 3D-above-2D on portrait viewports when `w < 0.85 * h` or `h >= 1.1 * w`), organized around five mathematical pillars:

1. **OpenType `MATH` box layout and Knuth `8×8` `mu` spacing (`font_types.rs`, `font.rs`, `tex_symbols.rs`, `tex_box.rs`, `tex_stretch.rs`, `tex_frac_delim.rs`):** `Fonts::embedded()` parses four New Computer Modern `8.1.1` faces (`MATH`, `TEXT`, `BOLD`, `MONO` — embedded via `include_bytes!` on native targets and installed via `Fonts::install_web_fonts` on `wasm32`) using `ttf-parser`, normalizing `39` design-unit `MATHConstants` fields (plus `MathVariants.min_connector_overlap` in `Fonts::overlap`) by `units_per_em()` and `2` percentage scale fields (`script`, `script_script`) by `100.0` into resolution-independent `em` ratios. `Ctx` typesets Knuth `1/18 em` (`mu`) spaced atom lists, axis-centred fractions, cramped radicals, joint superscript/subscript clearances, and multi-piece extensible delimiters into `Expr` primitive lists.
2. **Quantized unhinted `swash` atlas, subpixel Euclidean halos, and 4-layer arrowhead pullback (`paint_atlas.rs`, `paint_prims.rs`, `paint_logos.rs`, `paint_slide.rs`, `flat.rs`, `spatial.rs`):** `Atlas` rasterizes unhinted `swash` alpha masks at quantized pixel sizes into a premultiplied-alpha `2048 × 2048` linear-filtered texture alongside subpixel Euclidean contour halos `cov = clamp(R + 0.5 - d, 0, 1)`. On the 3D pane, WebGPU line shafts pull back ahead of node rims and arrowheads while `paint_slide.rs` composites label halos *underneath* `24.0 × 14.4 px` (`0.60`-aspect) arrowheads and `r = 5.4 px` open-ring nodes, stamping crisp glyph ink last.
3. **3-pass `LCS` formula morphing and rounded sign matrices (`morph.rs`, `matrix.rs`, `run_overlays.rs`):** Across `morph`, `becomes`, `derive`, and `fly` transitions, `match_prims` pairs explicit `map:` rules first, shared `{{part}}` spans second, and dynamic-programming `lcs` over `64`-bit `Shape::ident()` keys third—gliding matched symbols along quintic `smootherstep` trajectories. `Stage::matrix` compiles `28`-vertex rounded matrix cells (`#ff5c9a` positive pink, `#4c9bff` negative blue, neutral zero, `#ffc400` yellow highlights) with BT.601 luminance-contrasted ink (`0.299 R + 0.587 G + 0.114 B`) and `> 14 × 14` sparsity `pattern` views.
4. **Schek (1974) Force Density and Block (2007) Thrust Network Analysis (`net.rs`, `net_matrices.rs`, `eval.rs`, `deck_macros.rs`):** Prescribing cable force-to-length ratios `q_k = f_k / l_k` linearizes 3D pin-jointed equilibrium into `(C_N^T Q C_N) x_N = p_N - (C_N^T Q C_F) x_F`, solved by Gaussian elimination (`eliminate`) and exposed as `15` eager named matrices (`net.matrix(name)`). Complementing `compas_fd`, the `project` and `walk` teaching macros construct Block's `compas_tna` parallel reciprocal diagrams `Γ ↔ Γ*` (`e*_k ∥ e_k`, horizontal thrust `F_H = l*_H / r`, vertical balance `∑ F_V = P_i`).
5. **`16`-direction × `2`-ring compass label placement and `Scene3` `Lens` lockstep (`labels.rs`, `geometry.rs`, `view.rs`, `spatial.rs`):** Each frame, `Scene3::sync_camera` locks a dedicated `Document` into orthographic unlit CAD shading on the left `split = 0.46` (`736 px`) pane and returns the exact `2 × 3` + `2 × 1` affine `Lens` `p_slide = A * p_world + b`, while `Stage::place_labels` scores `32` compass candidates (`9 px` and `22 px` rings) against Liang–Barsky cable chords (`clip_len`), node discs, and prior labels with `-15` slot hysteresis.

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md), [Tutorial 2](tutorial-two-geometry.md), [Tutorial 6](tutorial-six-document.md), and [Tutorial 9](tutorial-nine-ui.md). Owns **61 files** in `crates/stage/` in bottom-up dependency order:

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

### OpenType `MATH` box metrics, Euclidean halo dilation, and 4-layer node-rim pullback (`crates/stage/src/tex_frac_delim.rs:7:76`, `crates/stage/src/paint_atlas.rs:64:97`, `crates/stage/src/paint_slide.rs:92:121`)

![OpenType MATH fraction and radical metrics, swash Euclidean halo dilation, and 4-layer node-rim arrowhead pullback](../screenshots/tutorials/explain-13-stage.png)

```rust
--8<-- "laika_viewer/crates/stage/src/tex_frac_delim.rs:7:76"
```

In `font.rs`, `from_faces` reads `NewCMMath-Book.otf`'s OpenType `MATH` table once, normalizing `39` design-unit `MATHConstants` fields (plus `MathVariants.min_connector_overlap` in `Fonts::overlap`) by `upem = face.units_per_em()` and `2` percentage scales (`script`, `script_script`) by `100.0`. Inside `Ctx`, box layout works in `em` coordinates (`+y` downward from the baseline):

- **Fractions (`Ctx::frac`):** With style scale `fsc`, fraction rule thickness is `t = c.rule * fsc` and its vertical centre is locked onto the math axis `axis = c.axis * fsc` via `rect(pad, axis + t / 2.0, w, t)`. The numerator baseline rises to `u = max(num_up * fsc, axis + t / 2 + g_n + nb.d)` and the denominator baseline drops to `v = max(den_down * fsc, db.h + g_d - (axis - t / 2))`, guaranteeing at least `g_n` and `g_d` of clear ink gap above and below the bar.
- **Cramped radicals and stretchy assemblies (`Ctx::sqrt`, `Ctx::stretch_v`):** Radicands are typeset in cramped style `st.cramp()` (`sup_up_cramped`) so exponents stay tucked beneath the horizontal vinculum `rect(rw - 0.02 * s, top, bw + 0.06 * s, t)`. `stretch_v` steps through discrete optical `variants` in `MathVariants` first and falls back to `assemble`, repeating `extender` glyphs overlapped by at least `min_connector_overlap` so bilinear texture sampling never reveals seams inside tall brackets or surds.
- **Scripts, display limits, and Knuth `8×8` `mu` spacing (`Ctx::scripts`, `Ctx::list`):** Display-style (`st.level == 0`) big operators carrying `limits == true` (`Node::OpGlyph('∑', true)`, `Node::OpGlyph('∏', true)`, `\lim`, `\max`, `\min`, `\det`) stack upper and lower limits directly above and below the operator (`limits_box`), whereas `Node::OpGlyph('∫', false)` (`\int`) places scripts to the right. For side scripts, superscripts advance horizontally by `bw + italic` (OpenType `MathGlyphInfo` italic correction) while subscripts sit tucked at `bw`; when both are present and their vertical gap `(u - p.d) - (q.h - v)` falls below `c.sub_sup_gap * s`, `v` pushes down and up to `psi = c.sup_bottom_max_with_sub * s - (u - p.d) > 0` shifts upward into `u`. Across horizontal lists, `1 mu = st.scale(f) / 18.0` inserts Knuth's `8 × 8` inter-atom spaces (`3 mu` thin, `4 mu` medium, `5 mu` thick—suppressing negative `Bin`/`Rel` entries in script styles `level >= 2`), after reclassifying lone `Class::Bin` minus signs to `Class::Ord` so unary `−x` stays tight while binary `a − b` receives `4 mu` on both sides.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_atlas.rs:64:97"
```

```rust
--8<-- "laika_viewer/crates/stage/src/paint_slide.rs:92:121"
```

To keep formulas crisp during `60 fps` animations, `paint_prims::prim` quantizes target device-pixel glyph height `exact = size * f.k * f.ppp` (`1 px` steps below `24 px`, `2 px` steps in `[24, 64) px`, `4 px` steps at `>= 64 px`) and rasterizes unhinted `swash` masks (`hint(false)`) into `Atlas` as premultiplied RGBA (`Color32::from_rgba_premultiplied(a, a, a, a)`), snapping `(x, y)` to integer physical pixels only when `!stage.animating()` and `|exact / q - 1| < 0.02`. For 3D viewport labels, `dilate_alpha` expands each non-zero glyph texel (`bias = raw / 255.0 - 0.5`) across `±pad` (`pad = ceil(R) + 1`), evaluating subpixel Euclidean distance `d = sqrt(dx² + dy²) - bias` and accumulating `cov = clamp(R + 0.5 - d, 0.0, 1.0)` (`LABEL_HALO = 4.5` slide px).

Inside `rect_3d`, `paint_with_options` composites spatial overlays in strict **4-layer order** so white label halos never clip adjacent vector tips: **(1)** WebGPU (`Scene3::sync_objects`) draws 3D shafts first—pulling `SpatialKind::Arrow` shafts back from the tail node rim (`s_0 = t_0 / full_2d`) and from the tip node rim plus `88%` of the arrowhead length (`s_1 = (full_2d - t_1 - 0.88 * head) / full_2d`); **(2)** `halo_prim` stamps all `Draw::Label` background halos; **(3)** `paint_spatial_markers` draws `24.0 × 14.4 px` (`ARROWHEAD_LENGTH = 24.0`, `ARROWHEAD_ASPECT = 0.60`) solid triangular arrowheads trimmed via `trim_arrow_endpoints` to `32`-vertex open-ring node rims (`r = 5.4 * size * sqrt(reveal) + 0.5 * sw`); and **(4)** `prim` stamps sharp glyph ink on top.

### 3-pass `LCS` formula morphing (`crates/stage/src/morph.rs:59:122`)

```rust
--8<-- "laika_viewer/crates/stage/src/morph.rs:59:122"
```

Cross-fading whole equation bitmaps blurs symbols in place and hides algebraic substitutions. Instead, `match_prims` pairs laid-out `Prim` slices `(src, dst)` in three ordered passes:

1. **Explicit selector rules (`map:`):** Pairs user-specified groups (`M[r,c]`, `{part}`) first via `lcs` over `Shape::ident()`.
2. **Shared `{{part}}` sub-formulas:** Matches normalized `{{...}}` spans (`tex::normalize_key`) present in both `src.parts` and `dst.parts` so multi-glyph algebraic blocks—such as `{{\mathbf{C}_N^T \mathbf{Q} \mathbf{C}_F \mathbf{x}_F}}` moving across `=`—stay intact rather than cross-matching stray subscripts elsewhere in the line.
3. **Global `LCS` fallback:** Runs dynamic-programming `lcs` (`dp` over `u64` `Shape::ident()` keys: `(font << 16) | gid` for glyphs, `1 << 40` for rules, `2 << 40` for strokes, `(3 << 40) | index` for images) across remaining unmatched indices.

While `Fx::Morph` is active (`copy: false` for in-place `Morph` / `becomes`, and `copy: true` for `Derive` / `then` / `Fly` where the source object stays visible), `run_frame.rs` suppresses destination `set` alpha to `0.0` and `append_morph_overlays` interpolates `(x, y, size, color)` via `lerp_prim` (`tween::mix` linear RGBA) along Perlin's C2 quintic `smooth(p) = 6p⁵ - 15p⁴ + 10p³`.

### Schek (1974) Force Density and Block (2007) Thrust Network Analysis (`crates/stage/src/net.rs:118:161`)

![Schek 1974 3D Force Density cable net equilibrium and Block 2007 TNA parallel reciprocal diagrams](../screenshots/tutorials/explain-13-fd-tna.png)

```rust
--8<-- "laika_viewer/crates/stage/src/net.rs:118:161"
```

Both form-finding paradigms taught across `examples/stage/` turn nonlinear 3D spatial statics into exact linear systems:

- **Schek (1974) Force Density Method (`net.rs`, `net_matrices.rs`):** Partition the `m × n` branch-node incidence matrix `C` (`+1` at branch tail `a`, `−1` at branch tip `b`) into free interior columns `C_N` (`|N|` nodes) and fixed anchor columns `C_F` (`|F|` supports). Branch coordinate differences are `u = C_N x_N + C_F x_F`, and 3D nodal equilibrium is `C_N^T L⁻¹ f = p_N`, where `L = diag(l_k)` is coupled nonlinearly to `x_N`. Prescribing each cable's **force density** `q_k = f_k / l_k` (`Q = diag(q)`) substitutes `L⁻¹ f = Q (C_N x_N + C_F x_F)` and yields Schek's linear system:
  `(C_N^T Q C_N) x_N = p_N - (C_N^T Q C_F) x_F`
  With `D_N = C_N^T Q C_N` (weighted graph Laplacian, symmetric positive-definite whenever `q_k > 0` on an anchored connected net) and `D_F = C_N^T Q C_F`, `Net::solve` forms `D_N` and `b = p_N - D_F x_F` across `[x, y, z]` and solves `D_N x_N = b` in one pass via `eliminate` (storing upper-triangular `U`). At YAML chapter parse time, `net.matrix(name)` eagerly materializes all `15` named matrices (`C`, `CN`, `CF`, `Q`, `q`, `L`, `l`, `f`, `DN`, `DF`, `U`, `xF`, `xN`, `p`, `b`), switching automatically to compact pink/blue sparsity squares (`pattern = true`) whenever `rows > 14 || cols > 14`.
- **Block (2007) Thrust Network Analysis (`deck_macros.rs`, `thrust-network_analysis_*`):** For compression-only funicular masonry vaults under vertical loads `(0, 0, P_i)` (zero horizontal load), projecting the 3D thrust network `G` onto the `XY` plane gives the **form diagram `Γ`** with plan branch lengths `l_H,ji`. Constructing a **parallel reciprocal force diagram `Γ*`** whose edges `e*_k ∥ e_k` have plan lengths `l*_H,ji` and close head-to-tail around every dual polygon (`walk` macro) satisfies horizontal equilibrium `∑_j F_H,ji = 0` identically, with horizontal thrusts `F_H,ji = l*_H,ji / r` scaled by a single global thrust parameter `r > 0`. Because each bar's axial force shares the bar's 3D slope (`F_V,ji / F_H,ji = (z_i - z_j) / l_H,ji`), vertical equilibrium `∑_j F_V,ji = P_i` becomes linear in the unknown vault heights `z_i` using horizontal force densities `d_ji = l*_H,ji / l_H,ji`:
  `∑_j d_ji (z_i - z_j) = P_i · r`
  Halving `r` doubles the horizontal thrust for a shallower vault, while increasing `r` reduces thrust for a taller funicular profile.

### `16`-direction × `2`-ring compass label placement and `split = 0.46` `Scene3` `Lens` (`crates/stage/src/labels.rs:63:135`, `crates/stage/src/spatial.rs:42:111`)

![16-direction × 2-ring compass label collision geometry and split=0.46 Lens affine lockstep](../screenshots/tutorials/explain-13-labels-lens.png)

```rust
--8<-- "laika_viewer/crates/stage/src/labels.rs:63:135"
```

```rust
--8<-- "laika_viewer/crates/stage/src/spatial.rs:42:111"
```

When 3D nodes and cables orbit or morph, `Stage::place_labels` evaluates `32` candidate rectangles around each projected anchor `a = view.project(anchor3)`: `16` compass angles `θ_k = π/4 - 2π k / 16` across an inner `9 px` ring (`k < 16`) and an outer `22 px` ring (`k >= 16`), pushing line-attached midpoint labels clear of segment normal `(nx, ny)` whenever `|u · n| >= 0.45`. Each candidate box `b = [x0, y0, x1, y1]` accumulates collision penalties against placed labels (`300 + 4 * ix * iy`), projected 3D cables via Liang–Barsky chord length `clip_len` (`120 + 6 * l` within a `4 px` buffer), non-host node discs (`500`), and `split * W - 12` / top-bottom slide bounds (`800`), while granting the previous frame's winning slot `o.label_dir` a `-15.0` hysteresis bonus so labels stay rock-steady during interactive camera rotation.

To lock those 2D overlays onto the left WebGPU viewport (`default split = 0.46`, giving `736 px` of `W = 1600 px`), `Scene3::sync_camera` sets `self.doc.camera.orthographic = true`, converts slide zoom `zoom_pts = cam.zoom * stage.user[2] * scene_side.k` into physical camera distance `distance_m = vh / (2 * zoom_pts * tan(fov_y / 2))`, shifts `target_m` along `(right, up)` so `stage.origin()` lands inside `rect_3d`, and returns the exact `2 × 3` + `2 × 1` affine `Lens` (`p_slide = A * p_world + b`, where `A = [s_slide * right; -s_slide * up]` and `b = centre - A * target_m`).

## Build

> **Part I — Crate Manifest, Embedded `NewCM` OpenType `MATH` Fonts & TeX Engine (`Steps 1–15`)**

### Step 1 · `crates/stage/Cargo.toml`

Link `laika_rs`, `laika-viewer-{model,geometry,doc}`, `egui`, `ttf-parser` (`opentype-layout`), `swash`, `serde`, `serde_yaml_ng`, and `png` without `eframe` or `winit` so `crates/stage` runs headlessly in CPU tests and compiles for `wasm32-unknown-unknown`.

```toml
--8<-- "laika_viewer/crates/stage/Cargo.toml"
```

### Step 2 · `crates/stage/src/lib.rs`

Declare all `59` Stage submodules (`57` runtime modules plus `tests` and `deck_tests` gated under `#[cfg(test)]`, `60` `.rs` files including `lib.rs`) and re-export `Fonts`, `Atlas`, `Frame`, `Picture`, `paint_expr_at`, `Presentation`, `Stage`, `Scene3`, and `matrix_name_key`.

```rust
--8<-- "laika_viewer/crates/stage/src/lib.rs"
```

### Step 3 · `crates/stage/src/font_types.rs`

Define `FontId` constants (`MATH = 0`, `TEXT = 1`, `BOLD = 2`, `MONO = 3`), asset `FILES`, `Constants` holding all `41` OpenType `MATHConstants` fields (`39` `em`-normalized design-unit constants plus `2` script scale ratios), glyph ink-box `Metrics` (`advance`, `left`, `right`, `height`, `depth`, `italic`), and extensible `Part` / `Construction` descriptors.

```rust
--8<-- "laika_viewer/crates/stage/src/font_types.rs"
```

### Step 4 · `crates/stage/src/font.rs`

On native targets (`#[cfg(not(target_arch = "wasm32"))]`), `Fonts::embedded()` embeds the four `NewCM` `8.1.1` `.otf` faces (`1.14 MB` / `1.08 MiB` total) via `include_bytes!`; on `wasm32`, `Fonts::install_web_fonts` validates and caches lazy-fetched `.otf` byte buffers in `WEB_FONTS` on demand so cold CAD startup downloads zero math font bytes. Once loaded, `from_faces` parses `NewCMMath-Book.otf`'s `41` `MATHConstants` values, `MathVariants.min_connector_overlap` (`overlap`), `MathGlyphInfo` italic corrections and `TopAccentAttachment`s, and horizontal/vertical glyph `Construction` recipes with `RefCell`-cached glyph `Metrics`.

```rust
--8<-- "laika_viewer/crates/stage/src/font.rs"
```

### Step 5 · `crates/stage/src/tex_types.rs`

Define `Shape` (`Glyph`, `Rect`, `Stroke`, `Image` with `64`-bit `Shape::ident()` keys for `LCS` matching), positioned `Prim` and `Expr` (`Expr::part`), Knuth's `8` atom `Class`es, `Variant`, cramped/display/script `Style` transitions, AST `Node`, and lexed `Tok`.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_types.rs"
```

### Step 6 · `crates/stage/src/tex_symbols.rs`

Map Greek, operator, and relation control words (`symbol`), explicit horizontal spaces (`\,`, `\;`, `\!`, `\quad`, `\qquad`), `\big`..`\Bigg` fence multipliers, Mathematical Alphanumeric codepoints (`map_char`, including `ℎ` `U+210E` for italic `'h'`), and Knuth's `8 × 8` `mu` spacing table (`spacing`).

```rust
--8<-- "laika_viewer/crates/stage/src/tex_symbols.rs"
```

### Step 7 · `crates/stage/src/tex_lexer.rs`

Tokenize TeX strings into `Vec<Tok>`, preserving verbatim braced text after the `5` `RAW` commands (`["text", "textrm", "textbf", "mbox", "operatorname"]`), balancing nested `{{part}}` markers in `part_depth`, canonicalizing whitespace-independent selector keys in `normalize_key`, and parsing `#rrggbb[aa]` colours in `hex`.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_lexer.rs"
```

### Step 8 · `crates/stage/src/tex_commands.rs`

`Parser::command` dispatches `\frac`/`\dfrac`/`\tfrac`, `\sqrt`, `\left`..`\right`, font switches (`\mathbf`, `\boldsymbol`, `\mathrm`), big operators (`\sum` and `\prod` as `Node::OpGlyph(_, true)` with display limits above/below vs `\int` as `Node::OpGlyph('∫', false)` with side scripts, treating `\limits`, `\nolimits`, and `\notag` as zero-width `Node::Space(0.0)`), accents, `\overbrace`/`\underbrace`, `\cancel`, `\xrightarrow`, `\phantom`, `\boxed`, and `\textcolor`, logging any unknown command in `self.unknown`.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_commands.rs"
```

### Step 9 · `crates/stage/src/tex_parse.rs`

Recursive-descent `Parser` builds `Vec<Node>` ASTs, merging `^` and `_` in either order into `Node::Scripts` (or attaching labels onto `\underbrace`/`\overbrace`), converting `'` runs into superscript primes, reading `\color` arguments via `Parser::color_arg` (`Parser::raw_arg`), and indexing `{{...}}` spans as `PartPush`/`PartPop` pairs.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_parse.rs"
```

### Step 10 · `crates/stage/src/tex_box.rs`

`Ctx::list` lays out horizontal `MBox` sequences in `em` units, flattening transparent `PartPush`/`ColorPush` groups, reclassifying lone `Class::Bin` operators to `Class::Ord`, inserting `mu` spaces from `spacing`, and recording explicit `&` or first top-level `Class::Rel` (`=`) alignment offsets in `Expr::align`.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_box.rs"
```

### Step 11 · `crates/stage/src/tex_stretch.rs`

Implement `stretch_v`, `stretch_h`, `assemble` (repeating `extender` glyphs overlapped by `min_connector_overlap` up to `64` segments), and `op_glyph` (stretching display-level `st.level == 0` operators to `display_op_min` centred on `c.axis`).

```rust
--8<-- "laika_viewer/crates/stage/src/tex_stretch.rs"
```

### Step 12 · `crates/stage/src/tex_frac_delim.rs`

Lay out `frac` (rule centred on `c.axis`), cramped `sqrt` (stretched `'√'` + `radical_rule` vinculum), symmetric `delim_box` (`\left`..`\right`), `scripts` (italic-corrected superscripts and joint `sub_sup_gap` / `sup_bottom_max_with_sub` clearance), and `limits_box`.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_frac_delim.rs"
```

### Step 13 · `crates/stage/src/tex_nodes.rs`

`Ctx::node` dispatches math accents (`TopAccentAttachment` for single glyphs, `stretch_h` for wide `\widehat`/`\overrightarrow`), `\overline`/`\underline`, `\overbrace`/`\underbrace`, diagonal `\cancel` strokes, extensible `\xrightarrow`/`\xleftarrow`, zero-ink `\phantom`, and `\boxed` frames.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_nodes.rs"
```

### Step 14 · `crates/stage/src/tex_prose.rs`

Provide `typeset` (display or inline formulas), greedy word-wrapped `prose` mixing `NewCM10-Book`, `**bold**`, and shared-baseline inline `$...$` TeX spans, and `code` (`NewCMMono10-Book` with dimmed `#` comments).

```rust
--8<-- "laika_viewer/crates/stage/src/tex_prose.rs"
```

### Step 15 · `crates/stage/src/tex.rs`

Re-export `Expr`, `Prim`, `Rgba`, `Shape`, `hex`, `normalize_key`, `typeset`, `prose`, and `code` behind a compact public `tex` facade.

```rust
--8<-- "laika_viewer/crates/stage/src/tex.rs"
```

> **Part II — Quintic Tweening, Prefix Point Evaluator & `compas_fd` Solver (`Steps 16–19`)**

### Step 16 · `crates/stage/src/tween.rs`

Implement Perlin's C2 quintic `smooth(t)` (`6t⁵ - 15t⁴ + 10t³`), symmetric `there_and_back` pulses, straight linear RGBA interpolation (`mix`), and generic `Tween<T>` (`at`, `set`, `retarget`, `snap`, `busy`).

```rust
--8<-- "laika_viewer/crates/stage/src/tween.rs"
```

### Step 17 · `crates/stage/src/eval.rs`

Evaluate live scalar and 3D vector expressions over named `Points`—supporting prefix coordinate extractors `x(P)`, `y(P)`, `z(P)` alongside `len`/`dist`, `mid`, `lerp`, `unit`, `norm`, `sqrt`, and `abs`—and expand `{=expr:.k}` templates in `eval::fill` while clamping tiny negative values (`|v| < 0.5 * 10^-digits`) to `+0.0` so `-0.00` never flickers.

```rust
--8<-- "laika_viewer/crates/stage/src/eval.rs"
```

### Step 18 · `crates/stage/src/net.rs`

`Net` implements Schek's (1974) Force Density Method (`grid`, `connectivity`, `density`, `rhs`, `solve`) via simultaneous 3-column Gaussian elimination (`eliminate`), verified by `five_nodes_rest_at_the_weighted_average` and `a_grid_has_the_cables_of_its_rows_and_columns`.

```rust
--8<-- "laika_viewer/crates/stage/src/net.rs"
```

### Step 19 · `crates/stage/src/net_matrices.rs`

`Net::matrix(name)` eagerly solves the net and materializes any of the `15` Force Density matrices (`C`, `CN`, `CF`, `Q`, `q`, `L`, `l`, `f`, `DN`, `DF`, `U`, `xF`, `xN`, `p`, `b`) with `tex_name` subscript labels and `pattern = rows > 14 || cols > 14`.

```rust
--8<-- "laika_viewer/crates/stage/src/net_matrices.rs"
```

> **Part III — Declarative YAML Deck AST, Palettes & Structural Teaching Macros (`Steps 20–31`)**

### Step 20 · `crates/stage/src/deck_types.rs`

Define the immutable deck AST: `Index`, `Chapter`, `Grid`, `CameraSpec`, `Slide`, `Step`, `Action` (with `dur: Option<f64>`, `with: bool`, `delay: f64`), `Kind`, `Content`, `FlatSpec` and the 5-variant `FlatKind` (`Point`, `Line`, `Arrow`, `Polyline`, `Polygon`), `MatrixSpec`, `ObjSpec`, `Pos`, `Scalar`, `Theme`, and `PINNED`.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_types.rs"
```

### Step 21 · `crates/stage/src/deck_values.rs`

Provide panic-free `serde_yaml_ng::Value` readers (`text`, `num`, `num_text`, `pos`, `camera`, `mapping`) and `pictures(src)` scanning chapter YAML trees upfront so browser decks can prefetch referenced PNGs.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_values.rs"
```

### Step 22 · `crates/stage/src/deck_palette.rs`

Define symmetric `Theme::Light` (`#ffffff` paper) and `Theme::Dark` (`#000000` ground) colour tables (`pos` `#ff5c9a`, `neg` `#4c9bff`, `yellow` `#ffc400`, `accent` `#007bc4`, ...) plus per-chapter `palette:` `Override` resolution.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_palette.rs"
```

### Step 23 · `crates/stage/src/deck_matrix_flat.rs`

Parse YAML `matrix:` specs—evaluating named `Net` matrices (`matrix: CN` or `of: CN`) eagerly via `net.matrix(name)` at chapter parse time or reading explicit `rows:` tables—and parse 2D `drawing:` lists into `FlatKind::{Point, Line, Arrow, Polyline, Polygon}` shapes.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_matrix_flat.rs"
```

### Step 24 · `crates/stage/src/deck_content.rs`

Compile all `14` YAML object types (`point`, `line`, `arrow`, `polyline`, `polygon`, `cuboid`, `drawing`, `label`, `tex`, `text`, `code`, `image`, `matrix`, `row`) and `equation` shorthands (`eq`, `then`), caching line endpoints in `cx.ends` and numeric matrix entries in `cx.tables` for downstream teaching macros.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_content.rs"
```

### Step 25 · `crates/stage/src/deck_net.rs`

Define chapter compile context `Cx` (including active equation tracker `cx.eq: Option<String>`), parse `net:` (`grid: [n, m]` or explicit `free`/`fixed`/`cables` with `q`, `rim`, `lift`, `load`), generate 6-stop rank-coloured `show: forces` cable visuals, and expand `solve:` into parallel `2.0 s` `Kind::Move` actions across free nodes.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_net.rs"
```

### Step 26 · `crates/stage/src/deck_fill.rs`

Expand `$hole` parameters inside reusable chapter `blocks:` (`filled`) and lower the `fill: xF` and `reveal: C|CN|CF` pedagogical macros into synchronized 3D label morphs, `Fly` transfers, and cable colour highlights.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_fill.rs"
```

### Step 27 · `crates/stage/src/deck_macros.rs`

Lower five structural-mechanics macros into primitive actions: `project` (Cartesian `[x(..), y(..), z(..)]` cuboid drop-lines and component vectors), `walk` (head-to-tail 3D / TNA reciprocal force-polygon closure and `"back"` restoration), `node` (free-node cable star + matrix row highlight), `eliminate` (compile-time Gaussian row sweep emitting `Kind::Set` updates), and `multiply` (row-by-column highlight + `Show`).

```rust
--8<-- "laika_viewer/crates/stage/src/deck_macros.rs"
```

### Step 28 · `crates/stage/src/deck_actions.rs`

Parse all `19` action keys (`KINDS`: `add`, `write`, `remove`, `morph`, `derive`, `fly`, `indicate`, `box`, `color`, `move`, `camera`, `wait`, `set`, `dim`, `undim`, `clear`, `show`, `hide`, `play`) along with `dur:`, `with:`, and `delay:` timing modifiers.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_actions.rs"
```

### Step 29 · `crates/stage/src/deck_step.rs`

Compile slide `steps:` mappings into `Vec<Action>`, chaining `eq`, `then` (`Kind::Derive`), and `becomes` (`Kind::Morph`) through `cx.eq`, expanding `$block` templates and structural macros, and applying step-level `dur:`, `with:`, and `delay:` overrides.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_step.rs"
```

### Step 30 · `crates/stage/src/deck_parse.rs`

`index(src)` parses `index.yaml` manifests (requiring non-empty `chapters:`), and `chapter(src, name)` parses chapter points, `grid`, `blocks`, `net` (pre-populating `<node>_rest` equilibrium points), `camera`, `split` (defaulting to `0.46`), and `slides`.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_parse.rs"
```

### Step 31 · `crates/stage/src/deck.rs`

Re-export the parsed deck AST types, palette helpers, and `index` / `chapter` / `pictures` entry points behind the public `deck` module.

```rust
--8<-- "laika_viewer/crates/stage/src/deck.rs"
```

> **Part IV — `1600 × 900` Stage Runtime, Compass Labels, Rounded Matrices & `LCS` Morphing (`Steps 32–50`)**

### Step 32 · `crates/stage/src/run_types.rs`

Define `W = 1600.0`, `H = 900.0`, `DPrim`, `Draw` (`Prim`, `Label`, `Path`), the 4-variant `Fx` enum (`Appear`, `Vanish`, `Morph { .., copy: bool }`, `Indicate`), `Style`, `Anim`, and the `Stage` struct (`spatial` split index, `lens: Option<Lens>`, `objects3`, `cam_serial`, `epoch`).

```rust
--8<-- "laika_viewer/crates/stage/src/run_types.rs"
```

### Step 33 · `crates/stage/src/object.rs`

Manage live `Obj` instances, dynamic `{=expr}` `PointSet` evaluation, and sub-object selector resolution (`M[r,c]`, `M[r,:]`, `eq{part}`, and `row` item aliases).

```rust
--8<-- "laika_viewer/crates/stage/src/object.rs"
```

### Step 34 · `crates/stage/src/view.rs`

Implement orthographic `Cam` (with logarithmic zoom interpolation `a.zoom * (b.zoom / a.zoom).powf(t)`), `Lens`, `View::project` (delegating to `Lens { a, b }` when bound), `Stage::origin`, and `Stage::camera_for` bounding-box `fit:` framing.

```rust
--8<-- "laika_viewer/crates/stage/src/view.rs"
```

### Step 35 · `crates/stage/src/geometry.rs`

Define `Spatial` / `SpatialKind`, `laika_rs` kernel-backed 3D interpolation (`Point::lerp`, `Line::lerp`, `Polyline::morph`), 12-edge `cuboid_edges` expansion, and exact Liang–Barsky segment-rectangle chord length `clip_len`.

```rust
--8<-- "laika_viewer/crates/stage/src/geometry.rs"
```

### Step 36 · `crates/stage/src/labels.rs`

`Stage::place_labels` scores `16` compass directions × `2` rings (`9 px` and `22 px`) against placed labels, `clip_len` cable intersections, node discs, and slide boundaries with `-15.0` frame-to-frame slot hysteresis.

```rust
--8<-- "laika_viewer/crates/stage/src/labels.rs"
```

### Step 37 · `crates/stage/src/matrix.rs`

`Stage::matrix` lays out rounded-cell matrices (`#ff5c9a` positive, `#4c9bff` negative, neutral zero, `pattern` mode above `14 × 14`), choosing `ink` vs `bg` per cell via BT.601 luminance (`0.299 R + 0.587 G + 0.114 B`) and indexing `r,c`, `r,:`, `:,c`, `entries`, `cells`, `labels`, and `name` groups.

```rust
--8<-- "laika_viewer/crates/stage/src/matrix.rs"
```

### Step 38 · `crates/stage/src/layout.rs`

`Stage::typeset` caches compiled `Expr` blocks (`<= 4,000` entries), `Stage::compile` arranges horizontal `row:` items, and `Stage::relayout` aligns consecutive `Align::Equals` equations along a shared `=` x-axis, auto-scales wide blocks to fit `(split * W + 0.6 * MARGIN)..=(W - MARGIN)`, and scrolls tall derivation stacks smoothly over `RELAYOUT_MS = 650.0` ms.

```rust
--8<-- "laika_viewer/crates/stage/src/layout.rs"
```

### Step 39 · `crates/stage/src/morph.rs`

Implement `lcs`, 3-pass `match_prims` (`map:` → shared `{{part}}` → global `Shape::ident()` `lcs`), `lerp_prim`, and `Stage::morph_to` (`Fx::Morph` with `copy: false`).

```rust
--8<-- "laika_viewer/crates/stage/src/morph.rs"
```

### Step 40 · `crates/stage/src/actions_apply.rs`

`Stage::apply` executes `Add`, `Remove` (capturing 3D `ghosts` and 2D `Fx::Vanish` snapshots plus attached `.label` and `boxed` frames), `Clear`, `Morph`, and `Set` (`apply_set` updating matrix cell `[r,c]` and recomputing its sign fill and contrast in place).

```rust
--8<-- "laika_viewer/crates/stage/src/actions_apply.rs"
```

### Step 41 · `crates/stage/src/actions_style.rs`

Execute `Indicate` (`Fx::Indicate`), `Box` (`Fx::Appear` with `Style::Draw`), `Color`, `Move`, `Camera` (retargeting `self.cam` and incrementing `self.cam_serial += 1` without clearing manual `stage.user` orbit offsets), `Dim`/`Undim`, `Show`/`Hide`, and `Play`; colouring a `balance{...}` selector automatically co-highlights any visible matrix whose caption matches `matrix_name_key`.

```rust
--8<-- "laika_viewer/crates/stage/src/actions_style.rs"
```

### Step 42 · `crates/stage/src/actions_transfer.rs`

`apply_derive` and `apply_fly` relayout the destination equation or matrix cell and push `Fx::Morph { .., copy: true }` so matched symbols glide out of the source equation or 3D label while leaving the source intact (unless `keep == false`).

```rust
--8<-- "laika_viewer/crates/stage/src/actions_transfer.rs"
```

### Step 43 · `crates/stage/src/flat.rs`

Render 2D `Content::Drawing` constructions (`Stage::flat_draws`) with `32`-vertex open-ring nodes (`flat::circle`), `ARROWHEAD_LENGTH = 24.0` and `ARROWHEAD_ASPECT = 0.60` (`24.0 × 14.4 px`) vector arrowheads (`arrow`), and `trim_arrow_endpoints`.

```rust
--8<-- "laika_viewer/crates/stage/src/flat.rs"
```

### Step 44 · `crates/stage/src/draw.rs`

Materialize pixel-space primitives in `prims_of` (fading scrolled blocks near `TOP` and dimming hidden empty-matrix cells), build `28`-vertex rounded rectangles (`7` samples per corner arc) in `rounded`, capture vanish `snapshot`s, and trace progressive callout frames in `box_draws`.

```rust
--8<-- "laika_viewer/crates/stage/src/draw.rs"
```

### Step 45 · `crates/stage/src/run_overlays.rs`

`append_morph_overlays` evaluates active `Fx::Vanish` and `Fx::Morph` animations at timestamp `now`, fading outgoing primitives (`!copy`), interpolating paired `DPrim`s via `lerp_prim`, and fading incoming primitives over the trailing `65%` of the step.

```rust
--8<-- "laika_viewer/crates/stage/src/run_overlays.rs"
```

### Step 46 · `crates/stage/src/run_frame.rs`

`Stage::frame(now)` updates `{=expr}` formulas, places 3D compass labels, populates `self.objects3` (grid, active 3D geometry, and fading `ghosts`), records `self.spatial = out.len()` right after spatial draws, and appends 2D drawings, `box_draws`, equations, and morph overlays.

```rust
--8<-- "laika_viewer/crates/stage/src/run_frame.rs"
```

### Step 47 · `crates/stage/src/run_step.rs`

`Stage::begin`, `finish`, `duration`, and `tick` schedule sequential and `with: true` parallel actions in milliseconds, assigning verb-specific default durations (`0.3 s` `Dim`/`Undim`, `0.35 s` `Remove`/`Color`/`Clear`, `0.4 s` `Show`/`Hide`, `0.4..0.8 s` `Add`, `0.6 s` `Indicate`, `0.7 s` `Box`, `0.8 s` `Morph`/`Derive`/`Set`/`Fly`, `1.0 s` `Move`/`Camera`/`Wait`/`Play`) whenever `a.dur` is `None`.

```rust
--8<-- "laika_viewer/crates/stage/src/run_step.rs"
```

### Step 48 · `crates/stage/src/run_nav.rs`

Manage deck navigation (`Stage::new` with `split = 0.46`, `reset` incrementing `cam_serial` and `epoch` and resetting `user = [0.0, 0.0, 1.0]`, `next` snapping in-flight animations via `finish()`, `prev`, `slide`, `chapter_go`, deterministic `rebuild`, 1-based `open_at`, and camera-preserving `set_theme`).

```rust
--8<-- "laika_viewer/crates/stage/src/run_nav.rs"
```

### Step 49 · `crates/stage/src/check.rs`

Compute exact glyph-ink bounding boxes (`Stage::bounds`, `bbox`, `item_boxes`) and detect any `> 1 px` 2D block or 3D label collisions in `Stage::overlaps`.

```rust
--8<-- "laika_viewer/crates/stage/src/check.rs"
```

### Step 50 · `crates/stage/src/run.rs`

Re-export `Stage`, `Draw`, `DPrim`, `W`, and `H` from the `run` subsystem.

```rust
--8<-- "laika_viewer/crates/stage/src/run.rs"
```

> **Part V — `swash` Glyph/Halo Atlas, 4-Layer Slide Painter & `Scene3` Bridge (`Steps 51–59`)**

### Step 51 · `crates/stage/src/paint_atlas.rs`

`Atlas` shelf-packs unhinted `swash` outline masks (`slot`) and `dilate_alpha` subpixel Euclidean halos (`halo_slot`) as premultiplied-alpha texels inside a `2048 × 2048` `TextureOptions::LINEAR` `egui` texture alongside PNG `Picture` decoders and ETH Zurich / BRG marks.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_atlas.rs"
```

### Step 52 · `crates/stage/src/paint_frame.rs`

`Frame` maps `1600 × 900` slide coordinates onto landscape letterboxed rects or portrait top-3D / bottom-2D stacked sub-frames (`side`, `rect_3d`, `rect_2d`).

```rust
--8<-- "laika_viewer/crates/stage/src/paint_frame.rs"
```

### Step 53 · `crates/stage/src/paint_prims.rs`

Coalesce quantized atlas glyph quads and `4.5 px` `LABEL_HALO` quads into batched `egui::Mesh` draws (`Out`), flushing automatically before `28`-vertex `rounded` matrix cells, images, or dashed paths so painter z-order holds strictly.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_prims.rs"
```

### Step 54 · `crates/stage/src/paint_logos.rs`

Paint institutional bottom-right `logos`, 3D projected open-ring nodes (`r = 5.4 px` scaled) and `24.0 × 14.4 px` arrowheads (`paint_spatial_markers`), plus `paint_expr_at` for external 3D CAD viewport `$TeX$` overlays.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_logos.rs"
```

### Step 55 · `crates/stage/src/paint_slide.rs`

Composite the full slide (`paint` and `paint_with_options`): 2D ground fill, 3D/2D divider, 4-layer `rect_3d`-clipped spatial pass (`halo_prim` → `paint_spatial_markers` → `prim`), right-column equations/matrices, cross-fading `say` narration, progress strip, and error banner.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_slide.rs"
```

### Step 56 · `crates/stage/src/paint.rs`

Re-export `Atlas`, `Frame`, `Picture`, `dilate_alpha`, `picture`, `c32`, `paint`, `paint_with_options`, and `paint_expr_at`.

```rust
--8<-- "laika_viewer/crates/stage/src/paint.rs"
```

### Step 57 · `crates/stage/src/spatial_geom.rs`

Provide background-composited `over` colours, arc-length `trim_polyline` partial reveals, and zoom-adaptive world-space `push_dashed_segment` (`7 px` dash, `5 px` gap, capped at `512` segments).

```rust
--8<-- "laika_viewer/crates/stage/src/spatial_geom.rs"
```

### Step 58 · `crates/stage/src/spatial.rs`

`Scene3` synchronizes `Stage`'s orthographic camera into `Lens` (`sync_camera`) and diffs `(stage.epoch, self.last_objects == stage.objects3, bg, zoom_bucket, scale_bits)` in `sync_objects`, populating millimetre-scaled `laika_rs` `Point`, `Line` (with `0.88 * head` arrowhead shaft pullback), and `Polyline` entities only when 3D state actually changes.

```rust
--8<-- "laika_viewer/crates/stage/src/spatial.rs"
```

### Step 59 · `crates/stage/src/presentation.rs`

`Presentation` unites `Fonts`, `Stage`, `Atlas`, and `Frame`, loading `index.yaml` `chapters:` decks from local folders (`load_local`) or prefetched byte slices (`from_sources`) and handling keyboard navigation (`Space`/`→`/`←`, `↓`/`↑`, `Home`, `1..9`, `R`, `T`).

```rust
--8<-- "laika_viewer/crates/stage/src/presentation.rs"
```

> **Part VI — Unit Suite & Full 14-Deck Corpus Playthrough Verification (`Steps 60–61`)**

### Step 60 · `crates/stage/src/tests.rs`

Lock OpenType `MATH` fraction-axis centring (`|centre - axis| < 1e-3`), `{{part}}` key normalization, unknown-command reporting, nested `eq`/`then` YAML options, `{=expr}` formatting, `Light`/`Dark` palette symmetry, pink/blue/yellow matrix contrast, `dilate_alpha` halos, and landscape/portrait `Presentation::paint`.

```rust
--8<-- "laika_viewer/crates/stage/src/tests.rs"
```

### Step 61 · `crates/stage/src/deck_tests.rs`

Load and check zero `stage.errors` across all `14` `index.yaml` decks in `examples/stage/` (`equilibrium`, `force-density*`, `foppl-spatial-joint`, `thrust-network_analysis_*`, and `tutorials-{foundations,interaction,systems}`), while stepping through every chapter and step of the `11` mechanics decks at `16 ms` (`60 fps`) intervals to enforce lossless `Light`/`Dark` theme swaps, `balance{\mathbf{C}_N}` matrix-caption co-highlighting, slide-bounds containment, zero settled `overlaps()`, and `<= 0.5 px` TNA label-to-cable `clip_len` clearance.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_tests.rs"
```

## Run and observe

Lint all `61` files, run the unit and `14`-deck corpus verification suite, and check `wasm32` compilation ahead of [Tutorial 13](tutorial-twelve-web.md)'s browser `StageHost` wiring:

```sh
cargo clippy -p laika-viewer-stage --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-stage -- --nocapture
cargo xtest -p laika-viewer-stage -- five_nodes_rest_at_the_weighted_average --nocapture
cargo xtest -p laika-viewer-stage -- decks_rest_cleanly_at_every_step --nocapture
cargo check -p laika-viewer-stage --target wasm32-unknown-unknown
```

## Predict and try

Before running `five_nodes_rest_at_the_weighted_average` (`crates/stage/src/net.rs:169:192`), solve its 5-node spatial cable net by hand from `(C_N^T Q C_N) x_N = p_N - (C_N^T Q C_F) x_F`:

- **Given:** Free node `P_0` (initial guess `[3.6, 3.4, 1.9] m`) connected by four cables `a, b, c, d` of unit force density `q_1 = q_2 = q_3 = q_4 = 1 kN/m` to four fixed anchors `x_1 = [0, 0, 0]`, `x_2 = [5, 0, 3]`, `x_3 = [0, 7, 3]`, `x_4 = [7, 5, 0] m` under vertical load `p_0 = [0, 0, -5] kN`.
- **1. Weighted Laplacian & anchor coupling:** With `C_N = [1, 1, 1, 1]^T`, `C_F = -I_4`, and `Q = I_4`, `D_N = C_N^T Q C_N = [4]` and `D_F = C_N^T Q C_F = [-1, -1, -1, -1]`.
- **2. Equilibrium position `x_0`:** `b = p_0 - D_F x_F = [0, 0, -5] + (x_1 + x_2 + x_3 + x_4) = [0, 0, -5] + [12, 12, 6] = [12, 12, 1]`, giving `x_0 = b / 4 = [3.0, 3.0, 0.25] m`—completely independent of the `[3.6, 3.4, 1.9]` starting coordinates.
- **3. Cable tension `f_a` on `P_0 → P_1`:** Since `3² + 3² + 0.25² = 18 + 1/16 = 289/16 = (17/4)²`, cable `a` has exact rational length `l_a = 17/4 = 4.25 m` and tension `f_a = q_a * l_a = 4.25 kN`.

Run both Force Density tests to confirm `x_0 = [3.0, 3.0, 0.25]`, `f_a = "4.25"`, and automatic `pattern = true` sparsity switching on `Net::grid(10, 10)` (`180` cables × `100` nodes):

```sh
cargo xtest -p laika-viewer-stage -- five_nodes_rest_at_the_weighted_average --nocapture
cargo xtest -p laika-viewer-stage -- a_grid_has_the_cables_of_its_rows_and_columns --nocapture
```

## Question and answer

**Why does `Stage` pair OpenType `MATH` primitives via 3-pass `match_prims` (`map:` → `{{part}}` → `Shape::ident()` `LCS`) instead of cross-fading rasterized equation bitmaps?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace what happens visually when morphing `(C_N^T Q C_N) x_N + (C_N^T Q C_F) x_F = p_N` into `D_N x_N = p_N - D_F x_F`. Cross-fading two images blurs every glyph in place and hides the fact that `(C_N^T Q C_F) x_F` moved across `=` with a sign change.

    **The answer:** Because `tex_box.rs` emits each glyph and fraction bar as an individual vector-positioned `Prim` carrying a `(font, gid)` identity and optional `{{part}}` tag, `match_prims` pairs shared sub-formulas and symbols directly between steps and interpolates `(x, y, size, color)` via `lerp_prim`—sampling quantized unhinted `swash` glyphs cleanly while algebraic terms travel across the equality sign.

## Validation

Run `cargo clippy -p laika-viewer-stage --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika-viewer-stage`, and `cargo check -p laika-viewer-stage --target wasm32-unknown-unknown` to confirm zero warnings and all `13` unit, `14`-deck error-free load, and `11`-mechanics-deck `60 fps` playthrough, overlap, and TNA cable-clearance tests passing.
