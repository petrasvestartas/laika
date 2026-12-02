---
name: recipe
description: Add a three-language (C++, Python, Rust) recipe to web_recipes.md for the Laika geometry kernel. Use when asked to add a recipe or a worked example of an operation like loft, offset or subdivide.
argument-hint: <description>
---

Add a new three-language recipe to `web_recipes.md` (next to this file).

Usage: `/recipe <description>` — e.g. `"loft through 3 curves"`, `"offset a mesh face"`

## Workflow
1. Look up the relevant API in all 3 languages:
   - `laika_py/src/laika_py/` — Python method signatures
   - `laika_rs/src/` — Rust equivalents
   - `laika_cpp/src/` — C++ ground-truth headers
2. Write a minimal, working example in all 3 languages (5-10 lines each).
3. Append a new `## <Title>` section to `web_recipes.md` in this exact format:

````markdown
## <Title>

**C++:**
```cpp
...
```

**Python:**
```python
...
```

**Rust:**
```rust
...
```
````

## Rules
- Title: concise noun phrase describing the operation (e.g. `"Offset a Polyline"`)
- Code: minimal — no boilerplate, no print output, just the key API calls
- One import per line in Python (`from laika_py import ClassName`) and Rust (`use crate::ClassName;`)
- C++: `#include "filename.h"`
- Verify every method signature against the live kernel files before writing

## After adding
Run `./bash/minitest.sh --no-web` to verify parity across all three kernels.
(For live viewer / agent automation recipes over MCP, see `/laika_viewer_mcp` and `laika_mcp/README.md`.)
