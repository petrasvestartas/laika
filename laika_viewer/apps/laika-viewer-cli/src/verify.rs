//! `verify-stages`: materializes Tutorial Stages `1..=12` one-by-one into a clean
//! staging folder (sharing `CARGO_TARGET_DIR`) and compiles + lints + tests + `wasm32`-checks
//! every single stage to prove zero forward imports and 100% cumulative parity.

use std::path::{Path, PathBuf};
use std::process::Command;

struct StageSpec {
    num: u8,
    id: &'static str,
    members: &'static [&'static str],
    copy_dirs: &'static [&'static str],
    root_deps: &'static [&'static str],
    root_lib: &'static str,
    extra_render_pick: bool,
}

const STAGES: &[StageSpec] = &[
    StageSpec {
        num: 1,
        id: "01-model",
        members: &["crates/model"],
        copy_dirs: &["crates/model"],
        root_deps: &["laika-viewer-model"],
        root_lib: "pub use laika_viewer_model as model;\n",
        extra_render_pick: false,
    },
    StageSpec {
        num: 2,
        id: "02-geometry",
        members: &["crates/model", "crates/geometry"],
        copy_dirs: &["crates/model", "crates/geometry"],
        root_deps: &["laika-viewer-model", "laika-viewer-geometry"],
        root_lib: "pub use laika_viewer_model as model;\npub use laika_viewer_geometry as geometry;\n",
        extra_render_pick: false,
    },
    StageSpec {
        num: 3,
        id: "03-mesh",
        members: &["crates/model", "crates/geometry", "crates/mesh"],
        copy_dirs: &["crates/model", "crates/geometry", "crates/mesh"],
        root_deps: &[
            "laika-viewer-model",
            "laika-viewer-geometry",
            "laika-viewer-mesh",
        ],
        root_lib: "pub use laika_viewer_model as model;\npub use laika_viewer_geometry as geometry;\npub use laika_viewer_mesh as mesh;\n",
        extra_render_pick: false,
    },
    StageSpec {
        num: 4,
        id: "04-render-passes",
        members: &[
            "crates/model",
            "crates/geometry",
            "crates/mesh",
            "crates/render",
        ],
        copy_dirs: &["crates/model", "crates/geometry", "crates/mesh"],
        root_deps: &[
            "laika-viewer-model",
            "laika-viewer-geometry",
            "laika-viewer-mesh",
            "laika-viewer-render",
        ],
        root_lib: "pub use laika_viewer_model as model;\npub use laika_viewer_geometry as geometry;\npub use laika_viewer_mesh as mesh;\npub use laika_viewer_render as render;\n",
        extra_render_pick: false,
    },
    StageSpec {
        num: 5,
        id: "05-render-picking",
        members: &[
            "crates/model",
            "crates/geometry",
            "crates/mesh",
            "crates/render",
        ],
        copy_dirs: &[
            "crates/model",
            "crates/geometry",
            "crates/mesh",
            "crates/render",
        ],
        root_deps: &[
            "laika-viewer-model",
            "laika-viewer-geometry",
            "laika-viewer-mesh",
            "laika-viewer-render",
        ],
        root_lib: "pub use laika_viewer_model as model;\npub use laika_viewer_geometry as geometry;\npub use laika_viewer_mesh as mesh;\npub use laika_viewer_render as render;\n",
        extra_render_pick: true,
    },
    StageSpec {
        num: 6,
        id: "06-document",
        members: &[
            "crates/model",
            "crates/geometry",
            "crates/mesh",
            "crates/render",
            "crates/doc",
        ],
        copy_dirs: &[
            "crates/model",
            "crates/geometry",
            "crates/mesh",
            "crates/render",
            "crates/doc",
        ],
        root_deps: &[
            "laika-viewer-model",
            "laika-viewer-geometry",
            "laika-viewer-mesh",
            "laika-viewer-render",
            "laika-viewer-doc",
        ],
        root_lib: "pub use laika_viewer_doc as doc;\n",
        extra_render_pick: true,
    },
    StageSpec {
        num: 7,
        id: "07-formats",
        members: &[
            "crates/model",
            "crates/geometry",
            "crates/mesh",
            "crates/render",
            "crates/doc",
            "crates/io",
        ],
        copy_dirs: &[
            "crates/model",
            "crates/geometry",
            "crates/mesh",
            "crates/render",
            "crates/doc",
            "crates/io",
        ],
        root_deps: &["laika-viewer-io"],
        root_lib: "pub use laika_viewer_io as io;\n",
        extra_render_pick: true,
    },
    StageSpec {
        num: 8,
        id: "08-commands",
        members: &[
            "crates/model",
            "crates/geometry",
            "crates/mesh",
            "crates/render",
            "crates/doc",
            "crates/io",
            "crates/engine",
        ],
        copy_dirs: &[
            "crates/model",
            "crates/geometry",
            "crates/mesh",
            "crates/render",
            "crates/doc",
            "crates/io",
            "crates/engine",
        ],
        root_deps: &["laika-viewer-engine"],
        root_lib: "pub use laika_viewer_engine as engine;\n",
        extra_render_pick: true,
    },
    StageSpec {
        num: 9,
        id: "09-ui-egui",
        members: &[
            "crates/model",
            "crates/geometry",
            "crates/mesh",
            "crates/render",
            "crates/doc",
            "crates/io",
            "crates/engine",
            "crates/ui-egui",
        ],
        copy_dirs: &[
            "crates/model",
            "crates/geometry",
            "crates/mesh",
            "crates/render",
            "crates/doc",
            "crates/io",
            "crates/engine",
            "crates/ui-egui",
        ],
        root_deps: &["laika-viewer-ui-egui"],
        root_lib: "pub use laika_viewer_ui_egui as ui;\n",
        extra_render_pick: true,
    },
    StageSpec {
        num: 10,
        id: "10-mcp",
        members: &[
            "crates/model",
            "crates/geometry",
            "crates/mesh",
            "crates/render",
            "crates/doc",
            "crates/io",
            "crates/engine",
            "crates/ui-egui",
            "crates/mcp",
        ],
        copy_dirs: &[
            "crates/model",
            "crates/geometry",
            "crates/mesh",
            "crates/render",
            "crates/doc",
            "crates/io",
            "crates/engine",
            "crates/ui-egui",
            "crates/mcp",
        ],
        root_deps: &["laika-viewer-ui-egui", "laika-viewer-mcp"],
        root_lib: "pub use laika_viewer_ui_egui as ui;\npub use laika_viewer_mcp as mcp;\n",
        extra_render_pick: true,
    },
    StageSpec {
        num: 11,
        id: "11-desktop-and-cli",
        members: &[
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
        ],
        copy_dirs: &[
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
        ],
        root_deps: &["laika-viewer-ui-egui", "laika-viewer-mcp"],
        root_lib: "pub use laika_viewer_ui_egui as ui;\npub use laika_viewer_mcp as mcp;\n",
        extra_render_pick: true,
    },
    StageSpec {
        num: 12,
        id: "12-web-complete",
        members: &[
            ".",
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
        ],
        copy_dirs: &[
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
        ],
        root_deps: &[],
        root_lib: "",
        extra_render_pick: true,
    },
];

pub fn verify_all_twelve_stages() -> Result<(), String> {
    let viewer_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let laika_rs_path = viewer_root
        .join("../laika_rs")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let shared_target = viewer_root.join("target");
    let scratch_root = shared_target.join("stage-verify");

    for spec in STAGES {
        let stage_dir = scratch_root.join(spec.id);
        let _ = std::fs::remove_dir_all(&stage_dir);
        std::fs::create_dir_all(stage_dir.join("src")).map_err(|e| e.to_string())?;
        materialize_stage(&viewer_root, &laika_rs_path, &stage_dir, spec)?;

        println!("=== Verifying Stage {:02} ({}) ===", spec.num, spec.id);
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
        "All 12/12 tutorial stages compiled, passed clippy -D warnings, passed tests, and built for wasm32-unknown-unknown!"
    );
    Ok(())
}

fn materialize_stage(
    viewer_root: &Path,
    laika_rs_path: &Path,
    stage_dir: &Path,
    spec: &StageSpec,
) -> Result<(), String> {
    std::fs::copy(viewer_root.join("Cargo.lock"), stage_dir.join("Cargo.lock"))
        .map_err(|e| e.to_string())?;
    for rel in spec.copy_dirs {
        copy_tree(&viewer_root.join(rel), &stage_dir.join(rel))?;
    }
    if spec.num == 4 && !spec.extra_render_pick {
        // Stage 4 introduces device + shaders + scene_gpu before Stage 5 adds pick + diagram!
        let r_dir = stage_dir.join("crates/render/src");
        std::fs::create_dir_all(r_dir.join("shaders")).map_err(|e| e.to_string())?;
        std::fs::copy(
            viewer_root.join("crates/render/Cargo.toml"),
            stage_dir.join("crates/render/Cargo.toml"),
        )
        .map_err(|e| e.to_string())?;
        for f in ["device.rs", "shaders.rs", "scene_gpu.rs"] {
            std::fs::copy(viewer_root.join("crates/render/src").join(f), r_dir.join(f))
                .map_err(|e| e.to_string())?;
        }
        copy_tree(
            &viewer_root.join("crates/render/src/shaders"),
            &r_dir.join("shaders"),
        )?;
        std::fs::write(
            r_dir.join("lib.rs"),
            "#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]\npub mod device;\npub mod scene_gpu;\npub mod shaders;\n",
        )
        .map_err(|e| e.to_string())?;
    }

    if spec.num == 12 {
        let root_toml = std::fs::read_to_string(viewer_root.join("Cargo.toml"))
            .map_err(|e| e.to_string())?
            .replace(
                "path = \"../laika_rs\"",
                &format!("path = \"{}\"", laika_rs_path.display()),
            );
        std::fs::write(stage_dir.join("Cargo.toml"), root_toml).map_err(|e| e.to_string())?;
        std::fs::copy(viewer_root.join("src/lib.rs"), stage_dir.join("src/lib.rs"))
            .map_err(|e| e.to_string())?;
        return Ok(());
    }

    let members_toml = spec
        .members
        .iter()
        .map(|m| format!("    \"{m}\","))
        .collect::<Vec<_>>()
        .join("\n");
    let deps_toml = spec
        .root_deps
        .iter()
        .map(|d| format!("{d}.workspace = true"))
        .collect::<Vec<_>>()
        .join("\n");

    let manifest = format!(
        r#"[workspace]
resolver = "3"
members = [
    ".",
{members_toml}
]
default-members = ["."]

[workspace.package]
version = "0.1.0"
edition = "2024"
license = "MIT"
repository = "https://github.com/petrasvestartas/laika"

[workspace.lints.rust]
unsafe_code = "deny"

[workspace.lints.clippy]
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
todo = "deny"
unimplemented = "deny"
unreachable = "deny"

[workspace.dependencies]
laika_rs = {{ path = "{}", default-features = false, features = ["viewer-display"] }}
laika-viewer-model = {{ path = "crates/model" }}
laika-viewer-geometry = {{ path = "crates/geometry" }}
laika-viewer-mesh = {{ path = "crates/mesh" }}
laika-viewer-render = {{ path = "crates/render" }}
laika-viewer-doc = {{ path = "crates/doc" }}
laika-viewer-io = {{ path = "crates/io" }}
laika-viewer-engine = {{ path = "crates/engine" }}
laika-viewer-ui-egui = {{ path = "crates/ui-egui" }}
laika-viewer-mcp = {{ path = "crates/mcp" }}
bytemuck = {{ version = "1.20", features = ["derive"] }}
serde = {{ version = "1.0", features = ["derive"] }}
serde_json = {{ version = "1.0", features = ["float_roundtrip"] }}
serde_yaml_ng = "0.10"
prost = "0.14"
wgpu = "29.0"
egui = {{ version = "=0.34.3", default-features = false }}
egui-wgpu = {{ version = "=0.34.3", default-features = false }}
eframe = {{ version = "=0.34.3", default-features = false, features = ["default_fonts", "wgpu"] }}
pollster = "0.4"
png = "0.17"
ab_glyph = "0.2"
log = "0.4"
wasm-bindgen = "0.2"
wasm-bindgen-futures = "0.4"
web-sys = {{ version = "0.3", features = ["Document", "Window", "Element", "HtmlCanvasElement", "Location"] }}
getrandom = {{ version = "0.2", features = ["js"] }}

[package]
name = "laika_viewer"
version.workspace = true
edition.workspace = true
license.workspace = true
repository.workspace = true

[lints]
workspace = true

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
getrandom.workspace = true
{deps_toml}
"#,
        laika_rs_path.display()
    );
    std::fs::write(stage_dir.join("Cargo.toml"), manifest).map_err(|e| e.to_string())?;
    std::fs::write(
        stage_dir.join("src/lib.rs"),
        format!(
            "#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]\n{}",
            spec.root_lib
        ),
    )
    .map_err(|e| e.to_string())
}

fn copy_tree(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let to: PathBuf = dst.join(entry.file_name());
        if ty.is_dir() {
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
