//! Authoritative table of all `57` dotted lowercase `<area>.<thing>` engine commands.

use crate::commands_edit as ce;
use crate::commands_layers as cl;
use crate::commands_nurbs as cn;
use crate::commands_scene as sc;
use crate::commands_solids as cs;
use crate::commands_view as cv;
use crate::spec::{CommandOutput, CommandSpec};
use laika_viewer_doc::Document;
use laika_viewer_model::{CommandId, Error, Result};
use serde_json::Value;

macro_rules! commands_table {
    ($( $id:literal | $lbl:literal | $sum:literal | $params:expr => $mutates:literal, $run:path );* $(;)?) => {
        &[ $( CommandSpec::new($id, $lbl, $sum, $params, $mutates, $run) ),* ]
    };
}

pub static COMMANDS: &[CommandSpec] = commands_table! {
    "solid.box" | "Solid Box" | "Create an analytical BRep box in millimetres" | cs::P_BOX => true, cs::cmd_solid_box;
    "solid.cylinder" | "Solid Cylinder" | "Create a Z-aligned BRep cylinder" | cs::P_CYL => true, cs::cmd_solid_cylinder;
    "solid.sphere" | "Solid Sphere" | "Create an exact NURBS BRep sphere" | cs::P_SPHERE => true, cs::cmd_solid_sphere;
    "solid.cone" | "Solid Cone" | "Create a Z-aligned BRep cone" | cs::P_CYL => true, cs::cmd_solid_cone;
    "solid.torus" | "Solid Torus" | "Create a BRep torus with major and minor radii" | cs::P_TORUS => true, cs::cmd_solid_torus;
    "solid.block_with_hole" | "Perforated BRep Block" | "Create a trimmed BRep block with a cylindrical through-hole" | cs::P_BLOCK_HOLE => true, cs::cmd_solid_block_with_hole;
    "solid.cut_plane" | "Cut BRep By Plane" | "Slice the selected BRep solid with an analytical plane" | cs::P_CUT_PLANE => true, cs::cmd_solid_cut_plane;
    "curve.point" | "Curve Point" | "Place a 3D reference point in millimetres" | cn::P_POINT => true, cn::cmd_curve_point;
    "curve.line" | "Curve Line" | "Create a 3D line segment or directional arrow vector" | cn::P_LINE => true, cn::cmd_curve_line;
    "curve.arc" | "Curve Arc" | "Create a 3-point rational quadratic NURBS circular arc" | cn::P_ARC => true, cn::cmd_curve_arc;
    "curve.polyline" | "Curve Polyline" | "Create a multi-segment 3D polyline" | cn::P_POLY => true, cn::cmd_curve_polyline;
    "curve.circle" | "Curve Circle" | "Create a rational quadratic NURBS circle" | cn::P_CIRCLE => true, cn::cmd_curve_circle;
    "surface.extrude" | "Extrude Surface" | "Extrude a circular NURBS profile along a 3D vector" | cn::P_EXTRUDE => true, cn::cmd_surface_extrude;
    "surface.wave" | "Wave NURBS Surface" | "Create a smooth bicubic NURBS wave canopy surface" | cn::P_WAVE => true, cn::cmd_surface_wave;
    "surface.revolve" | "Revolve NURBS Surface" | "Revolve a rational NURBS arc profile 360 deg around +Z" | cn::P_REVOLVE => true, cn::cmd_surface_revolve;
    "element.box" | "Element Box" | "Create a laika_rs::Element carrying a parametric joint outline" | cs::P_BOX => true, sc::cmd_element_box;
    "transform.move" | "Move Selection" | "Translate selected objects by [dx, dy, dz] mm" | ce::P_MOVE => true, ce::cmd_transform_move;
    "transform.rotate" | "Rotate Selection" | "Rotate selected objects around their bounding centroid" | ce::P_ROTATE => true, ce::cmd_transform_rotate;
    "transform.scale" | "Scale Selection" | "Uniformly scale selected objects around their centroid" | ce::P_SCALE => true, ce::cmd_transform_scale;
    "transform.delete" | "Delete Selection" | "Remove selected unlocked objects from the document" | &[] => true, ce::cmd_transform_delete;
    "gumball.align" | "Gumball Align" | "Set Gumball frame alignment (world | object | cplane)" | sc::P_GUMBALL_ALIGN => false, sc::cmd_gumball_align;
    "gumball.pivot" | "Gumball Pivot" | "Relocate Gumball pivot to [x, y, z] mm" | sc::P_GUMBALL_PIVOT => false, sc::cmd_gumball_pivot;
    "gumball.reset" | "Gumball Reset" | "Reset Gumball alignment to World and pivot to centroid" | &[] => false, sc::cmd_gumball_reset;
    "select.all" | "Select All" | "Select all visible unlocked objects" | &[] => false, ce::cmd_select_all;
    "select.by_id" | "Select By ID" | "Select a single object by its 1-based EntityId" | ce::P_BY_ID => false, ce::cmd_select_by_id;
    "select.clear" | "Clear Selection" | "Deselect all objects" | &[] => false, ce::cmd_select_clear;
    "select.mode" | "Selection Mode" | "Set selection granularity (object | edge | face | controls)" | ce::P_SELECT_MODE => false, ce::cmd_select_mode;
    "select.lasso" | "Select Lasso" | "Arm freehand polygon lasso selection on the viewport" | &[] => false, ce::cmd_select_lasso;
    "select.hide" | "Hide Selection" | "Hide selected objects (H shortcut)" | &[] => true, ce::cmd_select_hide;
    "select.show" | "Show Hidden" | "Restore all hidden objects (S shortcut)" | &[] => true, ce::cmd_select_show;
    "layer.panel" | "Layers Panel" | "Toggle, open, close, or expand the hierarchical Layers panel" | cl::P_LAYER_PANEL => false, cl::cmd_layer_panel;
    "layer.create" | "Create Layer" | "Create and activate a named CAD layer" | cl::P_LAYER_CREATE => true, cl::cmd_layer_create;
    "layer.create_sublayer" | "Create Sublayer" | "Create and activate a nested sublayer under a parent layer" | cl::P_LAYER_SUBLAYER => true, cl::cmd_layer_create_sublayer;
    "layer.rename" | "Rename Layer" | "Rename an existing CAD layer" | cl::P_LAYER_RENAME => true, cl::cmd_layer_rename;
    "layer.delete" | "Delete Layer" | "Delete a non-root layer, its sublayers, and its objects" | cl::P_LAYER_ID_OPT => true, cl::cmd_layer_delete;
    "layer.duplicate" | "Duplicate Layer" | "Duplicate a layer together with its sublayers and objects" | cl::P_LAYER_ID_OPT => true, cl::cmd_layer_duplicate;
    "layer.set_visible" | "Set Layer Visibility" | "Toggle or set a layer's independent visibility lamp" | cl::P_LAYER_VIS => false, cl::cmd_layer_set_visible;
    "layer.set_locked" | "Set Layer Locked" | "Lock or unlock selection and edits on a layer" | cl::P_LAYER_LOCK => false, cl::cmd_layer_set_locked;
    "layer.set_color" | "Set Layer Colour" | "Assign a hex #RRGGBB swatch or restore default clay colour" | cl::P_LAYER_COLOR => true, cl::cmd_layer_set_color;
    "layer.set_current" | "Set Current Layer" | "Make a layer active for newly created objects" | cl::P_LAYER_ID_REQ => false, cl::cmd_layer_set_current;
    "view.fit" | "Fit View" | "Frame camera to selected objects or entire scene" | &[] => false, cv::cmd_view_fit;
    "view.standard" | "Standard View" | "Snap camera to Isometric, Top, Front, Right, Back, or Left" | cv::P_VIEW_STD => false, cv::cmd_view_standard;
    "view.projection" | "Toggle Projection" | "Switch between Perspective and scale-matched Orthographic" | cv::P_VIEW_PROJ => false, cv::cmd_view_projection;
    "view.display_mode" | "Display Mode" | "Switch shading (shaded_edges, shaded, wireframe, arctic, xray)" | cv::P_VIEW_STYLE => false, cv::cmd_view_display_mode;
    "view.arctic" | "Arctic Shadows" | "Toggle McNeel Rhino3D-style Arctic GTAO and ground contact shadows" | cv::P_OPT_BOOL => false, cv::cmd_view_arctic;
    "view.shadows" | "Contact Shadows" | "Toggle GTAO and ground contact shadows in any display mode" | cv::P_OPT_BOOL => false, cv::cmd_view_shadows;
    "view.opacity" | "Surface Opacity" | "Set solid face translucency in [0.05, 1.0]" | cv::P_OPACITY => false, cv::cmd_view_opacity;
    "view.grid" | "Toggle CPlane Grid" | "Show or hide the finite Rhino3D CPlane construction grid" | cv::P_OPT_BOOL => false, cv::cmd_view_grid;
    "view.section_plane" | "Section Plane" | "Enable or disable horizontal Z section clipping" | cv::P_SECTION => false, cv::cmd_view_section_plane;
    "view.cplane" | "Construction Plane" | "Set active construction plane (xy, xz, yz)" | cv::P_CPLANE => false, cv::cmd_view_cplane;
    "measure.distance" | "Measure Distance" | "Compute Euclidean distance in mm and SI metres" | cv::P_DIST => false, cv::cmd_measure_distance;
    "measure.volume" | "Measure Volume" | "Compute exact solid volume in SI m^3 and mm^3" | &[] => false, cv::cmd_measure_volume;
    "measure.bounding_box" | "Bounding Box" | "Compute world-space AABB dimensions [dx, dy, dz] in mm and SI m" | &[] => false, cv::cmd_measure_bounding_box;
    "doc.undo" | "Undo" | "Restore the previous document snapshot" | &[] => false, sc::cmd_doc_undo;
    "doc.redo" | "Redo" | "Reapply an undone document snapshot" | &[] => false, sc::cmd_doc_redo;
    "doc.clear" | "Clear Document" | "Remove all objects from the active document" | &[] => true, sc::cmd_doc_clear;
    "doc.demo_scene" | "Load Showcase Scene" | "Populate columns, jointed elements, NURBS vault, and annotations" | &[] => true, sc::cmd_doc_demo_scene;
};

pub fn find_command(id: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// Prefix/substring completion for the interactive Command Dock.
pub fn matching_commands(query: &str) -> Vec<&'static CommandSpec> {
    let q = query
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if q.is_empty() {
        return COMMANDS.iter().take(8).collect();
    }
    let mut out: Vec<&'static CommandSpec> = COMMANDS
        .iter()
        .filter(|c| {
            c.id.contains(&q)
                || c.label.to_ascii_lowercase().contains(&q)
                || c.summary.to_ascii_lowercase().contains(&q)
        })
        .collect();
    out.sort_by_key(|c| {
        let short = c.id.split('.').nth(1).unwrap_or(c.id);
        (!short.starts_with(&q) && !c.id.starts_with(&q), c.id)
    });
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
        assert_eq!(COMMANDS.len(), 57);
        for spec in COMMANDS {
            assert!(
                CommandId::parse(spec.id).is_ok(),
                "invalid command id {}",
                spec.id
            );
        }
    }
}
