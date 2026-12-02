---
name: ci
description: Triage recent GitHub Actions failures (Laika mini tests, viewer-check, viewer-pages) with gh run list / gh run view and report them as a Platform | Workflow/Target | Crate/Class | Test | Error table. Use when asked why CI is red, after a push, or when a workflow failed.
---

Triage recent CI failures for this repository and its submodules.

1. Run `gh run list --limit 8` — inspect recent workflow runs (`Laika mini tests`, `viewer-check`, `viewer-pages`, submodule checks) and their status.
2. For each failed run, run `gh run view <id> --log-failed` to fetch the failed job logs.
3. Parse each failure and identify:
   - Workflow & target (`Python` / `Rust` / `C++` kernel, `laika_viewer` native `xtest`, `laika_viewer` `wasm32`, `verify-stages`, or `laika_mcp`)
   - Crate or test class (e.g. `mesh`, `nurbscurve`, `laika-viewer-engine`, `laika-viewer-stage`)
   - Exact test name or compiler/clippy lint
   - Concise error message (one line, no stack-trace noise)
   - CI platform (`ubuntu` / `macos` / `windows`)
4. Cross-check against invariants in `CLAUDE.md` and `laika_viewer/AGENTS.md` (e.g. `CLASS_NAMES` / `MINITEST_SOURCES` / `get_all_tests()` registration, `<= 280`-line file cap, `--8<--` single ownership, or `deny(unwrap_used)`).
5. Report all failures in a compact table: `Platform | Target | Crate/Class | Test | Error`.

If no failures are found, confirm all triggered workflows are green.
