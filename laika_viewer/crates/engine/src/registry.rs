//! Authoritative table of all `38` dotted lowercase `<area>.<thing>` engine commands.

use crate::commands_edit as ce;
use crate::commands_nurbs as cn;
use crate::commands_solids as cs;
use crate::commands_view as cv;
use crate::spec::{CommandOutput, CommandSpec};
use laika_viewer_doc::Document;
use laika_viewer_model::{CommandId, Error, Result};
use serde_json::Value;

pub static COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "solid.box",
        label: "Solid Box",
        summary: "Create an analytical BRep box in millimetres",
        params: cs::P_BOX,
        mutates_doc: true,
        run: cs::cmd_solid_box,
    },
    CommandSpec {
        id: "solid.cylinder",
        label: "Solid Cylinder",
        summary: "Create a Z-aligned BRep cylinder",
        params: cs::P_CYL,
        mutates_doc: true,
        run: cs::cmd_solid_cylinder,
    },
    CommandSpec {
        id: "solid.sphere",
        label: "Solid Sphere",
        summary: "Create an exact NURBS BRep sphere",
        params: cs::P_SPHERE,
        mutates_doc: true,
        run: cs::cmd_solid_sphere,
    },
    CommandSpec {
        id: "solid.cone",
        label: "Solid Cone",
        summary: "Create a Z-aligned BRep cone",
        params: cs::P_CYL,
        mutates_doc: true,
        run: cs::cmd_solid_cone,
    },
    CommandSpec {
        id: "solid.torus",
        label: "Solid Torus",
        summary: "Create a BRep torus with major and minor radii",
        params: cs::P_TORUS,
        mutates_doc: true,
        run: cs::cmd_solid_torus,
    },
    CommandSpec {
        id: "solid.block_with_hole",
        label: "Perforated BRep Block",
        summary: "Create a trimmed BRep block with a cylindrical through-hole",
        params: cs::P_BLOCK_HOLE,
        mutates_doc: true,
        run: cs::cmd_solid_block_with_hole,
    },
    CommandSpec {
        id: "solid.cut_plane",
        label: "Cut BRep By Plane",
        summary: "Slice the selected BRep solid with an analytical plane",
        params: cs::P_CUT_PLANE,
        mutates_doc: true,
        run: cs::cmd_solid_cut_plane,
    },
    CommandSpec {
        id: "curve.point",
        label: "Curve Point",
        summary: "Place a 3D reference point in millimetres",
        params: cn::P_POINT,
        mutates_doc: true,
        run: cn::cmd_curve_point,
    },
    CommandSpec {
        id: "curve.line",
        label: "Curve Line",
        summary: "Create a 3D line segment or directional arrow vector",
        params: cn::P_LINE,
        mutates_doc: true,
        run: cn::cmd_curve_line,
    },
    CommandSpec {
        id: "curve.arc",
        label: "Curve Arc",
        summary: "Create a 3-point rational quadratic NURBS circular arc",
        params: cn::P_ARC,
        mutates_doc: true,
        run: cn::cmd_curve_arc,
    },
    CommandSpec {
        id: "curve.polyline",
        label: "Curve Polyline",
        summary: "Create a multi-segment 3D polyline",
        params: cn::P_POLY,
        mutates_doc: true,
        run: cn::cmd_curve_polyline,
    },
    CommandSpec {
        id: "curve.circle",
        label: "Curve Circle",
        summary: "Create a rational quadratic NURBS circle",
        params: cn::P_CIRCLE,
        mutates_doc: true,
        run: cn::cmd_curve_circle,
    },
    CommandSpec {
        id: "surface.extrude",
        label: "Extrude Surface",
        summary: "Extrude a circular NURBS profile along a 3D vector",
        params: cn::P_EXTRUDE,
        mutates_doc: true,
        run: cn::cmd_surface_extrude,
    },
    CommandSpec {
        id: "surface.wave",
        label: "Wave NURBS Surface",
        summary: "Create a smooth bicubic NURBS wave canopy surface",
        params: cn::P_WAVE,
        mutates_doc: true,
        run: cn::cmd_surface_wave,
    },
    CommandSpec {
        id: "surface.revolve",
        label: "Revolve NURBS Surface",
        summary: "Revolve a rational NURBS arc profile 360 deg around +Z",
        params: cn::P_REVOLVE,
        mutates_doc: true,
        run: cn::cmd_surface_revolve,
    },
    CommandSpec {
        id: "element.box",
        label: "Element Box",
        summary: "Create a laika_rs::Element carrying a parametric joint outline",
        params: cs::P_BOX,
        mutates_doc: true,
        run: cs::cmd_element_box,
    },
    CommandSpec {
        id: "transform.move",
        label: "Move Selection",
        summary: "Translate selected objects by [dx, dy, dz] mm",
        params: ce::P_MOVE,
        mutates_doc: true,
        run: ce::cmd_transform_move,
    },
    CommandSpec {
        id: "transform.rotate",
        label: "Rotate Selection",
        summary: "Rotate selected objects around their bounding centroid",
        params: ce::P_ROTATE,
        mutates_doc: true,
        run: ce::cmd_transform_rotate,
    },
    CommandSpec {
        id: "transform.scale",
        label: "Scale Selection",
        summary: "Uniformly scale selected objects around their centroid",
        params: ce::P_SCALE,
        mutates_doc: true,
        run: ce::cmd_transform_scale,
    },
    CommandSpec {
        id: "transform.delete",
        label: "Delete Selection",
        summary: "Remove selected unlocked objects from the document",
        params: &[],
        mutates_doc: true,
        run: ce::cmd_transform_delete,
    },
    CommandSpec {
        id: "select.all",
        label: "Select All",
        summary: "Select all visible unlocked objects",
        params: &[],
        mutates_doc: false,
        run: ce::cmd_select_all,
    },
    CommandSpec {
        id: "select.by_id",
        label: "Select By ID",
        summary: "Select a single object by its 1-based EntityId",
        params: ce::P_BY_ID,
        mutates_doc: false,
        run: ce::cmd_select_by_id,
    },
    CommandSpec {
        id: "select.clear",
        label: "Clear Selection",
        summary: "Deselect all objects",
        params: &[],
        mutates_doc: false,
        run: ce::cmd_select_clear,
    },
    CommandSpec {
        id: "select.mode",
        label: "Selection Mode",
        summary: "Set selection granularity (object | edge | face)",
        params: &[],
        mutates_doc: false,
        run: ce::cmd_select_mode,
    },
    CommandSpec {
        id: "layer.create",
        label: "Create Layer",
        summary: "Create and activate a named CAD layer",
        params: ce::P_LAYER_CREATE,
        mutates_doc: true,
        run: ce::cmd_layer_create,
    },
    CommandSpec {
        id: "layer.set_visible",
        label: "Set Layer Visibility",
        summary: "Show or hide a layer by LayerId",
        params: ce::P_LAYER_VIS,
        mutates_doc: false,
        run: ce::cmd_layer_set_visible,
    },
    CommandSpec {
        id: "view.fit",
        label: "Fit View",
        summary: "Frame camera to selected objects or entire scene",
        params: &[],
        mutates_doc: false,
        run: cv::cmd_view_fit,
    },
    CommandSpec {
        id: "view.standard",
        label: "Standard View",
        summary: "Snap camera to Isometric, Top, Front, Right, Back, or Left",
        params: cv::P_VIEW_STD,
        mutates_doc: false,
        run: cv::cmd_view_standard,
    },
    CommandSpec {
        id: "view.projection",
        label: "Toggle Projection",
        summary: "Switch between Perspective and scale-matched Orthographic",
        params: cv::P_VIEW_PROJ,
        mutates_doc: false,
        run: cv::cmd_view_projection,
    },
    CommandSpec {
        id: "view.display_mode",
        label: "Display Mode",
        summary: "Switch shading (shaded_edges, shaded, wireframe, arctic, xray)",
        params: cv::P_VIEW_STYLE,
        mutates_doc: false,
        run: cv::cmd_view_display_mode,
    },
    CommandSpec {
        id: "view.section_plane",
        label: "Section Plane",
        summary: "Enable or disable horizontal Z section clipping",
        params: cv::P_SECTION,
        mutates_doc: false,
        run: cv::cmd_view_section_plane,
    },
    CommandSpec {
        id: "view.cplane",
        label: "Construction Plane",
        summary: "Set active construction plane (xy, xz, yz)",
        params: &[],
        mutates_doc: false,
        run: cv::cmd_view_cplane,
    },
    CommandSpec {
        id: "measure.distance",
        label: "Measure Distance",
        summary: "Compute Euclidean distance in mm and SI metres",
        params: cv::P_DIST,
        mutates_doc: false,
        run: cv::cmd_measure_distance,
    },
    CommandSpec {
        id: "measure.volume",
        label: "Measure Volume",
        summary: "Compute exact solid volume in SI m^3 and mm^3",
        params: &[],
        mutates_doc: false,
        run: cv::cmd_measure_volume,
    },
    CommandSpec {
        id: "doc.undo",
        label: "Undo",
        summary: "Restore the previous document snapshot",
        params: &[],
        mutates_doc: false,
        run: ce::cmd_doc_undo,
    },
    CommandSpec {
        id: "doc.redo",
        label: "Redo",
        summary: "Reapply an undone document snapshot",
        params: &[],
        mutates_doc: false,
        run: ce::cmd_doc_redo,
    },
    CommandSpec {
        id: "doc.clear",
        label: "Clear Document",
        summary: "Remove all objects from the active document",
        params: &[],
        mutates_doc: true,
        run: ce::cmd_doc_clear,
    },
    CommandSpec {
        id: "doc.demo_scene",
        label: "Load Showcase Scene",
        summary: "Populate columns, jointed elements, NURBS vault, and annotations",
        params: &[],
        mutates_doc: false,
        run: cn::cmd_doc_demo_scene,
    },
];

pub fn find_command(id: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// Prefix/substring completion for the interactive Command Dock.
pub fn matching_commands(query: &str) -> Vec<&'static CommandSpec> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return COMMANDS.iter().take(8).collect();
    }
    let mut out: Vec<&'static CommandSpec> = COMMANDS
        .iter()
        .filter(|c| c.id.contains(&q) || c.label.to_ascii_lowercase().contains(&q))
        .collect();
    out.sort_by_key(|c| (!c.id.starts_with(&q), c.id));
    out
}

/// Execute any registered command by dotted ID, recording an undo snapshot when `mutates_doc`.
pub fn run_by_id(doc: &mut Document, id: &str, params: &Value) -> Result<CommandOutput> {
    let validated = CommandId::parse(id)?;
    let spec = find_command(validated.as_str())
        .ok_or_else(|| Error::not_found(format!("unknown command `{id}`")))?;
    if spec.mutates_doc {
        doc.snapshot_for_undo();
    }
    (spec.run)(doc, params)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_registered_command_obeys_dotted_lowercase_convention() {
        assert_eq!(COMMANDS.len(), 38);
        for spec in COMMANDS {
            assert!(
                CommandId::parse(spec.id).is_ok(),
                "invalid command id {}",
                spec.id
            );
        }
    }
}
