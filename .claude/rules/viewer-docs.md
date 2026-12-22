---
paths:
  - "laika_viewer/docs/**"
  - "laika_viewer/src/**"
  - "laika_viewer/crates/**"
  - "laika_viewer/apps/**"
---

# Viewer tutorials

## Destination and ownership

- Teach one cumulative program (`Stage 01` → `Stage 13`) from Rust and `wgpu` fundamentals to the maintained viewer's `L0..L6` production workspace (`crates/*`, `apps/*`, `src/*`).
- A lesson owns a subject, not a commit or a fix. Introduce the subject in its final form where its dependencies permit it.
- Use the fewest coherent subject checkpoints. Small typing instructions belong inside the subject; do not turn each edit into a lesson.
- Every production `.rs`, `.wgsl`, `.toml`, and `.html` file (`<= 280` lines) has a single full-file `--8<-- "laika_viewer/..."` owner across Tutorials 1..13 (`1 Step = 1 File` inside `## Build`).
- Keep completed code in place. A later lesson adds modules and their declared registrations; it does not replace an earlier lesson's implementation.
- Fix a subject in its owning lesson. Do not make learners perform a correction as a new step.
- Apply these rules to existing lessons as well as new content. Consolidate repeated implementations, repair sequences and redundant checkpoints into their subject owner. Archive superseded material in `docs/archived/` while preserving links and required fixtures.
- Count executable subject checkpoints when reporting the course size. Retain a separate checkpoint only when it introduces a distinct coherent subject with a visible result.
- Design a small registry, pass list or command list before teaching an integration that would otherwise reopen completed files. Do not add a parallel demonstration runtime and call it the final viewer.
- Preserve the maintained viewer's behavior. Preserve other agents' edits and serialize shared Git work under the workspace coordination rules.

## Lesson format

Use this order; omit an empty section instead of filling it with boilerplate:

1. Goal: one sentence naming the visible result and subject.
2. Prerequisites: the earlier subjects and exact files this lesson owns.
3. Build: short instructions (`1 Step = 1 File`) with `--8<-- "laika_viewer/..."` includes from the runnable source.
4. Run and observe: the exact checkpoint command and its own visible result.
5. Predict and try: one focused experiment with a prediction before execution.
6. Question and answer: one check of the central concept.
7. Validation: actual checks and material limitations, separate from the expected result.

- Describe the program as it should be now. Do not narrate previous drafts, attempted fixes, commits or agent work inside a lesson.
- Explain historical context only when it establishes a present constraint, such as passing WGSL vectors field-by-field to avoid mobile driver struct-packing bugs.
- Keep build instructions to one plain sentence, normally under 25 words. Explain Rust and rendering concepts once at their first use, preferably in a concise source comment.
- Write listings for a reader new to Rust: one step per statement, a named `let` for each intermediate value, and `if`/`match`/`for` instead of chained `Option`/`Result`/iterator closures. One short closure in a call (`.map(|p| p.x)`, `.map_err(|e| e.to_string())`) is fine; two or more chained or nested ones, `.map(|_| ())`, and `.then_some(..).ok_or_else(..)` are not. Keep a dense form only where a hot loop measurably needs it, and say so in a comment.
- Do not repeat an identifier in a comment. Explain the mechanism or reason the learner cannot infer from the name.
- Avoid a shared generic "what you see" sentence across checkpoints. A source-only preparation belongs inside its visible subject lesson.
- Runnable Rust, WGSL, TOML, HTML and deck listings come from `--8<--` source includes, never separately typed copies in Markdown.
- Include kernel code from the live kernel rather than copying it into a lesson. Keep font and asset licenses in `laika_viewer/ATTRIBUTION.md`.
- Use plain Markdown supported by the Vue site (`laika_tests`). No MkDocs-only admonitions, tabs or attribute syntax.
- Draw tutorial diagrams in Laika Viewer (a Stage deck or headless scene) and keep the deck source beside the captured image. No Mermaid.

## Course tooling and evidence

- `docs/journey/tutorial-one-model.md` through `tutorial-twelve-web.md` (`mkdocs.yml` `Tutorials:`) define the 13 cumulative stages verified by `laika-viewer-cli verify-stages` (and `course_audit_architecture` / `course_verify_stages` in `laika_mcp`).
- The numbered pages in `docs/archived/` and `docs/typing/` are historical reference inputs; preserve them in `docs/archived/` with stable links.
- Every accepted stage (`01-model` .. `13-web-stage-complete`) must pass `clippy -D warnings`, `cargo test`, and `wasm32-unknown-unknown` check, plus standalone `trunk build` in Stage 13. Verify browser behavior in a WebGPU browser; native tests alone cannot establish it.
- Validate source includes and links with the strict Vue build in `laika_tests`. Run builds, Cargo checks/tests, and browser captures through the workspace resource guards (`bash/workspace_storage.py`).
- Use one shared `CARGO_TARGET_DIR` build cache; never retain per-checkpoint target copies.
- Record unfinished coverage as unfinished. Do not weaken a check or rewrite evidence to obtain a passing result.

## Reports, changelogs and agent instructions

- Describe the resulting state, not a chronological account of reaching it.
- A normal changelog entry is one to three bullets, at most 100 words total: resulting behavior; relevant validation; material remaining limitation when present.
- Name concrete files or subjects when useful. Omit routine commands, repeated progress claims, abandoned approaches and "before we did X, then fixed Y" narratives.
- Instructions state the current rule once. Update the rule in place; do not append successive corrections that leave contradictory policies.
- Completion reports state what is actually accepted, what remains and why. A successful site build is not proof of tutorial completeness.

See `laika_viewer/ARCHITECTURE.md`, `laika_viewer/AGENTS.md`, and `laika_viewer/docs/maintaining.md` for architecture and verification commands.
