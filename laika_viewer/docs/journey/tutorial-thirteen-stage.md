# Tutorial 12 · Stage mathematical presentations, OpenType MATH TeX, FD and TNA

## Goal

Build `laika-viewer-stage` (`63` files) combining an OpenType `MATH` TeX typesetter, 3-pass `LCS` formula morphing, sign-colored matrices, Schek Force Density and Block Thrust Network Analysis solvers, and a 3D-Left / 2D-Right `Scene3` bridge across `14` YAML decks.

![Interactive Thrust Network Analysis & Force Density Stage presentation: 3D form and force diagrams on the left, OpenType MATH TeX equations and matrices on the right](../screenshots/tutorials/t13.png)

## How it works

`laika-viewer-stage` renders interactive lectures on a `1600 × 900` slide canvas (`Frame` letterboxes landscape screens and stacks 3D-above-2D on portrait viewports):

- **OpenType `MATH` layout (`font_types.rs`, `font.rs`, `tex_symbols.rs`, `tex_mbox.rs`, `tex_box.rs`, `tex_stretch.rs`, `tex_frac_delim.rs`):** `Fonts` parses four `NewCM` `8.1.1` faces (`MATH`, `TEXT`, `BOLD`, `MONO`), normalizing `41` OpenType `MATH` `Constants` fields into `em` ratios so `Ctx` typesets `MBox` boxes, `1/18 em` (`mu`) atom lists, fractions, radicals, scripts, and extensible delimiters.
- **Glyph/halo atlas and single-evaluation slide paint (`paint_atlas.rs`, `paint_prims.rs`, `paint_logos.rs`, `paint_slide.rs`, `presentation.rs`, `flat.rs`, `spatial.rs`):** `Atlas` packs unhinted `swash` masks and `dilate_alpha` Euclidean halos into a `2048 × 2048` texture while `Presentation::paint_prepared` forwards a single `Stage::frame` draw list to `paint_draws`, layering shafts, label halos, `24.0 × 14.4 px` arrowheads, open-ring nodes, and glyph ink.
- **3-pass `LCS` morphs and sign matrices (`morph.rs`, `matrix.rs`, `matrix_labels.rs`, `run_overlays.rs`):** `match_prims` pairs `map:` selectors, `{{part}}` spans, and `Shape::ident()` `lcs` matches along quintic `smooth(t)` trajectories, while `Stage::matrix` and `append_matrix_labels_and_name` build square `#ff5c9a` / `#4c9bff` cells with BT.601 luminance contrast and row/column margin captions.
- **Force Density and Thrust Network Analysis (`net.rs`, `net_matrices.rs`, `eval.rs`, `deck_macros.rs`):** `Net` solves Schek's linear system `(C_N^T Q C_N) x_N = p_N - (C_N^T Q C_F) x_F` and exposes `15` named matrices, while `project` and `walk` build Block's reciprocal form and force diagrams `Γ` and `Γ*`.
- **Compass labels and `Scene3` `Lens` (`labels.rs`, `geometry.rs`, `view.rs`, `spatial.rs`):** `Scene3::sync_camera` locks orthographic WebGPU projection on the `split = 0.46` left pane (`p_slide = A * p_world + b`), and `Stage::place_labels` scores `32` compass slots (`9 px` and `22 px` rings) with `-15` slot hysteresis.

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md), [Tutorial 2](tutorial-two-geometry.md), [Tutorial 6](tutorial-six-document.md), and [Tutorial 9](tutorial-nine-ui.md). Owns **63 files** in `crates/stage/`:

1. `crates/stage/Cargo.toml`
2. `crates/stage/src/lib.rs`
3. `crates/stage/src/font_types.rs`
4. `crates/stage/src/font.rs`
5. `crates/stage/src/tex_types.rs`
6. `crates/stage/src/tex_symbols.rs`
7. `crates/stage/src/tex_lexer.rs`
8. `crates/stage/src/tex_commands.rs`
9. `crates/stage/src/tex_parse.rs`
10. `crates/stage/src/tex_mbox.rs`
11. `crates/stage/src/tex_box.rs`
12. `crates/stage/src/tex_stretch.rs`
13. `crates/stage/src/tex_frac_delim.rs`
14. `crates/stage/src/tex_nodes.rs`
15. `crates/stage/src/tex_prose.rs`
16. `crates/stage/src/tex.rs`
17. `crates/stage/src/tween.rs`
18. `crates/stage/src/eval.rs`
19. `crates/stage/src/net.rs`
20. `crates/stage/src/net_matrices.rs`
21. `crates/stage/src/deck_types.rs`
22. `crates/stage/src/deck_values.rs`
23. `crates/stage/src/deck_palette.rs`
24. `crates/stage/src/deck_matrix_flat.rs`
25. `crates/stage/src/deck_content.rs`
26. `crates/stage/src/deck_net.rs`
27. `crates/stage/src/deck_fill.rs`
28. `crates/stage/src/deck_macros.rs`
29. `crates/stage/src/deck_actions.rs`
30. `crates/stage/src/deck_step.rs`
31. `crates/stage/src/deck_parse.rs`
32. `crates/stage/src/deck.rs`
33. `crates/stage/src/run_types.rs`
34. `crates/stage/src/object.rs`
35. `crates/stage/src/view.rs`
36. `crates/stage/src/geometry.rs`
37. `crates/stage/src/labels.rs`
38. `crates/stage/src/matrix_labels.rs`
39. `crates/stage/src/matrix.rs`
40. `crates/stage/src/layout.rs`
41. `crates/stage/src/morph.rs`
42. `crates/stage/src/actions_apply.rs`
43. `crates/stage/src/actions_style.rs`
44. `crates/stage/src/actions_transfer.rs`
45. `crates/stage/src/flat.rs`
46. `crates/stage/src/draw.rs`
47. `crates/stage/src/run_overlays.rs`
48. `crates/stage/src/run_frame.rs`
49. `crates/stage/src/run_step.rs`
50. `crates/stage/src/run_nav.rs`
51. `crates/stage/src/check.rs`
52. `crates/stage/src/run.rs`
53. `crates/stage/src/paint_atlas.rs`
54. `crates/stage/src/paint_frame.rs`
55. `crates/stage/src/paint_prims.rs`
56. `crates/stage/src/paint_logos.rs`
57. `crates/stage/src/paint_slide.rs`
58. `crates/stage/src/paint.rs`
59. `crates/stage/src/spatial_geom.rs`
60. `crates/stage/src/spatial.rs`
61. `crates/stage/src/presentation.rs`
62. `crates/stage/src/tests.rs`
63. `crates/stage/src/deck_tests.rs`

### Append-only checkpoint slice (`Stage 12`)

Append `"crates/stage"`, `laika-viewer-stage`, `ttf-parser`, and `swash` to root `Cargo.toml`, and append `pub use laika_viewer_stage as stage;` to `src/lib.rs`:

```toml
# Append to [workspace].members in root Cargo.toml:
    "crates/stage",

# Append to [workspace.dependencies]:
laika-viewer-stage = { path = "crates/stage" }
ttf-parser = { version = "0.25", default-features = false, features = ["opentype-layout"] }
swash = "=0.2.10"

# Append to [dependencies] in root Cargo.toml:
laika-viewer-stage.workspace = true
```

```rust
// Append to root src/lib.rs (not crates/*/src/lib.rs):
pub use laika_viewer_stage as stage;
```

## Core code walkthrough

Each code block below is a read-only excerpt that explains an idea. Type the full files in **Build**.

### Declarative Stage YAML decks, `/laika_viewer_math*` skills, and `FastMCP` deck verification (`examples/stage/force-density-materialization/03-net.yaml:6:29`)

Every deck in `examples/stage/<slug>/` pairs an `index.yaml` chapter manifest with declarative chapter YAML files (`net:` or `points:`, `slides:`, `steps:`, `say:`, `eq:`, `solve:`):

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 6–29 of `examples/stage/force-density-materialization/03-net.yaml`, from the `examples/` folder you copied during setup.

```yaml
--8<-- "laika_viewer/examples/stage/force-density-materialization/03-net.yaml:6:29"
```

- **Declarative chapter grammar (`03-net.yaml`):** `net:` defines the `9 × 9` corner-anchored saddle grid (`lift: {n0_0: 4, n8_8: 4}`, interior `q: 1`, boundary `rim: 10`, gravity `load: [0, 0, -0.1]`), while each step pairs one present-tense `say:` narration sentence with `show:`, `solve: true` (expanding `Net::solve` into parallel 3D `Kind::Move` node trajectories), and OpenType `MATH` `eq:` formulas.
- **`/laika_viewer_math` skill family (`.agents/skills` / `.claude/skills`):**
  - `/laika_viewer_math` — end-to-end authoring workflow, single-sentence `say:` discipline, consistent `n0..`, `e0..`, `f_k`, `q_k` notation, and green-load / pink-projection / blue-force colour rules.
  - `/laika_viewer_math_scene` — choosing `net:` cable nets (yielding all `15` matrices and solved shapes) vs named `points:` 3D scenes and `camera:` views.
  - `/laika_viewer_math_steps` — concise step keys (`eq:`, `then:`, `becomes:`, `row:`, `matrix:`, `fill:`, `reveal:`) and reusable `$hole` chapter `blocks:`.
  - `/laika_viewer_math_motion` — purposeful 3D node/arrow movements (`solve:`, `derive:`, `fly:`) without gratuitous camera churn.
  - `/laika_viewer_math_publish` — step-by-step visual inspection, overlap tests, and optional R2 YAML/PNG asset sync.
- **`FastMCP` Stage tools (`laika_mcp/`):** Agents inspect and validate decks headlessly via `stage_list_decks()`, `stage_inspect_deck(...)`, and `stage_verify_decks(...)` (running `decks_rest_cleanly_at_every_step` across all `14` decks at `16 ms` intervals).

### OpenType `MATH` metrics and Euclidean contour halos (`crates/stage/src/tex_frac_delim.rs:7:76`, `crates/stage/src/paint_atlas.rs:27:65`)

![OpenType MATH fraction and radical metrics, swash Euclidean halo dilation, and 4-layer node-rim arrowhead pullback](../screenshots/tutorials/explain-13-stage.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 7–76 of `crates/stage/src/tex_frac_delim.rs`. Type the full file in [Step 13 · `tex_frac_delim.rs`](#step-13-cratesstagesrctex_frac_delimrs).

```rust
--8<-- "laika_viewer/crates/stage/src/tex_frac_delim.rs:7:76"
```

- **Fractions (`Ctx::frac`):** Centres rule thickness `t = c.rule * fsc` on `axis = c.axis * fsc` and shifts numerator/denominator baselines to `(u, v)` with clear ink gaps `(g_n, g_d)`.
- **Radicals and delimiters (`Ctx::sqrt`, `Ctx::stretch_v`):** Typesets radicands in `st.cramp()` under the vinculum and stretches tall fences through `MathVariants` optical glyphs before overlapping `extender` pieces by `min_connector_overlap`.
- **Scripts and `mu` spacing (`Ctx::scripts`, `Ctx::list`):** Stacks display limits on `\sum` and `\prod`, applies italic correction `bw + italic` on side superscripts, and inserts Knuth's `8 × 8` `mu` (`1/18 em`) inter-atom spaces.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 27–65 of `crates/stage/src/paint_atlas.rs`. Type the full file in [Step 53 · `paint_atlas.rs`](#step-53-cratesstagesrcpaint_atlasrs).

```rust
--8<-- "laika_viewer/crates/stage/src/paint_atlas.rs:27:65"
```

`paint_prims::prim` quantizes glyph heights (`1 px`, `2 px`, `4 px` steps) and caches unhinted `swash` masks as premultiplied RGBA, while `dilate_alpha` builds `LABEL_HALO = 4.5 px` Euclidean contour ramps `cov = clamp(R + 0.5 - d, 0, 1)` so 3D math labels remain legible over crossing cables.

### 3-pass `LCS` formula morphing and `paint_prepared` single-pass compositing (`crates/stage/src/morph.rs:59:122`, `crates/stage/src/presentation.rs:159:183`)

![3-pass LCS token alignment and smooth(p) glyph interpolation](../screenshots/tutorials/explain-13-lcs-morph.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 59–122 of `crates/stage/src/morph.rs`. Type the full file in [Step 41 · `morph.rs`](#step-41-cratesstagesrcmorphrs).

```rust
--8<-- "laika_viewer/crates/stage/src/morph.rs:59:122"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 159–183 of `crates/stage/src/presentation.rs`. Type the full file in [Step 61 · `presentation.rs`](#step-61-cratesstagesrcpresentationrs).

```rust
--8<-- "laika_viewer/crates/stage/src/presentation.rs:159:183"
```

- **Pass 1 (`map:`):** Pairs explicit selector groups (`M[r,c]`, `{part}`) first via `lcs` over `Shape::ident()`.
- **Pass 2 (`{{part}}`):** Pairs shared normalized `{{...}}` spans in `src.parts` and `dst.parts` so multi-glyph algebraic blocks travel together across `=`.
- **Pass 3 (global `LCS`):** Runs dynamic-programming `lcs` across remaining unmatched `u64` `Shape::ident()` keys and interpolates `(x, y, size, color)` via `lerp_prim` along `smooth(p) = 6p⁵ - 15p⁴ + 10p³`.
- **Single-frame `paint_prepared` (`paint_draws` in `paint_slide.rs`):** Evaluates `Stage::frame(now_ms)` once per frame (shared with `Scene3::sync_objects`), then `paint_prepared` calls `paint_draws` to layer WebGPU shafts pulled back by `0.88 * head`, `halo_prim` halos, `24.0 × 14.4 px` arrowheads and `r = 5.4 px` open-ring nodes, sharp glyph ink, and the right-hand derivation column.

### Schek (1974) Force Density and Block (2007) Thrust Network Analysis (`crates/stage/src/net.rs:115:158`)

![Schek 1974 3D Force Density cable net equilibrium and Block 2007 TNA parallel reciprocal diagrams](../screenshots/tutorials/explain-13-fd-tna.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 115–158 of `crates/stage/src/net.rs`. Type the full file in [Step 19 · `net.rs`](#step-19-cratesstagesrcnetrs).

```rust
--8<-- "laika_viewer/crates/stage/src/net.rs:115:158"
```

- **Force Density (`net.rs`, `net_matrices.rs`):** Partitioning branch-node incidence `C` into free `C_N` and fixed `C_F` columns and prescribing `q_k = f_k / l_k` (`Q = diag(q)`) linearizes 3D equilibrium into `(C_N^T Q C_N) x_N = p_N - (C_N^T Q C_F) x_F`. `Net::solve` solves `D_N x_N = b` across `[x, y, z]` via `eliminate`, and `net.matrix(name)` materializes all `15` matrices (`pattern = true` above `14 × 14`).
- **Thrust Network Analysis (`deck_macros.rs`):** Closing the parallel reciprocal force diagram `Γ*` (`e*_k ∥ e_k`) enforces horizontal balance `∑_j F_H,ji = 0` with `F_H,ji = l*_H,ji / r`, linearizing vault heights `z_i` via `∑_j d_ji (z_i - z_j) = P_i · r` where `d_ji = l*_H,ji / l_H,ji`.

### Compass label placement and `split = 0.46` `Scene3` `Lens` (`crates/stage/src/labels.rs:60:132`, `crates/stage/src/spatial.rs:42:111`)

![16-direction × 2-ring compass label collision geometry and split=0.46 Lens affine lockstep](../screenshots/tutorials/explain-13-labels-lens.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 60–132 of `crates/stage/src/labels.rs`. Type the full file in [Step 37 · `labels.rs`](#step-37-cratesstagesrclabelsrs).

```rust
--8<-- "laika_viewer/crates/stage/src/labels.rs:60:132"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 42–111 of `crates/stage/src/spatial.rs`. Type the full file in [Step 60 · `spatial.rs`](#step-60-cratesstagesrcspatialrs).

```rust
--8<-- "laika_viewer/crates/stage/src/spatial.rs:42:111"
```

`Stage::place_labels` scores `32` candidate boxes (`16` angles across `9 px` and `22 px` rings) against placed labels, Liang–Barsky `clip_len` cable chords, node discs, and slide borders, adding a `-15.0` bonus to `o.label_dir` for temporal stability. `Scene3::sync_camera` locks `doc.camera.orthographic = true` on the `split = 0.46` (`736 px`) left pane and returns the affine `Lens` `p_slide = A * p_world + b`.

## Build

### Step 1 · `crates/stage/Cargo.toml`

Links `laika_rs`, `laika-viewer-{model,geometry,doc}`, `egui`, `ttf-parser`, `swash`, `serde`, `serde_yaml_ng`, and `png` without `eframe` or `winit`.

```toml
--8<-- "laika_viewer/crates/stage/Cargo.toml"
```

### Step 2 · `crates/stage/src/lib.rs`

Declares all `61` Stage submodules (`59` production + `2` test modules) and re-exports `Fonts`, `Atlas`, `Frame`, `Picture`, `paint_expr_at`, `Presentation`, `Stage`, `Scene3`, and `matrix_name_key`.

```rust
--8<-- "laika_viewer/crates/stage/src/lib.rs"
```

### Step 3 · `crates/stage/src/font_types.rs`

Defines `FontId` (`MATH`, `TEXT`, `BOLD`, `MONO`), `Constants` (`41` OpenType `MATH` constant fields), glyph `Metrics`, and extensible `Part`/`Construction` descriptors.

```rust
--8<-- "laika_viewer/crates/stage/src/font_types.rs"
```

### Step 4 · `crates/stage/src/font.rs`

Embeds the four `NewCM` `.otf` faces on native targets, caches web fonts on `wasm32`, and parses OpenType `MATH` constants, italics, accents, and variants.

```rust
--8<-- "laika_viewer/crates/stage/src/font.rs"
```

### Step 5 · `crates/stage/src/tex_types.rs`

Defines `Shape` (`64`-bit `ident()` keys), `Prim`, `Expr`, Knuth's `8` atom `Class`es, `Variant`, `Style`, AST `Node`, and lexed `Tok`.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_types.rs"
```

### Step 6 · `crates/stage/src/tex_symbols.rs`

Maps TeX control words (`symbol`), horizontal spaces, fence sizes, Mathematical Alphanumeric codepoints (`map_char`), and Knuth's `8 × 8` `mu` `spacing` table.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_symbols.rs"
```

### Step 7 · `crates/stage/src/tex_lexer.rs`

Tokenizes TeX input into `Vec<Tok>`, preserving verbatim `RAW` command arguments, balancing `{{part}}` spans, normalizing selector keys, and parsing `#rrggbb` hex colours.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_lexer.rs"
```

### Step 8 · `crates/stage/src/tex_commands.rs`

Reads raw and colour arguments, and dispatches fractions, radicals, `\left`..`\right` fences, font switches, big operators (`\sum`, `\prod`, `\int`), accents, braces, `\cancel`, `\boxed`, and `\textcolor` in `Parser::command`.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_commands.rs"
```

### Step 9 · `crates/stage/src/tex_parse.rs`

Builds `Vec<Node>` ASTs by recursive descent, merging `^`/`_` into `Node::Scripts`, converting primes, and indexing `{{...}}` `PartPush`/`PartPop` spans. Nesting stops at `64` levels, so a broken formula cannot overflow the stack.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_parse.rs"
```

### Step 10 · `crates/stage/src/tex_mbox.rs`

Defines the `em`-unit sub-formula box `MBox`, typesetting context `Ctx`, rule primitive `rect`, and `glyph`, `char_box`, and `\text{...}` `text_box` builders.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_mbox.rs"
```

### Step 11 · `crates/stage/src/tex_box.rs`

Lays out horizontal `MBox` lists in `em` units, reclassifies unary `Class::Bin` minus signs, inserts `mu` spaces, and records `=` alignment offsets.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_box.rs"
```

### Step 12 · `crates/stage/src/tex_stretch.rs`

Implements vertical/horizontal glyph stretching (`stretch_v`, `stretch_h`), overlapped `extender` assembly (`assemble`), and axis-centred display operators (`op_glyph`).

```rust
--8<-- "laika_viewer/crates/stage/src/tex_stretch.rs"
```

### Step 13 · `crates/stage/src/tex_frac_delim.rs`

Lays out axis-centred `frac`, cramped `sqrt`, symmetric `delim_box`, italic-corrected `scripts`, and display `limits_box`.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_frac_delim.rs"
```

### Step 14 · `crates/stage/src/tex_nodes.rs`

Lays out math accents (`Metrics.accent`), over/underlines, braces, diagonal `\cancel` strokes, extensible arrows, `\phantom`, and `\boxed` frames.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_nodes.rs"
```

### Step 15 · `crates/stage/src/tex_prose.rs`

Provides `typeset` formulas, word-wrapped `prose` mixing `NewCM10-Book`, bold spans, and inline TeX math spans, and `NewCMMono10-Book` `code` blocks.

```rust
--8<-- "laika_viewer/crates/stage/src/tex_prose.rs"
```

### Step 16 · `crates/stage/src/tex.rs`

Re-exports `Expr`, `Prim`, `Rgba`, `Shape`, `hex`, `normalize_key`, `typeset`, `prose`, and `code` behind the `tex` module.

```rust
--8<-- "laika_viewer/crates/stage/src/tex.rs"
```

### Step 17 · `crates/stage/src/tween.rs`

Implements quintic `smooth(t)`, `there_and_back` pulses, linear RGBA `mix`, and generic `Tween<T>` interpolation.

```rust
--8<-- "laika_viewer/crates/stage/src/tween.rs"
```

### Step 18 · `crates/stage/src/eval.rs`

Evaluates scalar and 3D vector expressions over named `Points` (`x(P)`, `len`, `mid`, `lerp`, `unit`) and formats `{=expr:.k}` templates without `-0.00` flicker.

```rust
--8<-- "laika_viewer/crates/stage/src/eval.rs"
```

### Step 19 · `crates/stage/src/net.rs`

Implements Schek's Force Density solver (`Net::grid`, `connectivity`, `density`, `rhs`, `solve`, and 3-column Gaussian `eliminate`).

```rust
--8<-- "laika_viewer/crates/stage/src/net.rs"
```

### Step 20 · `crates/stage/src/net_matrices.rs`

Materializes all `15` named Force Density matrices (`C`, `CN`, `CF`, `Q`, `DN`, `DF`, `U`, `xN`, ...) in `Net::matrix(name)`.

```rust
--8<-- "laika_viewer/crates/stage/src/net_matrices.rs"
```

### Step 21 · `crates/stage/src/deck_types.rs`

Defines the immutable YAML deck AST (`Index`, `Chapter`, `Slide`, `Step`, `Action`, `Kind`, `Content`, `FlatSpec`, `MatrixSpec`, `ObjSpec`, and `Theme`).

```rust
--8<-- "laika_viewer/crates/stage/src/deck_types.rs"
```

### Step 22 · `crates/stage/src/deck_values.rs`

Provides panic-free `serde_yaml_ng::Value` extractors (`text`, `num`, `pos`, `camera`, `mapping`) and `pictures(src)` PNG asset discovery.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_values.rs"
```

### Step 23 · `crates/stage/src/deck_palette.rs`

Defines `Theme::Light` and `Theme::Dark` colour tables (`pos`, `neg`, `yellow`, `accent`) and per-chapter `palette:` `Override` resolution.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_palette.rs"
```

### Step 24 · `crates/stage/src/deck_matrix_flat.rs`

Parses YAML `matrix:` specs (evaluating `Net` matrices or literal `rows:`) and 2D `drawing:` primitives (`FlatKind`).

```rust
--8<-- "laika_viewer/crates/stage/src/deck_matrix_flat.rs"
```

### Step 25 · `crates/stage/src/deck_content.rs`

Compiles all `14` YAML object types (`point`, `line`, `arrow`, `polyline`, `cuboid`, `tex`, `matrix`, `row`, ...) and `equation` shorthands.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_content.rs"
```

### Step 26 · `crates/stage/src/deck_net.rs`

Defines chapter compile context `Cx`, parses `net:` grids/cables, colours `show: forces` ranks, and expands `solve:` into parallel `Kind::Move` actions.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_net.rs"
```

### Step 27 · `crates/stage/src/deck_fill.rs`

Expands parameter placeholders inside reusable chapter `blocks:` (`filled`) and lowers `fill: xF` and `reveal: C|CN|CF` into morphs, `Fly` transfers, and highlights.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_fill.rs"
```

### Step 28 · `crates/stage/src/deck_macros.rs`

Lowers `project`, `walk` (TNA reciprocal polygon closure), `node`, `eliminate`, and `multiply` teaching macros into primitive actions.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_macros.rs"
```

### Step 29 · `crates/stage/src/deck_actions.rs`

Parses all `19` action verbs (`KINDS`: `add`, `write`, `remove`, `morph`, `derive`, `fly`, `indicate`, `move`, `camera`, `set`, ...) and timing modifiers.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_actions.rs"
```

### Step 30 · `crates/stage/src/deck_step.rs`

Compiles slide `steps:` into `Vec<Action>`, chaining `eq`/`then`/`becomes`, expanding reusable `blocks:` templates, and applying `dur:`, `with:`, and `delay:`.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_step.rs"
```

### Step 31 · `crates/stage/src/deck_parse.rs`

Parses `index.yaml` manifests in `index(src)` and chapter points, `grid`, `blocks`, `net`, `camera`, `split` (`0.46` default), and `slides` in `chapter(src, name)`.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_parse.rs"
```

### Step 32 · `crates/stage/src/deck.rs`

Re-exports the deck AST types, palette helpers, and `index`, `chapter`, and `pictures` entry points.

```rust
--8<-- "laika_viewer/crates/stage/src/deck.rs"
```

### Step 33 · `crates/stage/src/run_types.rs`

Defines `W = 1600.0`, `H = 900.0`, `DPrim`, `Draw`, `Fx`, `Style`, `Anim`, and the `Stage` runtime state struct.

```rust
--8<-- "laika_viewer/crates/stage/src/run_types.rs"
```

### Step 34 · `crates/stage/src/object.rs`

Manages live `Obj` instances, `{=expr}` `PointSet` evaluation, and sub-object selector resolution (`M[r,c]`, `M[r,:]`, `eq{part}`).

```rust
--8<-- "laika_viewer/crates/stage/src/object.rs"
```

### Step 35 · `crates/stage/src/view.rs`

Implements orthographic `Cam` with logarithmic zoom tweening, `Lens`, `View::project`, `Stage::origin`, and `Stage::camera_for` `fit:` framing.

```rust
--8<-- "laika_viewer/crates/stage/src/view.rs"
```

### Step 36 · `crates/stage/src/geometry.rs`

Defines `Spatial`/`SpatialKind`, `laika_rs` 3D `lerp`/`morph` helpers, 12-edge `cuboid_edges`, and Liang–Barsky chord length `clip_len`.

```rust
--8<-- "laika_viewer/crates/stage/src/geometry.rs"
```

### Step 37 · `crates/stage/src/labels.rs`

Places 3D TeX labels in `Stage::place_labels` across `16` compass directions × `2` rings (`9 px`, `22 px`) with `-15.0` hysteresis.

```rust
--8<-- "laika_viewer/crates/stage/src/labels.rs"
```

### Step 38 · `crates/stage/src/matrix_labels.rs`

Positions row/column margin labels, bottom matrix `name` captions, and positive-origin coordinates in `append_matrix_labels_and_name`.

```rust
--8<-- "laika_viewer/crates/stage/src/matrix_labels.rs"
```

### Step 39 · `crates/stage/src/matrix.rs`

Lays out square sign-coloured matrices (`#ff5c9a` positive, `#4c9bff` negative, `pattern` above `14 × 14`) with BT.601 luminance ink contrast.

```rust
--8<-- "laika_viewer/crates/stage/src/matrix.rs"
```

### Step 40 · `crates/stage/src/layout.rs`

Caches `Expr` blocks (`<= 4,000`), arranges `row:` items, aligns `Align::Equals` stacks, auto-scales wide formulas, and scrolls tall derivations.

```rust
--8<-- "laika_viewer/crates/stage/src/layout.rs"
```

### Step 41 · `crates/stage/src/morph.rs`

Implements `lcs`, 3-pass `match_prims` (`map:` → `{{part}}` → `Shape::ident()`), `lerp_prim`, and `Stage::morph_to`.

```rust
--8<-- "laika_viewer/crates/stage/src/morph.rs"
```

### Step 42 · `crates/stage/src/actions_apply.rs`

Executes `Add`, `Remove` (capturing 3D `ghosts` and `Fx::Vanish` snapshots), `Clear`, `Morph`, and in-place matrix cell `Set` in `Stage::apply`.

```rust
--8<-- "laika_viewer/crates/stage/src/actions_apply.rs"
```

### Step 43 · `crates/stage/src/actions_style.rs`

Executes `Indicate`, `Box`, `Color` (with `balance{...}` matrix-caption co-highlighting), `Move`, `Camera`, `Dim`/`Undim`, `Show`/`Hide`, and `Play`.

```rust
--8<-- "laika_viewer/crates/stage/src/actions_style.rs"
```

### Step 44 · `crates/stage/src/actions_transfer.rs`

Implements `apply_derive` and `apply_fly` (`Fx::Morph` with `copy: true`) so symbols glide from source equations or 3D labels into new targets.

```rust
--8<-- "laika_viewer/crates/stage/src/actions_transfer.rs"
```

### Step 45 · `crates/stage/src/flat.rs`

Builds 2D `Content::Drawing` shapes (`Stage::flat_draws`) with `32`-vertex open-ring nodes, `24.0 × 14.4 px` arrowheads, and `trim_arrow_endpoints`.

```rust
--8<-- "laika_viewer/crates/stage/src/flat.rs"
```

### Step 46 · `crates/stage/src/draw.rs`

Materializes pixel-space primitives in `prims_of`, builds `28`-vertex rectangle perimeters, captures vanish `snapshot`s, and traces `box_draws`.

```rust
--8<-- "laika_viewer/crates/stage/src/draw.rs"
```

### Step 47 · `crates/stage/src/run_overlays.rs`

Evaluates active `Fx::Vanish` and `Fx::Morph` primitive transitions at timestamp `now` inside `append_morph_overlays`.

```rust
--8<-- "laika_viewer/crates/stage/src/run_overlays.rs"
```

### Step 48 · `crates/stage/src/run_frame.rs`

Evaluates `{=expr}` formulas, places 3D labels, populates `objects3`, records `self.spatial`, and emits 2D draws and morph overlays in `Stage::frame`.

```rust
--8<-- "laika_viewer/crates/stage/src/run_frame.rs"
```

### Step 49 · `crates/stage/src/run_step.rs`

Schedules sequential and `with: true` parallel step actions with verb-specific default millisecond durations in `Stage::begin`, `finish`, and `tick`.

```rust
--8<-- "laika_viewer/crates/stage/src/run_step.rs"
```

### Step 50 · `crates/stage/src/run_nav.rs`

Handles deck navigation (`Stage::new`, `reset`, `next`, `prev`, `slide`, `chapter_go`, `rebuild`, `open_at`, and camera-preserving `set_theme`).

```rust
--8<-- "laika_viewer/crates/stage/src/run_nav.rs"
```

### Step 51 · `crates/stage/src/check.rs`

Computes glyph-ink bounding boxes (`Stage::bounds`, `bbox`, `item_boxes`) and detects `> 1 px` block or label overlaps in `Stage::overlaps`.

```rust
--8<-- "laika_viewer/crates/stage/src/check.rs"
```

### Step 52 · `crates/stage/src/run.rs`

Re-exports `Stage`, `Draw`, `DPrim`, `W`, and `H` behind the public `run` subsystem facade.

```rust
--8<-- "laika_viewer/crates/stage/src/run.rs"
```

### Step 53 · `crates/stage/src/paint_atlas.rs`

Shelf-packs unhinted `swash` masks (`slot`), `dilate_alpha` Euclidean halos (`halo_slot`), PNG `Picture`s, and institutional marks into a `2048 × 2048` `Atlas`.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_atlas.rs"
```

### Step 54 · `crates/stage/src/paint_frame.rs`

Maps `1600 × 900` slide coordinates onto landscape letterboxed rects or portrait stacked sub-frames (`side`, `rect_3d`, `rect_2d`) in `Frame`.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_frame.rs"
```

### Step 55 · `crates/stage/src/paint_prims.rs`

Batches quantized glyph and `4.5 px` `LABEL_HALO` quads into `egui::Mesh` draws (`Out`), flushing before matrix cells, images, or strokes.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_prims.rs"
```

### Step 56 · `crates/stage/src/paint_logos.rs`

Paints bottom-right `logos`, 3D open-ring nodes and `24.0 × 14.4 px` arrowheads (`paint_spatial_markers`), and external 3D CAD TeX overlays (`paint_expr_at`).

```rust
--8<-- "laika_viewer/crates/stage/src/paint_logos.rs"
```

### Step 57 · `crates/stage/src/paint_slide.rs`

Composites the 2D ground, divider, 4-layer `rect_3d` spatial pass, right-pane equations and matrices, `say` narration, and progress bar in `paint_draws` and `paint_with_options`.

```rust
--8<-- "laika_viewer/crates/stage/src/paint_slide.rs"
```

### Step 58 · `crates/stage/src/paint.rs`

Re-exports `Atlas`, `Frame`, `Picture`, `dilate_alpha`, `picture`, `c32`, `paint`, `paint_draws`, `paint_with_options`, and `paint_expr_at` from `paint`.

```rust
--8<-- "laika_viewer/crates/stage/src/paint.rs"
```

### Step 59 · `crates/stage/src/spatial_geom.rs`

Provides background-composited `over` colours, arc-length `trim_polyline` reveals, and zoom-adaptive `push_dashed_segment` (`7 px` dash, `5 px` gap).

```rust
--8<-- "laika_viewer/crates/stage/src/spatial_geom.rs"
```

### Step 60 · `crates/stage/src/spatial.rs`

Synchronizes `Stage`'s orthographic camera into `Lens` (`sync_camera`) and updates millimetre `laika_rs` `Point`, pullback `Line`, and `Polyline` entities in `Scene3::sync_objects`.

```rust
--8<-- "laika_viewer/crates/stage/src/spatial.rs"
```

### Step 61 · `crates/stage/src/presentation.rs`

Unites `Fonts`, `Stage`, `Atlas`, and `Frame` in `Presentation`, loading local or prefetched YAML decks, handling `Space`/arrow/`1..9`/`R`/`T` keys, and exposing `paint_prepared`.

```rust
--8<-- "laika_viewer/crates/stage/src/presentation.rs"
```

### Step 62 · `crates/stage/src/tests.rs`

Tests OpenType `MATH` fraction-axis centring, `{{part}}` keys, `{=expr}` formatting, `Light`/`Dark` palettes, matrix contrast, `dilate_alpha`, and `Presentation::paint`.

```rust
--8<-- "laika_viewer/crates/stage/src/tests.rs"
```

### Step 63 · `crates/stage/src/deck_tests.rs`

Verifies zero `stage.errors` across all `14` `examples/stage/` decks and steps the `11` mechanics decks at `16 ms` intervals for overlap and TNA cable-clearance checks.

```rust
--8<-- "laika_viewer/crates/stage/src/deck_tests.rs"
```

## Run and observe

Lint all `63` files, run the unit and `14`-deck corpus tests, and check `wasm32` compilation:

```sh
cargo clippy -p laika-viewer-stage --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-stage -- --nocapture
cargo xtest -p laika-viewer-stage -- five_nodes_rest_at_the_weighted_average --nocapture
cargo xtest -p laika-viewer-stage -- decks_rest_cleanly_at_every_step --nocapture
cargo check -p laika-viewer-stage --target wasm32-unknown-unknown
```

## Predict and try

Solve the 5-node cable net in `five_nodes_rest_at_the_weighted_average` (`crates/stage/src/net.rs:166:189`) from `(C_N^T Q C_N) x_N = p_N - (C_N^T Q C_F) x_F`:

- **Setup:** Free node `P_0` connects via four `q = 1 kN/m` cables to anchors `x_1 = [0, 0, 0]`, `x_2 = [5, 0, 3]`, `x_3 = [0, 7, 3]`, `x_4 = [7, 5, 0] m` under load `p_0 = [0, 0, -5] kN`.
- **Equilibrium and tension:** `D_N = [4]` and `b = [0, 0, -5] + [12, 12, 6] = [12, 12, 1]`, giving `x_0 = [3.0, 3.0, 0.25] m` and cable tension `f_a = sqrt(3² + 3² + 0.25²) = 17/4 = 4.25 kN`.

```sh
cargo xtest -p laika-viewer-stage -- five_nodes_rest_at_the_weighted_average --nocapture
cargo xtest -p laika-viewer-stage -- a_grid_has_the_cables_of_its_rows_and_columns --nocapture
```

## Question and answer

**How does 3-pass `match_prims` keep OpenType `MATH` symbols sharp at every intermediate morph timestamp?**

??? tip "Answer"
    `tex_mbox.rs` and `tex_box.rs` emit each glyph and rule as a vector-positioned `Prim` with `(font, gid)` identity and `{{part}}` tags, so `match_prims` interpolates `(x, y, size, color)` across `=` and `paint_prims.rs` samples unhinted `swash` masks at the exact interpolated glyph height.

## Validation

Run `cargo clippy -p laika-viewer-stage --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika-viewer-stage`, and `cargo check -p laika-viewer-stage --target wasm32-unknown-unknown`.
