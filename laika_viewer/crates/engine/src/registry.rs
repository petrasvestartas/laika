//! Authoritative table of all `118` dotted lowercase `<area>.<thing>` engine commands.

use crate::commands_array as ca;
use crate::commands_clip as ccl;
use crate::commands_curves_ext as ccx;
use crate::commands_edit as ce;
use crate::commands_edit_ext as cex;
use crate::commands_explode_ext as cexp;
use crate::commands_file as cf;
use crate::commands_gumball as cg;
use crate::commands_layers as cl;
use crate::commands_measure_ext as cmx;
use crate::commands_nurbs as cn;
use crate::commands_project_ext as cpx;
use crate::commands_query_ext as cqx;
use crate::commands_render as cr;
use crate::commands_scene as sc;
use crate::commands_solids as cs;
use crate::commands_solids_ext as csox;
use crate::commands_split_ext as cspx;
use crate::commands_surfaces_ext as csx;
use crate::commands_text as ctx;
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
    "solid.pyramid" | "Pyramid" | "Create an analytical BRep or Mesh square pyramid" | csox::P_PYRAMID => true, csox::cmd_solid_pyramid;
    "solid.tetrahedron" | "Tetrahedron" | "Create a regular 4-face Platonic solid" | csox::P_PLATONIC => true, csox::cmd_solid_tetrahedron;
    "solid.octahedron" | "Octahedron" | "Create a regular 8-face Platonic solid" | csox::P_PLATONIC => true, csox::cmd_solid_octahedron;
    "solid.dodecahedron" | "Dodecahedron" | "Create a regular 12-face Platonic solid" | csox::P_PLATONIC => true, csox::cmd_solid_dodecahedron;
    "solid.icosahedron" | "Icosahedron" | "Create a regular 20-face Platonic solid" | csox::P_PLATONIC => true, csox::cmd_solid_icosahedron;
    "solid.quad_sphere" | "Quad Sphere" | "Create a closed 6-patch welded quad-mesh sphere" | csox::P_QUAD_SPHERE => true, csox::cmd_solid_quad_sphere;
    "solid.capsule" | "Capsule" | "Create a Z-aligned hemispherical-cap capsule mesh" | csox::P_CAPSULE => true, csox::cmd_solid_capsule;
    "curve.point" | "Curve Point" | "Place a 3D reference point in millimetres" | cn::P_POINT => true, cn::cmd_curve_point;
    "text.add" | "Text" | "Place a 3D prose or OpenType MATH $TeX$ annotation" | ctx::P_TEXT_ADD => true, ctx::cmd_text_add;
    "curve.line" | "Curve Line" | "Create a 3D line segment or directional arrow vector" | cn::P_LINE => true, cn::cmd_curve_line;
    "curve.arrow" | "Arrow" | "Create a 3D line with an end arrowhead" | ccx::P_ARROW => true, ccx::cmd_curve_arrow;
    "curve.arc" | "Nurbs Curve Arc" | "Create a 3-point rational quadratic NURBS circular arc" | cn::P_ARC => true, cn::cmd_curve_arc;
    "curve.polyline" | "Curve Polyline" | "Create a multi-segment 3D polyline" | cn::P_POLY => true, cn::cmd_curve_polyline;
    "curve.nurbs" | "Curve" | "Create a clamped or periodic NURBS curve from control points" | ccx::P_NURBS_CURVE => true, ccx::cmd_curve_nurbs;
    "curve.close" | "Close Curve" | "Close selected open Polyline or NurbsCurve back to start" | &[] => true, ccx::cmd_curve_close;
    "curve.circle" | "Nurbs Curve Circle" | "Create a rational quadratic NURBS circle" | cn::P_CIRCLE => true, cn::cmd_curve_circle;
    "curve.ellipse" | "Nurbs Curve Ellipse" | "Create a rational quadratic NURBS ellipse" | ccx::P_ELLIPSE => true, ccx::cmd_curve_ellipse;
    "curve.parabola" | "Nurbs Curve Parabola" | "Create a quadratic NURBS parabola" | ccx::P_PARABOLA => true, ccx::cmd_curve_parabola;
    "surface.extrude" | "Extrude Surface" | "Extrude a circular NURBS profile along a 3D vector" | cn::P_EXTRUDE => true, cn::cmd_surface_extrude;
    "surface.wave" | "Wave NURBS Surface" | "Create a smooth bicubic NURBS wave canopy surface" | cn::P_WAVE => true, cn::cmd_surface_wave;
    "surface.revolve" | "Nurbs Surface Revolve" | "Revolve selected profile curve(s) or parametric arc around an axis" | csx::P_REVOLVE_EXT => true, csx::cmd_surface_revolve_ext;
    "surface.loft" | "Nurbs Surface Loft" | "Loft selected curves into an open or closed NURBS surface" | csx::P_LOFT => true, csx::cmd_surface_loft;
    "surface.sweep1" | "Nurbs Surface Sweep1" | "Sweep profile curve(s) along a rail curve" | &[] => true, csx::cmd_surface_sweep1;
    "surface.sweep2" | "Nurbs Surface Sweep2" | "Sweep shape curve(s) between two rail curves" | &[] => true, csx::cmd_surface_sweep2;
    "surface.network" | "Nurbs Surface Network" | "Fit a Coons or Gordon NURBS surface to a crossing curve network" | &[] => true, csx::cmd_surface_network;
    "surface.four_points" | "Nurbs Surface 4 Points" | "Create a bilinear NURBS surface patch from 4 corner points" | csx::P_FOUR_PTS => true, csx::cmd_surface_four_points;
    "element.box" | "Element Box" | "Create a laika_rs::Element carrying a parametric joint outline" | cs::P_BOX => true, sc::cmd_element_box;
    "element.attributes" | "Element Attributes" | "Show or hide child attribute objects under Elements" | cv::P_OPT_BOOL => false, sc::cmd_element_attributes;
    "element.interactions" | "Element Interactions" | "Show or hide Element joint and contact outlines" | cv::P_OPT_BOOL => false, sc::cmd_element_interactions;
    "transform.move" | "Move Selection" | "Translate selected objects by [dx, dy, dz] mm" | ce::P_MOVE => true, ce::cmd_transform_move;
    "transform.copy" | "Copy Selection" | "Duplicate selected unlocked objects translated by [dx, dy, dz] mm" | cex::P_COPY => true, cex::cmd_transform_copy;
    "transform.rotate" | "Rotate Selection" | "Rotate selected objects around their bounding centroid" | ce::P_ROTATE => true, ce::cmd_transform_rotate;
    "transform.scale" | "Scale Selection" | "Uniformly scale selected objects around their centroid" | ce::P_SCALE => true, ce::cmd_transform_scale;
    "transform.orient3" | "Orient 3 Points" | "Rigidly align selected objects from 3 reference points to 3 target points" | cex::P_ORIENT3 => true, cex::cmd_transform_orient3;
    "transform.delete" | "Delete Selection" | "Remove selected unlocked objects from the document" | &[] => true, ce::cmd_transform_delete;
    "gumball.align" | "Gumball Align" | "Set Gumball frame alignment (world | object | cplane)" | cg::P_GUMBALL_ALIGN => false, cg::cmd_gumball_align;
    "gumball.pivot" | "Gumball Pivot" | "Relocate Gumball pivot to [x, y, z] mm" | cg::P_GUMBALL_PIVOT => false, cg::cmd_gumball_pivot;
    "gumball.reset" | "Gumball Reset" | "Reset Gumball alignment to World and pivot to centroid" | &[] => false, cg::cmd_gumball_reset;
    "edit.arrowhead" | "Arrowhead" | "Set None, Start, End, or Both arrowheads on selected curves" | ccx::P_ARROWHEAD => true, ccx::cmd_edit_arrowhead;
    "array.create" | "Instance Array" | "Draw the selected object at a grid, translation list or transform list of placements" | ca::P_ARRAY_CREATE => true, ca::cmd_array_create;
    "array.convert" | "Convert To Instance Array" | "Replace selected identical copies by one instance array" | ca::P_ARRAY_IDS => true, ca::cmd_array_convert;
    "array.explode" | "Explode Instance Array" | "Replace selected instance arrays by plain copies" | ca::P_ARRAY_IDS => true, ca::cmd_array_explode;
    "array.copy" | "Instance Copy" | "Get or set one copy's transform, colour, visibility or selection" | ca::P_ARRAY_COPY => true, ca::cmd_array_copy;
    "edit.explode" | "Explode" | "Split polylines into lines, BReps/meshes into faces, clouds into points" | &[] => true, cexp::cmd_edit_explode;
    "edit.trim" | "Trim" | "Trim selected curve or line to normalized sub-interval [t0, t1]" | cex::P_TRIM => true, cex::cmd_edit_trim;
    "edit.extend" | "Extend" | "Extend selected curve or line by distance (mm) or domain interval" | cex::P_EXTEND => true, cex::cmd_edit_extend;
    "edit.split" | "Split" | "Split selected curve, surface, or BRep by cutters, plane, or parameter" | cspx::P_SPLIT => true, cspx::cmd_edit_split;
    "edit.project" | "Project To Plane" | "Project selected points, curves, and meshes onto XY, YZ, ZX, CPlane, or 3Point" | cpx::P_PROJECT => true, cpx::cmd_edit_project;
    "edit.color" | "Object Color" | "Override face or edge colour on selected objects (#RRGGBB, r,g,b, or reset)" | cr::P_COLOR => true, cr::cmd_edit_color;
    "edit.alpha" | "Object Alpha" | "Override per-object translucency in [0.0, 1.0] or reset" | cr::P_ALPHA => true, cr::cmd_edit_alpha;
    "clip.add" | "Clipping Plane" | "Create an active XY, YZ, ZX, Normal, or 3Point clipping plane (<= 6)" | ccl::P_CLIP_ADD => true, ccl::cmd_clip_add;
    "clip.flip" | "Flip Clipping Plane" | "Flip cut direction of selected or active clipping planes" | &[] => true, ccl::cmd_clip_flip;
    "clip.toggle" | "Toggle Clipping Plane" | "Toggle clipping planes On/Off or solid section-cap Fill" | ccl::P_CLIP_TOGGLE => false, ccl::cmd_clip_toggle;
    "clip.clear" | "Clear Clipping Planes" | "Remove all clipping planes from the document" | &[] => true, ccl::cmd_clip_clear;
    "group.add" | "Add Group" | "Group selected objects under a Session tree node" | cpx::P_GROUP_ADD => true, cpx::cmd_group_add;
    "graph.add_edge" | "Add Edge" | "Connect two selected objects with an edge in Session.graph" | cpx::P_ADD_EDGE => true, cpx::cmd_graph_add_edge;
    "select.all" | "Select All" | "Select all visible unlocked objects" | &[] => false, ce::cmd_select_all;
    "select.by_id" | "Select By ID" | "Select a single object by its 1-based EntityId" | ce::P_BY_ID => false, ce::cmd_select_by_id;
    "select.by_name" | "Select By Name" | "Select visible unlocked objects matching a name substring" | cqx::P_BY_NAME => false, cqx::cmd_select_by_name;
    "select.small" | "Select Small" | "Select visible unlocked objects with AABB diagonal below threshold" | cqx::P_SMALL => false, cqx::cmd_select_small;
    "select.lock" | "Lock Selection" | "Lock selected objects against edits (or unlock when false)" | cqx::P_LOCK => true, cqx::cmd_select_lock;
    "select.unlock" | "Unlock All" | "Unlock all locked objects in the document" | &[] => true, cqx::cmd_select_unlock;
    "select.clear" | "Clear Selection" | "Deselect all objects" | &[] => false, ce::cmd_select_clear;
    "select.mode" | "Selection Mode" | "Set selection granularity (object | edge | face | controls)" | ce::P_SELECT_MODE => false, ce::cmd_select_mode;
    "select.lasso" | "Select Lasso" | "Arm freehand polygon lasso selection on the viewport" | &[] => false, ce::cmd_select_lasso;
    "select.hide" | "Hide Selection" | "Hide selected objects (H shortcut)" | &[] => true, ce::cmd_select_hide;
    "select.show" | "Show Hidden" | "Restore all hidden objects (S shortcut)" | &[] => true, ce::cmd_select_show;
    "snap.mode" | "Snap" | "Toggle OSnap globally or flip End, Mid, Center, Vertex, Near, Perp" | cqx::P_SNAP_MODE => false, cqx::cmd_snap_mode;
    "snap.grid" | "Grid Snap" | "Toggle CPlane grid snap or set grid spacing in mm" | cqx::P_SNAP_GRID => false, cqx::cmd_snap_grid;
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
    "view.display_mode" | "Display Mode" | "Switch shading (shaded_edges, shaded, wireframe, arctic, xray, realistic)" | cv::P_VIEW_STYLE => false, cv::cmd_view_display_mode;
    "view.arctic" | "Arctic Shadows" | "Toggle McNeel Rhino3D-style Arctic GTAO and ground contact shadows" | cv::P_OPT_BOOL => false, cv::cmd_view_arctic;
    "view.shadows" | "Contact Shadows" | "Toggle GTAO and ground contact shadows in any display mode" | cv::P_OPT_BOOL => false, cv::cmd_view_shadows;
    "view.outline" | "Silhouette Outline" | "Toggle black silhouette outlines around solids" | cv::P_OPT_BOOL => false, cr::cmd_view_outline;
    "view.lighting" | "Surface Lighting" | "Toggle directional + hemisphere surface shading" | cv::P_OPT_BOOL => false, cr::cmd_view_lighting;
    "view.backfaces" | "Tint Backfaces" | "Toggle contrasting backface shading tint" | cv::P_OPT_BOOL => false, cr::cmd_view_backfaces;
    "view.edges" | "Surface Edges" | "Show or hide surface crease and boundary edges" | cv::P_OPT_BOOL => false, cr::cmd_view_edges;
    "view.names" | "View Names" | "Show or hide 3D object nameplates in the viewport" | cv::P_OPT_BOOL => false, ctx::cmd_view_names;
    "view.point_size" | "Point Size" | "Set global point and PointCloud radius multiplier" | cr::P_POINT_SIZE => false, cr::cmd_view_point_size;
    "view.edl" | "PointCloud EDL" | "Set or toggle Eye-Dome Lighting strength in [0.0, 4.0]" | cr::P_EDL => false, cr::cmd_view_edl;
    "view.opacity" | "Surface Opacity" | "Set solid face translucency in [0.05, 1.0]" | cv::P_OPACITY => false, cv::cmd_view_opacity;
    "view.grid" | "Toggle CPlane Grid" | "Show or hide the finite Rhino3D CPlane construction grid" | cv::P_OPT_BOOL => false, cv::cmd_view_grid;
    "view.section_plane" | "Section Plane" | "Enable or disable horizontal Z section clipping" | cv::P_SECTION => false, cv::cmd_view_section_plane;
    "view.cplane" | "Construction Plane" | "Set active construction plane (xy, xz, yz)" | cv::P_CPLANE => false, cv::cmd_view_cplane;
    "view.screenshot" | "Screenshot" | "Capture the current 3D viewport to PNG" | cf::P_SCREENSHOT => false, cf::cmd_view_screenshot;
    "measure.distance" | "Measure Distance" | "Compute Euclidean distance in mm and SI metres" | cv::P_DIST => false, cv::cmd_measure_distance;
    "measure.length" | "Length" | "Compute total arc-length of selected lines, polylines, and NURBS curves" | &[] => false, cmx::cmd_measure_length;
    "measure.area" | "Area" | "Compute exact surface area of selected meshes, BReps, NURBS surfaces, and Elements" | &[] => false, cmx::cmd_measure_area;
    "measure.volume" | "Measure Volume" | "Compute exact solid volume in SI m^3 and mm^3" | &[] => false, cv::cmd_measure_volume;
    "measure.bounding_box" | "Bounding Box" | "Compute world-space AABB dimensions [dx, dy, dz] in mm and SI m" | &[] => false, cv::cmd_measure_bounding_box;
    "measure.length_bbox" | "Length BoundingBox" | "Format X, Y, Z world extents of selection in mm" | &[] => false, cmx::cmd_measure_length_bbox;
    "file.save" | "Save Project" | "Save or download .laika CAD project archive" | cf::P_FILE_SAVE => false, cf::cmd_file_save;
    "file.open" | "Open File" | "Open .laika, .pb, .pb.gz, .json, .obj, .xyz, or .yaml scene" | cf::P_FILE_IO => false, cf::cmd_file_open;
    "file.import" | "Import Geometry" | "Import .laika, .pb, .pb.gz, .json, .obj, or .xyz into active layer" | cf::P_FILE_IO => false, cf::cmd_file_import;
    "file.export_obj" | "Export OBJ" | "Export or download Wavefront .obj mesh" | cf::P_EXPORT_OBJ => false, cf::cmd_file_export_obj;
    "doc.undo" | "Undo" | "Restore the previous document snapshot" | &[] => false, sc::cmd_doc_undo;
    "doc.redo" | "Redo" | "Reapply an undone document snapshot" | &[] => false, sc::cmd_doc_redo;
    "doc.clear" | "Clear Document" | "Remove all objects from the active document" | &[] => true, sc::cmd_doc_clear;
    "doc.demo_scene" | "Load Showcase Scene" | "Populate columns, jointed elements, NURBS vault, and annotations" | &[] => true, sc::cmd_doc_demo_scene;
};

pub fn find_command(id: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|c| c.id == id)
}

pub fn matching_commands(query: &str) -> Vec<&'static CommandSpec> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return COMMANDS.iter().take(8).collect();
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    let head = words[0];
    let mut out: Vec<&'static CommandSpec> = COMMANDS
        .iter()
        .filter(|c| {
            let hay = format!("{} {} {}", c.id, c.label, c.summary).to_ascii_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .collect();
    out.sort_by_key(|c| {
        let short = c.id.split('.').nth(1).unwrap_or(c.id);
        let lbl = c.label.to_ascii_lowercase();
        (
            !lbl.starts_with(&q) && !short.starts_with(head) && !c.id.starts_with(head),
            c.id,
        )
    });
    out
}

pub fn run_by_id(doc: &mut Document, id: &str, params: &Value) -> Result<CommandOutput> {
    let validated = CommandId::parse(id)?;
    let spec = find_command(validated.as_str())
        .ok_or_else(|| Error::not_found(format!("unknown command `{id}`")))?;
    if spec.mutates_doc {
        doc.run_atomic(|d| (spec.run)(d, params))
    } else {
        (spec.run)(doc, params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_registered_command_obeys_dotted_lowercase_convention() {
        assert_eq!(COMMANDS.len(), 118);
        for spec in COMMANDS {
            assert!(
                CommandId::parse(spec.id).is_ok(),
                "invalid command id {}",
                spec.id
            );
        }
    }
}
