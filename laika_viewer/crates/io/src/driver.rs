//! Declarative registry of supported CAD, mesh, point-cloud, and manifest file formats
//! (`FormatDriver`, `FORMAT_DRIVERS`, `accepted_extensions`, `companion_urls`).

use crate::potree::potree2_sibling_paths;

/// Static descriptor for a supported `laika-viewer-io` format family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormatDriver {
    pub id: &'static str,
    pub label: &'static str,
    pub extensions: &'static [&'static str],
    pub can_open: bool,
    pub can_import: bool,
    pub is_archive: bool,
}

/// Ordered format table shared across native CLI, MCP, and browser `<input accept="...">`.
pub static FORMAT_DRIVERS: &[FormatDriver] = &[
    FormatDriver {
        id: "laika",
        label: "Laika Project Archive",
        extensions: &[".laika", ".session"],
        can_open: true,
        can_import: true,
        is_archive: true,
    },
    FormatDriver {
        id: "pb",
        label: "Laika Protobuf Session",
        extensions: &[".pb", ".pb.gz", ".gz"],
        can_open: true,
        can_import: true,
        is_archive: false,
    },
    FormatDriver {
        id: "json",
        label: "Laika JSON Session",
        extensions: &[".json"],
        can_open: true,
        can_import: true,
        is_archive: false,
    },
    FormatDriver {
        id: "obj",
        label: "Wavefront OBJ Mesh",
        extensions: &[".obj"],
        can_open: true,
        can_import: true,
        is_archive: false,
    },
    FormatDriver {
        id: "xyz",
        label: "ASCII XYZ PointCloud",
        extensions: &[".xyz"],
        can_open: true,
        can_import: true,
        is_archive: false,
    },
    FormatDriver {
        id: "ply",
        label: "Stanford PLY PointCloud",
        extensions: &[".ply"],
        can_open: true,
        can_import: true,
        is_archive: false,
    },
    FormatDriver {
        id: "potree",
        label: "Potree 2.0 Octree",
        extensions: &[".bin"],
        can_open: true,
        can_import: true,
        is_archive: false,
    },
    FormatDriver {
        id: "manifest",
        label: "YAML Scene Manifest",
        extensions: &[".yaml", ".yml"],
        can_open: true,
        can_import: false,
        is_archive: false,
    },
];

/// Whether `name` ends with a full-project archive extension (`.laika` or `.session`).
pub fn is_archive_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    for driver in FORMAT_DRIVERS {
        if !driver.is_archive {
            continue;
        }
        for extension in driver.extensions {
            if lower.ends_with(extension) {
                return true;
            }
        }
    }
    false
}

/// Comma-separated file-picker `accept` string for `open` (`true`) or `import` (`false`).
pub fn accepted_extensions(is_open: bool) -> String {
    let mut out: Vec<&str> = Vec::new();
    for drv in FORMAT_DRIVERS {
        let listed = if is_open {
            drv.can_open
        } else {
            drv.can_import
        };
        if listed {
            for &ext in drv.extensions {
                if !out.contains(&ext) {
                    out.push(ext);
                }
            }
        }
    }
    out.join(",")
}

/// Sibling companion URLs required alongside `url` (e.g. `hierarchy.bin` & `octree.bin` for Potree 2.0).
pub fn companion_urls(url: &str) -> Vec<String> {
    match potree2_sibling_paths(url) {
        Some((hier, oct)) => vec![hier, oct],
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_drivers_expose_archives_accept_strings_and_potree_companions() {
        assert!(is_archive_name("tower.laika") && is_archive_name("vault.SESSION"));
        assert!(!is_archive_name("mesh.pb"));
        assert!(accepted_extensions(true).contains(".yaml"));
        assert!(!accepted_extensions(false).contains(".yaml"));
        assert_eq!(companion_urls("clouds/dome/metadata.json").len(), 2);
        assert!(companion_urls("clouds/dome/points.ply").is_empty());
    }
}
