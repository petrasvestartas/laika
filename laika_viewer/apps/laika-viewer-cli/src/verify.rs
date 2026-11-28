//! `verify-stages`: enforces (1) the `<= 420`-line human retypeability budget across every
//! source file, (2) 100% single-owner `--8<--` tutorial coverage and line-range validity, and
//! (3) isolated empty-folder compilation + `clippy -D warnings` + `cargo test` + `wasm32`
//! checks across all 12 cumulative stages (`01-model` .. `12-web-complete`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Maximum lines permitted in any typed production file so every step stays human-retypeable.
pub const MAX_FILE_LINES: usize = 420;

type StageRow = (u8, &'static str, &'static [&'static str]);

const ALL_CRATE_DIRS: &[&str] = &[
    "crates/model",
    "crates/geometry",
    "crates/mesh",
    "crates/render",
    "crates/doc",
    "crates/io",
    "crates/engine",
    "crates/ui-egui",
    "crates/mcp",
    "apps/laika-viewer",
    "apps/laika-viewer-cli",
];

const STAGES: &[StageRow] = &[
    (1, "01-model", &["model"]),
    (2, "02-geometry", &["model", "geometry"]),
    (3, "03-mesh", &["model", "geometry", "mesh"]),
    (
        4,
        "04-render-passes",
        &["model", "geometry", "mesh", "render"],
    ),
    (
        5,
        "05-render-picking",
        &["model", "geometry", "mesh", "render"],
    ),
    (6, "06-document", &["doc"]),
    (7, "07-formats", &["io"]),
    (8, "08-commands", &["engine"]),
    (9, "09-ui-egui", &["ui-egui"]),
    (10, "10-mcp", &["ui-egui", "mcp"]),
    (11, "11-desktop-and-cli", &["ui-egui", "mcp"]),
    (12, "12-web-complete", &[]),
];

const TUTORIAL_FILES: &[&str] = &[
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
    "docs/journey/tutorial-twelve-web.md",
];

pub fn verify_all_twelve_stages() -> Result<(), String> {
    let viewer_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    audit_retypeability_and_snippets(&viewer_root)?;

    let laika_rs_path = viewer_root
        .join("../laika_rs")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let shared_target = viewer_root.join("target");
    let scratch_root = shared_target.join("stage-verify");

    for &spec in STAGES {
        let stage_dir = scratch_root.join(spec.1);
        let _ = std::fs::remove_dir_all(&stage_dir);
        std::fs::create_dir_all(stage_dir.join("src")).map_err(|e| e.to_string())?;
        materialize_stage(&viewer_root, &laika_rs_path, &stage_dir, spec)?;

        println!("=== Verifying Stage {:02} ({}) ===", spec.0, spec.1);
        run_cargo(
            &stage_dir,
            &shared_target,
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--target",
                "x86_64-unknown-linux-gnu",
                "--",
                "-D",
                "warnings",
            ],
        )?;
        run_cargo(
            &stage_dir,
            &shared_target,
            &[
                "test",
                "--workspace",
                "--target",
                "x86_64-unknown-linux-gnu",
            ],
        )?;
        run_cargo(
            &stage_dir,
            &shared_target,
            &["check", "--workspace", "--target", "wasm32-unknown-unknown"],
        )?;
        let _ = std::fs::remove_dir_all(&stage_dir);
    }
    println!(
        "All 12/12 tutorial stages passed <=420-line retypeability, 100% --8<-- ownership, clippy -D warnings, tests, and wasm32!"
    );
    Ok(())
}

/// Fast static audit verifying file-length caps, 100% `--8<--` ownership, and `1 Step = 1 File`.
pub fn audit_retypeability_and_snippets(viewer_root: &Path) -> Result<(), String> {
    let mut expected: BTreeSet<String> = [
        ".cargo/config.toml",
        "AGENTS.md",
        "ATTRIBUTION.md",
        "Cargo.toml",
        "Trunk.toml",
        "index.html",
        "src/lib.rs",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();

    for top in ["crates", "apps"] {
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
                    "production file `{rel}` is missing from Tutorials 1..12"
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
            && matches!(ext, "rs" | "wgsl" | "toml")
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

fn stage_dirs_for(num: u8) -> &'static [&'static str] {
    match num {
        1..=3 => &ALL_CRATE_DIRS[..num as usize],
        4 | 5 => &ALL_CRATE_DIRS[..4],
        6..=10 => &ALL_CRATE_DIRS[..(num as usize - 1)],
        _ => ALL_CRATE_DIRS,
    }
}

fn materialize_stage(
    viewer_root: &Path,
    laika_rs_path: &Path,
    stage_dir: &Path,
    (num, _id, short_deps): StageRow,
) -> Result<(), String> {
    std::fs::copy(viewer_root.join("Cargo.lock"), stage_dir.join("Cargo.lock"))
        .map_err(|e| e.to_string())?;
    let dirs = stage_dirs_for(num);
    for &rel in dirs {
        if num == 4 && rel == "crates/render" {
            let r_dir = stage_dir.join("crates/render/src");
            std::fs::create_dir_all(r_dir.join("shaders")).map_err(|e| e.to_string())?;
            std::fs::copy(
                viewer_root.join("crates/render/Cargo.toml"),
                stage_dir.join("crates/render/Cargo.toml"),
            )
            .map_err(|e| e.to_string())?;
            for f in ["device.rs", "pipelines.rs", "shaders.rs", "scene_gpu.rs"] {
                std::fs::copy(viewer_root.join("crates/render/src").join(f), r_dir.join(f))
                    .map_err(|e| e.to_string())?;
            }
            for f in [
                "mesh.wgsl",
                "ribbon.wgsl",
                "point.wgsl",
                "grid.wgsl",
                "gizmo.wgsl",
            ] {
                std::fs::copy(
                    viewer_root.join("crates/render/src/shaders").join(f),
                    r_dir.join("shaders").join(f),
                )
                .map_err(|e| e.to_string())?;
            }
            std::fs::write(
                r_dir.join("lib.rs"),
                "#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]\npub mod device;\npub mod pipelines;\npub mod scene_gpu;\npub mod shaders;\n",
            )
            .map_err(|e| e.to_string())?;
        } else {
            copy_tree(&viewer_root.join(rel), &stage_dir.join(rel))?;
        }
    }

    let base_toml = std::fs::read_to_string(viewer_root.join("Cargo.toml"))
        .map_err(|e| e.to_string())?
        .replace(
            "path = \"../laika_rs\"",
            &format!("path = \"{}\"", laika_rs_path.display()),
        );
    if num == 12 {
        std::fs::write(stage_dir.join("Cargo.toml"), base_toml).map_err(|e| e.to_string())?;
        std::fs::copy(viewer_root.join("src/lib.rs"), stage_dir.join("src/lib.rs"))
            .map_err(|e| e.to_string())?;
        return Ok(());
    }

    let members = dirs
        .iter()
        .map(|m| format!("    \"{m}\","))
        .collect::<Vec<_>>()
        .join("\n");
    let deps = short_deps
        .iter()
        .map(|s| format!("laika-viewer-{s}.workspace = true"))
        .collect::<Vec<_>>()
        .join("\n");
    let root_lib = short_deps
        .iter()
        .map(|s| {
            let alias = if *s == "ui-egui" { "ui" } else { s };
            let crate_ident = s.replace('-', "_");
            format!("pub use laika_viewer_{crate_ident} as {alias};\n")
        })
        .collect::<String>();
    let ws_body = base_toml
        .split("[workspace.package]")
        .nth(1)
        .and_then(|s| s.split("[package]").next())
        .ok_or("malformed root Cargo.toml")?;
    let manifest = format!(
        "[workspace]\nresolver = \"3\"\nmembers = [\n    \".\",\n{members}\n]\ndefault-members = [\".\"]\n\n[workspace.package]{ws_body}[package]\nname = \"laika_viewer\"\nversion.workspace = true\nedition.workspace = true\nlicense.workspace = true\nrepository.workspace = true\n\n[lints]\nworkspace = true\n\n[lib]\ncrate-type = [\"cdylib\", \"rlib\"]\n\n[dependencies]\ngetrandom.workspace = true\n{deps}\n"
    );
    std::fs::write(stage_dir.join("Cargo.toml"), manifest).map_err(|e| e.to_string())?;
    std::fs::write(
        stage_dir.join("src/lib.rs"),
        format!("#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]\n{root_lib}"),
    )
    .map_err(|e| e.to_string())
}

fn copy_tree(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let to: PathBuf = dst.join(entry.file_name());
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            copy_tree(&entry.path(), &to)?;
        } else {
            std::fs::copy(entry.path(), to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn run_cargo(cwd: &Path, shared_target: &Path, args: &[&str]) -> Result<(), String> {
    let status = Command::new("cargo")
        .current_dir(cwd)
        .env("CARGO_TARGET_DIR", shared_target)
        .args(args)
        .status()
        .map_err(|e| format!("failed to spawn cargo: {e}"))?;
    if !status.success() {
        return Err(format!("cargo {:?} failed in {}", args, cwd.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
