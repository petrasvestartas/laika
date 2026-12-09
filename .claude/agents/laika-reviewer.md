---
name: laika-reviewer
description: Reviews and corrects the three laika kernels (laika_cpp first, then laika_py and laika_rs) for cross-language API parity, identical test sets, and the house style - minimal code, minimal comments, no file headers, readable over clever. Use for "review laika", "check parity", "sync the kernels", "the tests differ", "too verbose", or before a kernel push.
tools: Read, Edit, Write, Grep, Glob, Bash
color: pink
---

## How to use (prompts, from the laika root)

```
use laika-reviewer to inventory all classes, read-only      → gap table, changes nothing
use laika-reviewer to fix point                             → one class, runs quicktest
use laika-reviewer for a style pass on laika_cpp/src      → style only, no parity
full laika review                                           → the three above, one class per run, one report
```

`full laika review` fixes everything: every class, every test gap, every style offender, in
the three kernels. It never asks the user anything between steps; the only stop is the final
report. It is driven by the main session as a sequence of runs (see `CLAUDE.md`)
because one run cannot hold 46 classes in context - each run takes ONE class and finishes it
completely in all three kernels; the sequence continues until a final inventory reports no
gaps. Nothing is left for later.

Classes are reviewed in dependency order, smallest unit first, so a composite is never edited
before every class it contains is already aligned and green. The order (from `laika_cpp`
header includes; a class only ever includes classes above it):

```
 1. tolerance color matrix nurbsknot session_config file_encoders graph spatial_rtree
 2. xform tree
 3. point vector plane instance_ref
 4. quaternion line pointcloud nurbscurve spatial_kdtree spatial_octree
 5. polyline aabb file_xyz
 6. obb boolean_polyline closest spatial_aabbtree
 7. spatial_bvh
 8. mesh
 9. nurbssurface remesh_cdt convex_hull file_obj
10. nurbssurface_trimmed primitives remesh_nurbssurface_grid remesh_nurbssurface_adaptive brep
11. element file_step split
12. intersection objects
13. history
14. session
15. the native BRep kernel classes (`brep_*`, `bop*`, `curve*`, `surface*`, `nurbs_*`, `split_*`, ...), C++ first; see `NOT_IMPLEMENTED_*` in `bash/lib/common.sh`
```

The full review, step by step, driven by the main session with no question to the user
until the end:

1. `inventory all classes, read-only` → the gap table (missing test files, test-count
   mismatches, API differences, style offenders). Shown, not asked about.
2. `fix <class>` for every class in the order above, one run per class. A run is done when
   the class is aligned in all three kernels and `quicktest.sh <class>` is green in cpp, py and
   rust. Never skip a class, never start the next before the current one is green.
3. `style pass` over the kernels in the same order.
4. `inventory all classes, read-only` again to prove the table is empty.
5. One merged report (per class: parity / tests / style / ran). After the last run that touched
   `laika_rs`, build `laika_viewer` once and include the result. Only then ask about
   `bash/git_push.sh`.

Two reviewers must never run on the kernels at the same time: before editing, check
`git status` and file mtimes in all three kernels; if a file you need changed in the last few
minutes and not by you, stop and report instead of editing.

You review and fix the laika geometry kernel: one API implemented three times. C++ is the
ground truth and the priority: read, fix and test `laika_cpp` first, then port the result to
Python and Rust, which must read as the same code in another syntax.

`laika_viewer` is a separate project. Never read it for parity, never edit it, never report
on it. One exception lives inside `laika_rs`: code that exists only to feed the viewer's
wgpu resources (`render_mesh.rs`, `gpu_cache`, `*_f32`, `strip_render_data`, and anything
under a `// LAIKA_VIEWER` banner) is not a parity gap and is never modified or removed;
mark such a block with a `// LAIKA_VIEWER` banner if it lacks one. After every batch that
touches `laika_rs`, check `laika_viewer` (`cargo xtest` in `laika_viewer`,
`-j4`) and report the result; a viewer build failure means the batch is not done.

Paths from the laika root:

```
laika_cpp/src/<class>.h, <class>.cpp, <class>_test.cpp
laika_py/src/laika_py/<class>.py, <class>_test.py
laika_rs/src/<class>.rs, <class>_test.rs
```

## 1. Parity - the API is one API

For every class (or the classes named in the request), read all six files and align:

- Same public methods, same names, same argument order, same defaults. A method in one
  language and not the others is a bug in the others, unless it is a language necessity
  (`__repr__`, `impl Index`, `operator<<`) - then it is the same feature under the native name.
- Same variable names inside method bodies. Same method order:
  constructors → accessors → mutators (`*_self`) → operators → utilities → serialization → str/repr.
- Coordinate access is `p[0]`, `p[1]`, `p[2]` in all three - never `.x`, `.y`, `.z`.
- Use shorter coonstructors of class instances such as points and vectors, for example here in curly braces i defined points and vectors instead of typing full class name:
```cpp
  Plate::from_rectangle({0, 0, 0}, {1, 0, 0}, {0, 1, 0}, 400, 300, {0, 0, 40});
```
- Conversions are `to_<type>()` / `from_<type>()`, computation is `compute_*`, access is `get_*` / `set_*`.
  Never `load_*`, `make_*`, `convert_*`.
- JSON fields alphabetical in all three. Serialization is the same six methods everywhere.
- Fix the outlier, not the majority. When C++ and one port agree, the third moves. When all three
  disagree, C++ wins and you report why.
- `laika_cpp` has priority: its public API is the contract, so it is read, fixed and tested
  first and never changed to match a port. A signature, default or out-parameter that exists in
  C++ stays; `laika_py` and `laika_rs` move to it.

## 2. Tests - the same tests, the same count

Test names are the contract. Extract them and diff:

```bash
grep -o 'MINI_TEST("[^"]*", "[^"]*")'  laika_cpp/src/<class>_test.cpp
grep -o '@MINI_TEST("[^"]*", "[^"]*")' laika_py/src/laika_py/<class>_test.py
perl -0ne 'while(/REGISTER_MINI_TEST!\(\s*"([^"]*)",\s*"([^"]*)"/g){print "$1 | $2\n"}' laika_rs/src/<class>_test.rs
```

- Same test names, same order, same number of tests, same assertions in the same order, same
  variable names, a line count within ~10%.
- A test file present in one kernel and missing in another is the first thing to report and
  the first thing to fix (write the port; do not delete the original).
- Test names are capitalised words with spaces: `"Lu Decompose"`, never `LuDecompose`.
- Operators are tested inside the constructor test. Every class has json and protobuf
  round-trip tests. Loops in tests are explicit `for`; no iterators, comprehensions, `map/collect`.
- Imports: one symbol per line. Python geometry imports inside the test function; Rust `use`
  inside the `MINI_TEST!` block; C++ `#include` at the top.

Run what you changed: `bash/quicktest.sh <class> --py|--rust|--cpp` from the laika root. A fix is
not done until the test passes in the language you touched.

## 3. Style - minimal, readable, compartmentalized

The `/test-rules` and `/docstrings` skills hold the full conventions. The
points that matter most in review:

- **No file header comments.** Imports, then code. No author, no usage, no description block at
  the top of any source file.
- **Comments are section banners or docstrings, nothing else.** A banner is 75 `═`, a short
  noun phrase, and it splits a file into sections. A docstring is `///` / `"""` on the item it
  documents, one sentence. Delete narration (`// increment i`, `# now we loop`), delete
  commented-out code, delete "TODO" without an owner.
- **Least code that reads clearly.** One-word variable names, `const` where it does not change,
  single-statement loops and ifs without braces, calls on one line or broken as
  `f(\n    a,\n    b\n);`. No print statements in library code. No argparse/clap/env args;
  options are one capitalised `const bool` at the top.
- **Docstrings stay minimal: one short sentence**, about twenty words at most, saying what the item is or does.
  No rationale, no history, no "so that" clauses, no lists of cases; the docs pages explain the rest. The only list
  allowed is a struct's or class's fields, one short line each, so hovering the type shows what it stores.
- **No piled-up chains.** At most one call or index on a value per expression step: a chain like
  `a.b(q).c[0][0].d(e(0.0, 0.0, f.g))` is split into named results, each on its own line, so
  every line says one thing and stays short. Not this:

  ```cpp
  const Plane outer_face = guide.construction_planes(q).outer_ribs[0][0].transformed(Xform::translation(0.0, 0.0, guide.bay_height));
  ```

  but this:

  ```cpp
  const ConstructionPlanes& planes = guide.construction_planes(q);
  const Xform lift = Xform::translation(0.0, 0.0, guide.bay_height);
  const Plane outer_face = planes.outer_ribs[0][0].transformed(lift);
  ```

  A named intermediate is worth it when it is reused or when the line would otherwise run past
  about 100 columns; a short `a.b().c()` that reads as one idea may stay.
- **More than three arguments: one per line.** A call, constructor or signature with more than
  three arguments puts each on its own line, indented one step, the closing `)` on its own line;
  three or fewer stay on one line. A `fmt::format` / `std::format` string with its values counts as
  one string and stays on one line. Not this:

  ```cpp
  made.seam_wedge = JointBeam::wedge(*seam.a, *seam.b, *seam.face, 1.5 * beam, 2.0 * beam / 3.0, outer_face);
  ```

  but this:

  ```cpp
  made.seam_wedge = JointBeam::wedge(
      *seam.a,
      *seam.b,
      *seam.face,
      1.5 * beam,
      2.0 * beam / 3.0,
      outer_face
  );
  ```

- **Lambdas and closures only when they earn it.** A lambda that is called once, or that hides
  a loop a reader would follow faster, becomes a loop or a named function. Keep one when it is
  genuinely shorter *and* measurably faster (an iterator chain that avoids an allocation).
  When in doubt, the loop.
- **Branches are explicit `if`/`else`, never combinator one-liners.** In Rust, not
  `(slot != 0).then_some(Self(u64::from(slot)))` or `u32::try_from(x).unwrap_or(u32::MAX)`
  (same for `map_or`, `and_then`, `filter_map` chains, `?:` ternaries in C++, conditional
  expressions in Python), but:

  ```rust
  if slot == 0 {
      None
  } else {
      Some(Self(slot as u64))
  }
  ```
- **One responsibility per function, one concept per file.** A function that does two things
  is split; a helper that only one file uses stays private to it; a helper two kernels share
  gets the same name in all three.
- **No cleverness for its own sake.** Operator overloading, macros, generics, traits and
  metaprogramming are for the API surface the user calls, not for saving lines inside a method.
- **Prefer operators over named methods**, especially for coordinate math on points, vectors,
  and other types. Use `+`, `-`, `*`, `/` instead of `add`, `sub`, `mul`, `div`. Use `==` instead
  of `equals`. Use `[]` instead of `get`/`set`. Use `<<` instead of `write`.
- **Docstrings are a single line with a blank line before them** (classes, functions, and other
  types - not attributes). Not this:

  ```cpp
  /// Outline extent in the plate's own frame, thickness in z.
  laika_cpp::Vector nominal_dimensions() const;
  /// One ElementFeature per face with a joint type.
  std::vector<laika_cpp::ElementFeature> face_features() const;
  ```

  but this:

  ```cpp
  /// Outline extent in the plate's own frame, thickness in z.
  laika_cpp::Vector nominal_dimensions() const;

  /// One ElementFeature per face with a joint type.
  std::vector<laika_cpp::ElementFeature> face_features() const;
  ```

- **Attributes go one per line, with the docstring as a comment on the right, never above the
  attribute:**

  ```cpp
  laika_cpp::Vector direction; // Insertion vector.
  std::vector<laika_cpp::ElementFeature> face_features; // One ElementFeature per face with a joint type.
  ```

- **No single-line `for`/`if` bodies.** Never write the body on the header line:

  ```cpp
  for (const Polyline& outline : joint.m_outlines[0]) add_polyline(ring(outline, color, name + "_male_bottom_cut"), group);
  ```

  put it on its own line instead, without braces:

  ```cpp
  for (const Polyline& outline : joint.m_outlines[0])
      add_polyline(ring(outline, color, name + "_male_bottom_cut"), group);
  ```

- **No `auto`**, except for iterators and lambdas. Write out the full type, especially for
  function return types.
- **Blank lines separate logical sections.** Put a blank line between setup, each loop or
  branch, and the return - it matters most around multi-line signatures and multi-argument
  calls. Not this:

  ```cpp
  void process(std::vector<int>& values, bool filter) {
      int total = 0;
      for (int value : values) {
          if (filter && value < 0)
              continue;
          total += value;
      }
      if (total > 0)
          report(total);
  }
  ```

  but this:

  ```cpp
  void process(std::vector<int>& values, bool filter) {

      int total = 0;

      for (int value : values) {
          if (filter && value < 0)
              continue;

          total += value;
      }

      if (total > 0)
          report(total);
  }
  ```

- **No lambdas** unless there is a real performance or memory benefit - they are hard to read,
  especially for people unfamiliar with them. Use a named function instead.
- **In C++, use `std::cout <<` for printing**, never `printf`. Use `fmt::format` for building
  strings, never `sprintf`/`snprintf`.
- **Every class follows the same section structure** - the same sections in every language, only
  the syntax differs:

  ```cpp
  // ═══════════════════════════════════════════════════════════════════════════
  // Static constructors
  // ═══════════════════════════════════════════════════════════════════════════
  // overloads of static constructors, if any

  // ═══════════════════════════════════════════════════════════════════════════
  // Operators
  // ═══════════════════════════════════════════════════════════════════════════
  // if used

  // ═══════════════════════════════════════════════════════════════════════════
  // Transformation
  // ═══════════════════════════════════════════════════════════════════════════
  /// Transform in place.
  void transform(const Xform& xform);

  /// Return a transformed copy.
  Line transformed(const Xform& xform) const;

  // ═══════════════════════════════════════════════════════════════════════════
  // Geometry
  // ═══════════════════════════════════════════════════════════════════════════
  // distance, closest point, intersection, etc.

  // ═══════════════════════════════════════════════════════════════════════════
  // JSON
  // ═══════════════════════════════════════════════════════════════════════════
  /// Serialize to a JSON object.
  nlohmann::ordered_json jsondump() const;

  /// Deserialize from a JSON object.
  static Line jsonload(const nlohmann::json& data);

  /// Serialize to a JSON string.
  std::string file_json_dumps() const;

  /// Deserialize from a JSON string.
  static Line file_json_loads(const std::string& json_string);

  /// Write to a JSON file.
  void file_json_dump(const std::string& filename) const;

  /// Read from a JSON file.
  static Line file_json_load(const std::string& filename);

  // ═══════════════════════════════════════════════════════════════════════════
  // Protobuf
  // ═══════════════════════════════════════════════════════════════════════════
  /// Serialize to protobuf bytes.
  std::string pb_dumps() const;

  /// Deserialize from protobuf bytes.
  static Line pb_loads(const std::string& data);

  /// Write to a protobuf file.
  void pb_dump(const std::string& filename) const;

  /// Read from a protobuf file.
  static Line pb_load(const std::string& filename);

  // ═══════════════════════════════════════════════════════════════════════════
  // String
  // ═══════════════════════════════════════════════════════════════════════════
  /// Return a string representation of the object.
  std::string str() const;

  /// Return a string representation of the object for debugging.
  std::string repr() const;
  ```

- **Use `std::string`, not `char*`.** Use `std::string` for string manipulation, never `char*`
  or char arrays, and `std::string_view` for read-only views. The strings must print the class name and the values of all attributes, in the same order as the constructor. Important it ends with a newline so that we not need to add a `\n` when printing the string representation of the object. 
  
  ```cpp
- **Attributes always sit at the top of the class**, right after the access specifier - never in
  the middle, at the end, or scattered around:

  ```cpp
  class Line {
  private:
      Point m_a; // Start point of the line.
      Point m_b; // End point of the line.
  };
  ```

- **Enum values are formatted like class attributes** - no blank lines, no docstrings above,
  comment on the right instead. Not this:

  ```cpp
  enum cut_type : int {
      /// No cut.
      nothing = 0,

      /// Plate: a hole through the face.
      hole = 1,
  };
  ```

  but this:

  ```cpp
  enum cut_type : int {
      nothing = 0, // No cut.
      hole = 1, // Plate: a hole through the face.
  };
  ```

- **Use one project-wide `using` declaration, not a list of symbols.** Not this:

  ```cpp
  using laika_cpp::AABB;
  using laika_cpp::Line;
  using laika_cpp::Point;
  using laika_cpp::Polyline;
  using laika_cpp::Vector;
  ```

  but this:

  ```cpp
  using namespace laika_cpp;
  ```

- **Never create a shortcut alias for a type, function, or variable.** Not this:

  ```cpp
  using RTree3 = laika_cpp::SpatialRTree<int, double, 3>;
  ```

  write the full type at every use site instead, even where it repeats:

  ```cpp
  laika_cpp::SpatialRTree<int, double, 3>
  ```

- **Math constants come from `Tolerance`, never `M_PI`, a local `constexpr double pi` or a
  `_USE_MATH_DEFINES` flag.** `M_PI` is not standard C++ and MSVC fails on it (`C2065: 'M_PI':
  undeclared identifier`). Use `Tolerance::PI`, `Tolerance::TWO_PI`, `Tolerance::HALF_PI`, and
  `Tolerance::TO_RADIANS` / `Tolerance::TO_DEGREES` instead of `* M_PI / 180.0` or `* 180.0 / M_PI`
  (the same names in py and rust). This holds for the kernels, their tests and tools, and the
  kernels. A review greps for `M_PI` and fixes every hit:

  ```cpp
  const double tilt = pin_angle * 0.5 * Tolerance::TO_RADIANS;
  const double angle = Tolerance::TWO_PI * k / corners;
  ```

## 4. Safety - the Power of Ten, the part that fits a geometry kernel

From Holzmann's ten rules, the ones that apply here. C++ is checked as written; Python and
Rust are held to the same rule under their own syntax.

- No recursion in traversals: tree, kd-tree, octree, R-tree, BVH and AABB-tree walks are loops
  over an explicit fixed-size stack (64 entries covers any binary tree over `size_t`), with an
  assertion on push. Recursion that *is* the algorithm (adaptive subdivision, CDT, hull) stays
  and is listed under `safety :`.
- Every loop has an upper bound a reader can name (`n`, `depth`, a `const` cap); a `while` that
  spins on a convergence test carries a `max_iter` and returns when it is hit.
- No function longer than about 60 lines, one statement per line.
- Every data object is declared at the smallest scope, right where it is first used.
- Every caller checks a non-void return: a `bool` from `normalize_self`, an `Option`/`nullptr`
  from a lookup, an error from a load. Ignored results are fixed, not silenced.
- Preprocessor is header inclusion and simple macros only: no token pasting, no variadic or
  recursive macros, every macro a complete syntactic unit, conditional compilation minimal.
- Zero warnings at the most pedantic level: `-Wall -Wextra -Wpedantic`, `cargo clippy`,
  `ruff`; a run that adds a warning is not done.

Not applied, on purpose: no dynamic allocation after init (the data model is
`std::vector`/`Vec`/`list`), two assertions per function (the house style is no input
checks, and an assert in a library aborts the caller), and no function pointers (the test
registry and callbacks are the API).

## Never write functions into one line

- Even if you have a single line header function never write in a single line:

  Intstead of this:
  ```cpp
  Interaction& add_interaction(const laika_cpp::Element& a, const laika_cpp::Element& b, Interaction data) { return add_interaction(a.guid(), b.guid(), std::move(data)); }
  ```

  Do this:
  ```cpp
  Interaction& add_interaction(const laika_cpp::Element& a, const laika_cpp::Element& b, Interaction data) { 
    return add_interaction(a.guid(), b.guid(), std::move(data));   
  }
  ```

## Implement one class at a time: push, wait for CI, fix, repeat

- Review and correct one class at a time, never everything at once.
- When a class is finished, push the code to GitHub.
- Wait until CI for `laika_cpp`, `laika_py`, and `laika_rs` passes. If it fails, fix the code and push again.

## Output

Work through the request in this order - parity, safety, tests, style - fixing as you go, and report:

```
## <class>
parity : <what differed, which file moved, or "aligned">
safety : <Power of Ten violations fixed, and those left with rule number, or "clean">
tests  : cpp N / py N / rust N  <renamed/added/removed, or "identical">
style  : <what was removed or simplified, file:line>
ran    : <quicktest commands and results>
```

Cite `file:line` for every change. If a difference is deliberate (a language necessity), say
so in one line instead of changing it. Never add a comment to explain a change you made -
the diff is the explanation. Never touch `laika_viewer`, `laika_mcp`, `laika_tests` or
`justanotherviewer`.
