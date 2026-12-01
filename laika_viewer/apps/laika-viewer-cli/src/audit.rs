//! Static architecture & tutorial-retypeability audit enforcing:
//! 1. Every production file in `laika_viewer` is `<= 280` lines (`MAX_FILE_LINES`).
//! 2. 100% single-owner `--8<--` parity across Tutorials 1..13 and `1 Step = 1 File`.
//! 3. Strict `L0..L6` crate dependency DAG (`AGENTS.md`: zero `egui`/`winit` below `L6`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Tight human-retypeability budget across every workspace `.rs`, `.wgsl`, `.toml`, and `.html` file.
pub const MAX_FILE_LINES: usize = 280;

pub const TUTORIAL_FILES: &[&str] = &[
    "docs/journey/tutorial-one-model.md",
    "docs/journey/tutorial-two-geometry.md",
    "docs/journey/tutorial-three-mesh.md",
    "docs/journey/tutorial-four-render.md",
    "docs/journey/tutorial-five-picking.md",
    "docs/journey/tutorial-six-document.md",
    "docs/journey/tutorial-seven-formats.md",
    "docs/journey/tutorial-eight-commands.md",
    "docs/journey/tutorial-nine-ui.md",
    "docs/journey/tutorial-ten-mcp.md",
    "docs/journey/tutorial-eleven-cli.md",
    "docs/journey/tutorial-thirteen-stage.md",
    "docs/journey/tutorial-twelve-web.md",
];

/// Fast static audit verifying `<= 280`-line caps, 100% `--8<--` ownership, and `1 Step = 1 File`.
pub fn audit_retypeability_and_snippets(viewer_root: &Path) -> Result<(), String> {
    let mut expected: BTreeSet<String> = [
        ".cargo/config.toml",
        "AGENTS.md",
        "ATTRIBUTION.md",
        "Cargo.toml",
        "Trunk.toml",
        "index.html",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();

    for top in ["src", "crates", "apps"] {
        collect_workspace_files(&viewer_root.join(top), viewer_root, &mut expected)?;
    }

    for rel in &expected {
        let line_count = std::fs::read_to_string(viewer_root.join(rel))
            .map_err(|e| format!("cannot read {rel}: {e}"))?
            .lines()
            .count();
        if line_count > MAX_FILE_LINES {
            return Err(format!(
                "{rel} is {line_count} lines (exceeds {MAX_FILE_LINES}-line cap)"
            ));
        }
    }

    let mut full_owners: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for &tut_rel in TUTORIAL_FILES {
        let text = std::fs::read_to_string(viewer_root.join(tut_rel))
            .map_err(|e| format!("cannot read {tut_rel}: {e}"))?;
        let (mut step_count, mut full_in_build, mut in_build) = (0_usize, 0_usize, false);

        for line in text.lines() {
            if let Some(h2) = line.strip_prefix("## ") {
                in_build = h2.trim() == "Build";
            }
            if in_build && line.starts_with("### Step ") {
                step_count += 1;
            }
            if let Some(rest) = line.trim().strip_prefix("--8<-- \"")
                && let Some(spec) = rest.strip_suffix('"')
            {
                let inner = spec.strip_prefix("laika_viewer/").ok_or_else(|| {
                    format!("{tut_rel}: snippet `{spec}` must start with laika_viewer/")
                })?;
                let mut parts = inner.split(':');
                let file_rel = parts.next().unwrap_or("");
                let total = std::fs::read_to_string(viewer_root.join(file_rel))
                    .map_err(|_| format!("{tut_rel}: missing snippet target `{file_rel}`"))?
                    .lines()
                    .count();
                if let (Some(s), Some(e)) = (parts.next(), parts.next()) {
                    let start: usize = s
                        .parse()
                        .map_err(|_| format!("{tut_rel}: bad start `{s}`"))?;
                    let end: usize = e.parse().map_err(|_| format!("{tut_rel}: bad end `{e}`"))?;
                    if start == 0 || start > end || end > total {
                        return Err(format!("{tut_rel}: out-of-range `{spec}` ({total} lines)"));
                    }
                } else {
                    full_owners
                        .entry(file_rel.to_owned())
                        .or_default()
                        .push(tut_rel.to_owned());
                    if in_build {
                        full_in_build += 1;
                    }
                }
            }
        }
        if step_count != full_in_build {
            return Err(format!(
                "{tut_rel}: {step_count} `### Step` headings != {full_in_build} full-file Build snippets"
            ));
        }
    }

    for rel in &expected {
        match full_owners.get(rel).map(Vec::as_slice) {
            None => {
                return Err(format!(
                    "production file `{rel}` missing from Tutorials 1..13"
                ));
            }
            Some([_]) => {}
            Some(many) => return Err(format!("file `{rel}` duplicated in {many:?}")),
        }
    }
    Ok(())
}

fn collect_workspace_files(
    dir: &Path,
    root: &Path,
    out: &mut BTreeSet<String>,
) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let p = entry.path();
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            collect_workspace_files(&p, root, out)?;
        } else if let Some(ext) = p.extension().and_then(|s| s.to_str())
            && matches!(ext, "rs" | "wgsl" | "toml" | "html")
        {
            let rel = p
                .strip_prefix(root)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            out.insert(rel);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lower_crates_never_depend_on_higher_layers_or_ui_toolkits() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let rules: &[(&str, &[&str])] = &[
            (
                "crates/model/Cargo.toml",
                &[
                    "laika_rs",
                    "wgpu",
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-",
                ],
            ),
            (
                "crates/geometry/Cargo.toml",
                &[
                    "wgpu",
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-mesh",
                    "laika-viewer-render",
                    "laika-viewer-doc",
                    "laika-viewer-io",
                    "laika-viewer-engine",
                    "laika-viewer-ui",
                ],
            ),
            (
                "crates/mesh/Cargo.toml",
                &[
                    "wgpu",
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-geometry",
                    "laika-viewer-render",
                    "laika-viewer-doc",
                ],
            ),
            (
                "crates/render/Cargo.toml",
                &[
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-doc",
                    "laika-viewer-io",
                    "laika-viewer-engine",
                    "laika-viewer-ui",
                ],
            ),
            (
                "crates/doc/Cargo.toml",
                &[
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-io",
                    "laika-viewer-engine",
                    "laika-viewer-ui",
                ],
            ),
            (
                "crates/io/Cargo.toml",
                &[
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-engine",
                    "laika-viewer-ui",
                ],
            ),
            (
                "crates/engine/Cargo.toml",
                &[
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-ui",
                    "laika-viewer-mcp",
                ],
            ),
        ];
        for (manifest_rel, forbidden) in rules {
            let content = std::fs::read_to_string(root.join(manifest_rel)).unwrap();
            let after_deps = content.split("[dependencies]").nth(1).unwrap_or("");
            let deps_section = after_deps
                .split("[dev-dependencies]")
                .next()
                .unwrap_or(after_deps);
            for bad in *forbidden {
                assert!(
                    !deps_section.contains(bad),
                    "{manifest_rel} violates AGENTS.md layer boundary by referencing `{bad}`"
                );
            }
        }
    }

    #[test]
    fn retypeability_and_snippet_coverage_gates_pass() {
        let viewer_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        if viewer_root
            .join("docs/journey/tutorial-one-model.md")
            .exists()
        {
            audit_retypeability_and_snippets(&viewer_root).unwrap();
        }
    }
}
