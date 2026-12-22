"""Static CAD command catalog, pure-Python YAML reader, Stage inspector, Course & Skills tools."""

from __future__ import annotations

import os
import pathlib
import subprocess
from typing import Any

from .client import ViewerOpError

try:
    import yaml as _pyyaml  # type: ignore[import-untyped]
except ImportError:
    _pyyaml = None

LAIKA_ROOT = pathlib.Path(__file__).resolve().parents[3]
VIEWER_ROOT = LAIKA_ROOT / "laika_viewer"
STAGE_EXAMPLES_DIR = VIEWER_ROOT / "examples" / "stage"

_ParamTuple = tuple[str, str, bool, str]
_CommandTuple = tuple[str, str, str, tuple[_ParamTuple, ...]]

_RAW_ENGINE_COMMANDS: tuple[_CommandTuple, ...] = (
    ('solid.box', 'Solid Box', 'Create an analytical BRep box in millimetres', (('origin', 'array', False, 'Base center [x,y,z] mm'), ('dx', 'number', True, 'Width along X (mm)'), ('dy', 'number', True, 'Depth along Y (mm)'), ('dz', 'number', True, 'Height along Z (mm)'))),
    ('solid.cylinder', 'Solid Cylinder', 'Create a Z-aligned BRep cylinder', (('origin', 'array', False, 'Base center [x,y,z] mm'), ('radius', 'number', True, 'Radius (mm)'), ('height', 'number', True, 'Height along Z (mm)'))),
    ('solid.sphere', 'Solid Sphere', 'Create an exact NURBS BRep sphere', (('origin', 'array', False, 'Center [x,y,z] mm'), ('radius', 'number', True, 'Sphere radius (mm)'))),
    ('solid.cone', 'Solid Cone', 'Create a Z-aligned BRep cone', (('origin', 'array', False, 'Base center [x,y,z] mm'), ('radius', 'number', True, 'Radius (mm)'), ('height', 'number', True, 'Height along Z (mm)'))),
    ('solid.torus', 'Solid Torus', 'Create a BRep torus with major and minor radii', (('origin', 'array', False, 'Center [x,y,z] mm'), ('major_radius', 'number', True, 'Ring radius (mm)'), ('minor_radius', 'number', True, 'Tube radius (mm)'))),
    ('solid.block_with_hole', 'Perforated BRep Block', 'Create a trimmed BRep block with a cylindrical through-hole', (('origin', 'array', False, 'Base center [x,y,z] mm'), ('dx', 'number', True, 'Width along X (mm)'), ('dy', 'number', True, 'Depth along Y (mm)'), ('dz', 'number', True, 'Height along Z (mm)'), ('hole_radius', 'number', True, 'Through-hole radius (mm)'))),
    ('solid.cut_plane', 'Cut BRep By Plane', 'Slice the selected BRep solid with an analytical plane', (('origin', 'array', True, 'Point on cutting plane [x,y,z] mm'), ('normal', 'array', True, 'Plane normal [nx,ny,nz] into kept half-space'))),
    ('solid.pyramid', 'Pyramid', 'Create an analytical BRep or Mesh square pyramid', (('origin', 'array', False, 'Base center [x,y,z] mm'), ('base', 'number', True, 'Square base edge length (mm)'), ('height', 'number', True, 'Height along Z (mm)'), ('mesh', 'boolean', False, 'Emit Mesh instead of analytical BRep'))),
    ('solid.tetrahedron', 'Tetrahedron', 'Create a regular 4-face Platonic solid', (('origin', 'array', False, 'Center [x,y,z] mm'), ('radius', 'number', True, 'Circumradius to vertices (mm)'), ('mesh', 'boolean', False, 'Emit Mesh instead of planar-face BRep'))),
    ('solid.octahedron', 'Octahedron', 'Create a regular 8-face Platonic solid', (('origin', 'array', False, 'Center [x,y,z] mm'), ('radius', 'number', True, 'Circumradius to vertices (mm)'), ('mesh', 'boolean', False, 'Emit Mesh instead of planar-face BRep'))),
    ('solid.dodecahedron', 'Dodecahedron', 'Create a regular 12-face Platonic solid', (('origin', 'array', False, 'Center [x,y,z] mm'), ('radius', 'number', True, 'Circumradius to vertices (mm)'), ('mesh', 'boolean', False, 'Emit Mesh instead of planar-face BRep'))),
    ('solid.icosahedron', 'Icosahedron', 'Create a regular 20-face Platonic solid', (('origin', 'array', False, 'Center [x,y,z] mm'), ('radius', 'number', True, 'Circumradius to vertices (mm)'), ('mesh', 'boolean', False, 'Emit Mesh instead of planar-face BRep'))),
    ('solid.quad_sphere', 'Quad Sphere', 'Create a closed 6-patch welded quad-mesh sphere', (('origin', 'array', False, 'Center [x,y,z] mm'), ('radius', 'number', True, 'Sphere radius (mm)'), ('subdivisions', 'integer', False, 'Quads per cube-patch edge (2..=64, default 8)'))),
    ('solid.capsule', 'Capsule', 'Create a Z-aligned hemispherical-cap capsule mesh', (('origin', 'array', False, 'Base center [x,y,z] mm'), ('radius', 'number', True, 'Hemisphere & shaft radius (mm)'), ('height', 'number', True, 'Total height along Z (> 2 * radius, mm)'))),
    ('curve.point', 'Curve Point', 'Place a 3D reference point in millimetres', (('p', 'array', True, 'Point [x,y,z] mm'),)),
    ('text.add', 'Text', 'Place a 3D prose or OpenType MATH $TeX$ annotation', (('origin', 'array', False, 'Anchor [x, y, z] mm (defaults to CPlane origin)'), ('size', 'number', False, 'Font size in logical points [6.0, 96.0]'), ('text', 'string', True, 'Label text or inline $TeX$ equation'))),
    ('curve.line', 'Curve Line', 'Create a 3D line segment or directional arrow vector', (('start', 'array', True, 'Start [x,y,z] mm'), ('end', 'array', True, 'End [x,y,z] mm'), ('arrow', 'boolean', False, 'Draw end arrowhead'))),
    ('curve.arrow', 'Arrow', 'Create a 3D line with an end arrowhead', (('start', 'array', True, 'Tail [x,y,z] mm'), ('end', 'array', True, 'Tip [x,y,z] mm'))),
    ('curve.arc', 'Nurbs Curve Arc', 'Create a 3-point rational quadratic NURBS circular arc', (('start', 'array', True, 'Arc start [x,y,z] mm'), ('mid', 'array', True, 'Arc interior point [x,y,z] mm'), ('end', 'array', True, 'Arc end [x,y,z] mm'))),
    ('curve.polyline', 'Curve Polyline', 'Create a multi-segment 3D polyline', (('points', 'array', True, 'Array of [x,y,z] mm'),)),
    ('curve.nurbs', 'Curve', 'Create a clamped or periodic NURBS curve from control points', (('points', 'array', True, 'Control points [[x,y,z], ...] mm'), ('degree', 'integer', False, 'Curve degree (1..=11)'), ('closed', 'boolean', False, 'Periodic closed NURBS curve'))),
    ('curve.close', 'Close Curve', 'Close selected open Polyline or NurbsCurve back to start', ()),
    ('curve.circle', 'Nurbs Curve Circle', 'Create a rational quadratic NURBS circle', (('center', 'array', False, 'Center [x,y,z] mm'), ('radius', 'number', True, 'Radius (mm)'))),
    ('curve.ellipse', 'Nurbs Curve Ellipse', 'Create a rational quadratic NURBS ellipse', (('center', 'array', False, 'Center [x,y,z] mm'), ('rx', 'number', True, 'Semi-major X radius (mm)'), ('ry', 'number', True, 'Semi-minor Y radius (mm)'))),
    ('curve.parabola', 'Nurbs Curve Parabola', 'Create a quadratic NURBS parabola', (('start', 'array', False, 'Start point [x,y,z] mm'), ('span', 'number', False, 'Chord span along +X (mm)'), ('height', 'number', False, 'Apex rise along +Y (mm)'), ('apex', 'array', False, 'Explicit 3D apex [x,y,z] mm'), ('end', 'array', False, 'Explicit 3D end [x,y,z] mm'))),
    ('surface.extrude', 'Extrude Surface', 'Extrude a circular NURBS profile along a 3D vector', (('radius', 'number', False, 'Profile radius (mm)'), ('direction', 'array', True, 'Extrusion vector [dx,dy,dz] mm'))),
    ('surface.wave', 'Wave NURBS Surface', 'Create a smooth bicubic NURBS wave canopy surface', (('origin', 'array', False, 'Center [x,y,z] mm'), ('size', 'number', True, 'Plan span (mm)'), ('amplitude', 'number', True, 'Wave amplitude (mm)'))),
    ('surface.revolve', 'Nurbs Surface Revolve', 'Revolve selected profile curve(s) or parametric arc around an axis', (('origin', 'array', False, 'Axis start or base center [x,y,z] mm'), ('axis_end', 'array', False, 'Axis end [x,y,z] mm (for selected curves)'), ('radius', 'number', False, 'Outer profile radius (mm, when no curve selected)'), ('height', 'number', False, 'Height along Z (mm, when no curve selected)'), ('angle_deg', 'number', False, 'Revolution angle in degrees (0, 360]'))),
    ('surface.loft', 'Nurbs Surface Loft', 'Loft selected curves into an open or closed NURBS surface', (('style', 'string', False, 'smooth | straight | open | closed'), ('degree', 'integer', False, 'V-direction degree (1..=5, default 3)'), ('closed', 'boolean', False, 'Close loft smoothly back to first section'))),
    ('surface.sweep1', 'Nurbs Surface Sweep1', 'Sweep profile curve(s) along a rail curve', ()),
    ('surface.sweep2', 'Nurbs Surface Sweep2', 'Sweep shape curve(s) between two rail curves', ()),
    ('surface.network', 'Nurbs Surface Network', 'Fit a Coons or Gordon NURBS surface to a crossing curve network', ()),
    ('surface.four_points', 'Nurbs Surface 4 Points', 'Create a bilinear NURBS surface patch from 4 corner points', (('p0', 'array', True, 'Corner 1 [x,y,z] mm'), ('p1', 'array', True, 'Corner 2 [x,y,z] mm'), ('p2', 'array', True, 'Corner 3 [x,y,z] mm'), ('p3', 'array', True, 'Corner 4 [x,y,z] mm'))),
    ('element.box', 'Element Box', 'Create a laika_rs::Element carrying a parametric joint outline', (('origin', 'array', False, 'Base center [x,y,z] mm'), ('dx', 'number', True, 'Width along X (mm)'), ('dy', 'number', True, 'Depth along Y (mm)'), ('dz', 'number', True, 'Height along Z (mm)'))),
    ('element.attributes', 'Element Attributes', 'Show or hide child attribute objects under Elements', (('enabled', 'boolean', False, 'Optional on/off toggle'),)),
    ('element.interactions', 'Element Interactions', 'Show or hide Element joint and contact outlines', (('enabled', 'boolean', False, 'Optional on/off toggle'),)),
    ('transform.move', 'Move Selection', 'Translate selected objects by [dx, dy, dz] mm', (('delta', 'array', True, 'Translation [dx,dy,dz] mm'),)),
    ('transform.copy', 'Copy Selection', 'Duplicate selected unlocked objects translated by [dx, dy, dz] mm', (('delta', 'array', True, 'Translation [dx,dy,dz] mm'),)),
    ('transform.rotate', 'Rotate Selection', 'Rotate selected objects around their bounding centroid', (('axis', 'array', False, 'Rotation axis [x,y,z]'), ('angle_deg', 'number', True, 'Angle in degrees'))),
    ('transform.scale', 'Scale Selection', 'Uniformly scale selected objects around their centroid', (('factor', 'number', True, 'Uniform scale factor'),)),
    ('transform.orient3', 'Orient 3 Points', 'Rigidly align selected objects from 3 reference points to 3 target points', (('s0', 'array', True, 'Source origin [x,y,z] mm'), ('s1', 'array', True, 'Source +X point [x,y,z] mm'), ('s2', 'array', True, 'Source XY-plane point [x,y,z] mm'), ('t0', 'array', True, 'Target origin [x,y,z] mm'), ('t1', 'array', True, 'Target +X point [x,y,z] mm'), ('t2', 'array', True, 'Target XY-plane point [x,y,z] mm'))),
    ('transform.delete', 'Delete Selection', 'Remove selected unlocked objects from the document', ()),
    ('gumball.align', 'Gumball Align', 'Set Gumball frame alignment (world | object | cplane)', (('mode', 'string', True, 'world | object | cplane'),)),
    ('gumball.pivot', 'Gumball Pivot', 'Relocate Gumball pivot to [x, y, z] mm', (('point', 'array', True, 'Custom pivot [x,y,z] mm'),)),
    ('gumball.reset', 'Gumball Reset', 'Reset Gumball alignment to World and pivot to centroid', ()),
    ('edit.arrowhead', 'Arrowhead', 'Set None, Start, End, or Both arrowheads on selected curves', (('mode', 'string', True, 'none|start|end|both'),)),
    ('edit.explode', 'Explode', 'Split polylines into lines, BReps/meshes into faces, clouds into points', ()),
    ('edit.trim', 'Trim', 'Trim selected curve or line to normalized sub-interval [t0, t1]', (('t0', 'number', True, 'Normalized start in [0, 1)'), ('t1', 'number', True, 'Normalized end in (0, 1]'))),
    ('edit.extend', 'Extend', 'Extend selected curve or line by distance (mm) or domain interval', (('distance', 'number', False, 'Length added to ends (mm, > 0)'), ('t0', 'number', False, 'Normalized start (<= 0)'), ('t1', 'number', False, 'Normalized end (>= 1)'))),
    ('edit.split', 'Split', 'Split selected curve, surface, or BRep by cutters, plane, or parameter', (('t', 'number', False, 'Normalized split parameter in (0, 1)'), ('origin', 'array', False, 'Cutting plane origin [x,y,z] mm'), ('normal', 'array', False, 'Cutting plane normal [nx,ny,nz]'))),
    ('edit.project', 'Project To Plane', 'Project selected points, curves, and meshes onto XY, YZ, ZX, CPlane, or 3Point', (('plane', 'string', False, 'xy | yz | zx | cplane | 3point'), ('p0', 'array', False, '3-point plane origin [x,y,z] mm'), ('p1', 'array', False, '3-point plane +X [x,y,z] mm'), ('p2', 'array', False, '3-point plane XY [x,y,z] mm'))),
    ('edit.color', 'Object Color', 'Override face or edge colour on selected objects (#RRGGBB, r,g,b, or reset)', (('color', 'string', True, '#RRGGBB | r,g,b | named colour | reset'), ('edge', 'boolean', False, 'true = override edge stroke colour'))),
    ('edit.alpha', 'Object Alpha', 'Override per-object translucency in [0.0, 1.0] or reset', (('alpha', 'string', True, 'Per-object opacity in [0.0, 1.0] or `reset`'),)),
    ('clip.add', 'Clipping Plane', 'Create an active XY, YZ, ZX, Normal, or 3Point clipping plane (<= 6)', (('mode', 'string', False, 'xy | yz | zx | normal | 3point'), ('points', 'array', True, '1..3 world/CPlane points in mm'))),
    ('clip.flip', 'Flip Clipping Plane', 'Flip cut direction of selected or active clipping planes', ()),
    ('clip.toggle', 'Toggle Clipping Plane', 'Toggle clipping planes On/Off or solid section-cap Fill', (('enabled', 'boolean', False, 'Enable or disable clipping planes'), ('fill', 'boolean', False, 'Enable or disable solid section-cut caps'))),
    ('clip.clear', 'Clear Clipping Planes', 'Remove all clipping planes from the document', ()),
    ('group.add', 'Add Group', 'Group selected objects under a Session tree node', (('name', 'string', False, 'Group name (default Group N)'),)),
    ('graph.add_edge', 'Add Edge', 'Connect two selected objects with an edge in Session.graph', (('attribute', 'string', False, 'Optional edge label'),)),
    ('select.all', 'Select All', 'Select all visible unlocked objects', ()),
    ('select.by_id', 'Select By ID', 'Select a single object by its 1-based EntityId', (('id', 'integer', True, '1-based EntityId'),)),
    ('select.by_name', 'Select By Name', 'Select visible unlocked objects matching a name substring', (('query', 'string', True, 'Name substring'),)),
    ('select.small', 'Select Small', 'Select visible unlocked objects with AABB diagonal below threshold', (('max_diag_mm', 'number', True, 'Max AABB diagonal (mm)'),)),
    ('select.lock', 'Lock Selection', 'Lock selected objects against edits (or unlock when false)', (('locked', 'boolean', False, 'Lock or unlock'),)),
    ('select.unlock', 'Unlock All', 'Unlock all locked objects in the document', ()),
    ('select.clear', 'Clear Selection', 'Deselect all objects', ()),
    ('select.mode', 'Selection Mode', 'Set selection granularity (object | edge | face | controls)', (('mode', 'string', True, 'object|edge|face|controls'),)),
    ('select.lasso', 'Select Lasso', 'Arm freehand polygon lasso selection on the viewport', ()),
    ('select.hide', 'Hide Selection', 'Hide selected objects (H shortcut)', ()),
    ('select.show', 'Show Hidden', 'Restore all hidden objects (S shortcut)', ()),
    ('snap.mode', 'Snap', 'Toggle OSnap globally or flip End, Mid, Center, Vertex, Near, Perp', (('mode', 'string', False, 'on|off|end|mid|center|vertex|near|perp'),)),
    ('snap.grid', 'Grid Snap', 'Toggle CPlane grid snap or set grid spacing in mm', (('enabled', 'boolean', False, 'Enable/disable grid snap'), ('step_mm', 'number', False, 'Grid spacing (mm)'))),
    ('layer.panel', 'Layers Panel', 'Toggle, open, close, or expand the hierarchical Layers panel', (('mode', 'string', False, 'toggle|on|off|all'), ('enabled', 'boolean', False, 'Open/close flag'))),
    ('layer.create', 'Create Layer', 'Create and activate a named CAD layer', (('name', 'string', False, 'Layer name'), ('parent_id', 'integer', False, 'Parent LayerId'))),
    ('layer.create_sublayer', 'Create Sublayer', 'Create and activate a nested sublayer under a parent layer', (('parent_id', 'integer', False, 'Parent LayerId'), ('name', 'string', False, 'Sublayer name'))),
    ('layer.rename', 'Rename Layer', 'Rename an existing CAD layer', (('layer_id', 'integer', False, 'Target LayerId'), ('name', 'string', True, 'New name'))),
    ('layer.delete', 'Delete Layer', 'Delete a non-root layer, its sublayers, and its objects', (('layer_id', 'integer', False, 'LayerId'),)),
    ('layer.duplicate', 'Duplicate Layer', 'Duplicate a layer together with its sublayers and objects', (('layer_id', 'integer', False, 'LayerId'),)),
    ('layer.set_visible', 'Set Layer Visibility', "Toggle or set a layer's independent visibility lamp", (('layer_id', 'integer', True, 'LayerId'), ('visible', 'boolean', False, 'Lamp state'))),
    ('layer.set_locked', 'Set Layer Locked', 'Lock or unlock selection and edits on a layer', (('layer_id', 'integer', True, 'LayerId'), ('locked', 'boolean', False, 'Lock state'))),
    ('layer.set_color', 'Set Layer Colour', 'Assign a hex #RRGGBB swatch or restore default clay colour', (('layer_id', 'integer', False, 'LayerId'), ('color', 'string', True, '#RRGGBB or original'))),
    ('layer.set_current', 'Set Current Layer', 'Make a layer active for newly created objects', (('layer_id', 'integer', True, 'LayerId'),)),
    ('view.fit', 'Fit View', 'Frame camera to selected objects or entire scene', ()),
    ('view.standard', 'Standard View', 'Snap camera to Isometric, Top, Front, Right, Back, or Left', (('preset', 'string', True, 'iso | top | front | right | back | left'),)),
    ('view.projection', 'Toggle Projection', 'Switch between Perspective and scale-matched Orthographic', (('orthographic', 'boolean', True, 'true = Ortho, false = Persp'),)),
    ('view.display_mode', 'Display Mode', 'Switch shading (default, flat, shaded, wireframe, arctic, xray, realistic)', (('style', 'string', True, 'default (shaded_edges) | flat | shaded | wireframe | arctic | xray | realistic (rendered)'),)),
    ('view.arctic', 'Arctic Shadows', 'Toggle McNeel Rhino3D-style Arctic GTAO and ground contact shadows', (('enabled', 'boolean', False, 'Optional on/off toggle'),)),
    ('view.shadows', 'Contact Shadows', 'Toggle GTAO and ground contact shadows in any display mode', (('enabled', 'boolean', False, 'Optional on/off toggle'),)),
    ('view.outline', 'Silhouette Outline', 'Toggle black silhouette outlines around solids', (('enabled', 'boolean', False, 'Optional on/off toggle'),)),
    ('view.lighting', 'Surface Lighting', 'Toggle soft two-sided surface shading', (('enabled', 'boolean', False, 'Optional on/off toggle'),)),
    ('view.backfaces', 'Tint Backfaces', 'Toggle contrasting backface shading tint', (('enabled', 'boolean', False, 'Optional on/off toggle'),)),
    ('view.edges', 'Surface Edges', 'Show or hide surface crease and boundary edges', (('enabled', 'boolean', False, 'Optional on/off toggle'),)),
    ('view.names', 'View Names', 'Show or hide 3D object nameplates in the viewport', (('enabled', 'boolean', False, 'Optional on/off toggle'),)),
    ('view.point_size', 'Point Size', 'Set global point and PointCloud radius multiplier', (('size', 'number', True, 'Global point & PointCloud radius multiplier in [0.25, 16.0]'),)),
    ('view.edl', 'PointCloud EDL', 'Set or toggle Eye-Dome Lighting strength in [0.0, 4.0]', (('strength', 'string', False, 'Eye-Dome Lighting strength in [0.0, 4.0], `on`, or `off` (omit to toggle)'),)),
    ('view.opacity', 'Surface Opacity', 'Set solid face translucency in [0.05, 1.0]', (('opacity', 'number', True, 'Surface opacity in [0.05, 1.0]'),)),
    ('view.grid', 'Toggle CPlane Grid', 'Show or hide the finite Rhino3D CPlane construction grid', (('enabled', 'boolean', False, 'Optional on/off toggle'),)),
    ('view.section_plane', 'Section Plane', 'Enable or disable horizontal Z section clipping', (('enabled', 'boolean', True, 'Enable section cut'), ('z_mm', 'number', False, 'Horizontal cut height Z (mm)'))),
    ('view.cplane', 'Construction Plane', 'Set active construction plane (xy, xz, yz)', (('plane', 'string', True, 'xy | xz | yz'),)),
    ('view.screenshot', 'Screenshot', 'Capture the current 3D viewport to PNG or PPM', (('path', 'string', False, 'Output PNG or PPM path'), ('width', 'integer', False, 'Viewport width px (default 1280)'), ('height', 'integer', False, 'Viewport height px (default 720)'))),
    ('measure.distance', 'Measure Distance', 'Compute Euclidean distance in mm and SI metres', (('a', 'array', True, 'First point [x,y,z] mm'), ('b', 'array', True, 'Second point [x,y,z] mm'))),
    ('measure.length', 'Length', 'Compute total arc-length of selected lines, polylines, and NURBS curves', ()),
    ('measure.area', 'Area', 'Compute exact surface area of selected meshes, BReps, NURBS surfaces, and Elements', ()),
    ('measure.volume', 'Measure Volume', 'Compute exact solid volume in SI m^3 and mm^3', ()),
    ('measure.bounding_box', 'Bounding Box', 'Compute world-space AABB dimensions [dx, dy, dz] in mm and SI m', ()),
    ('measure.length_bbox', 'Length BoundingBox', 'Format X, Y, Z world extents of selection in mm', ()),
    ('file.save', 'Save Project', 'Save or download .laika / .session CAD project archive', (('path', 'string', False, 'Output .laika or .session path'),)),
    ('file.open', 'Open File', 'Open .laika, .session, .pb, .pb.gz, .json, .obj, .xyz, or .yaml scene', (('path', 'string', False, 'File path (.laika|.session|.pb|.gz|.json|.obj|.xyz|.yaml)'), ('content', 'string', False, 'Inline UTF-8 or base64 payload'), ('format', 'string', False, 'Format hint (laika|pb|json|obj|xyz)'))),
    ('file.import', 'Import Geometry', 'Import .laika, .pb, .pb.gz, .json, .obj, or .xyz into active layer', (('path', 'string', False, 'File path (.laika|.pb|.gz|.json|.obj|.xyz|.yaml)'), ('content', 'string', False, 'Inline UTF-8 or base64 payload'), ('format', 'string', False, 'Format hint (laika|pb|json|obj|xyz)'))),
    ('file.export_obj', 'Export OBJ', 'Export or download Wavefront .obj mesh', (('path', 'string', False, 'Output .obj path'),)),
    ('doc.undo', 'Undo', 'Restore the previous document snapshot', ()),
    ('doc.redo', 'Redo', 'Reapply an undone document snapshot', ()),
    ('doc.clear', 'Clear Document', 'Remove all objects from the active document', ()),
    ('doc.demo_scene', 'Load Showcase Scene', 'Populate columns, jointed elements, NURBS vault, and annotations', ()),
    ('array.create', 'Instance Array', 'Draw the selected object at a grid, translation list or transform list of placements', (('id', 'integer', False, 'Source object EntityId (default: the selected one)'), ('grid', 'array', False, 'Copies along X, Y, Z [nx, ny, nz]'), ('spacing', 'array', False, 'Grid step [dx, dy, dz] mm'), ('translations', 'array', False, 'Copy offsets [[x,y,z], ...] mm'), ('transforms', 'array', False, 'Copy transforms: 16 column-major numbers each, mm'), ('name', 'string', False, 'Array name'))),
    ('array.convert', 'Convert To Instance Array', 'Replace selected identical copies by one instance array', (('ids', 'array', False, 'EntityIds (default: the selection)'), ('name', 'string', False, 'Array name (convert)'))),
    ('array.explode', 'Explode Instance Array', 'Replace selected instance arrays by plain copies', (('ids', 'array', False, 'EntityIds (default: the selection)'), ('name', 'string', False, 'Array name (convert)'))),
    ('array.copy', 'Instance Copy', "Get or set one copy's transform, colour, visibility or selection", (('id', 'integer', True, 'Instance array EntityId'), ('index', 'integer', True, '0-based copy index'), ('transform', 'array', False, 'New copy transform: 16 column-major numbers, mm'), ('translate', 'array', False, 'Move the copy by [dx, dy, dz] mm (world)'), ('color', 'string', False, 'Copy colour (name, #hex, r,g,b) or `reset`'), ('visible', 'boolean', False, 'Show or hide the copy'), ('select', 'boolean', False, 'Select only this copy'))),
    ('command.run', 'Run Command Line', 'Execute any Laika Viewer command-line string', (('line', 'string', True, 'Command Dock or CLI command line'),)),
)


def static_engine_tools() -> list[dict[str, Any]]:
    """Build MCP `tools/list` descriptors for all 118 CAD commands + `command.run`."""
    tools: list[dict[str, Any]] = []
    for cmd_id, label, summary, params in _RAW_ENGINE_COMMANDS:
        props: dict[str, Any] = {}
        req: list[str] = []
        for pname, ptype, preq, pdesc in params:
            props[pname] = {"type": ptype, "description": pdesc}
            if preq:
                req.append(pname)
        tools.append(
            {
                "name": cmd_id,
                "label": label,
                "summary": summary,
                "description": f"{label} — {summary}",
                "inputSchema": {"type": "object", "properties": props, "required": req},
            }
        )
    return tools


# ---------------------------------------------------------------------------
# Lightweight Dual YAML Reader (`yaml.safe_load` + zero-dependency stdlib)
# ---------------------------------------------------------------------------


def _strip_yaml_comment(line: str) -> str:
    in_single = False
    in_double = False
    i = 0
    n = len(line)
    while i < n:
        ch = line[i]
        if ch == "'" and not in_double:
            if in_single and i + 1 < n and line[i + 1] == "'":
                i += 2
                continue
            in_single = not in_single
        elif ch == '"' and not in_single:
            if in_double and i > 0 and line[i - 1] == "\\":
                i += 1
                continue
            in_double = not in_double
        elif ch == "#" and not in_single and not in_double:
            if i == 0 or line[i - 1].isspace():
                return line[:i].rstrip()
        i += 1
    return line.rstrip()


def _split_top_level(text: str, sep: str) -> list[str]:
    parts: list[str] = []
    buf: list[str] = []
    in_single = False
    in_double = False
    depth = 0
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == "'" and not in_double:
            if in_single and i + 1 < n and text[i + 1] == "'":
                buf.append("''")
                i += 2
                continue
            in_single = not in_single
        elif ch == '"' and not in_single:
            if in_double and i > 0 and text[i - 1] == "\\":
                buf.append(ch)
                i += 1
                continue
            in_double = not in_double
        elif not in_single and not in_double:
            if ch in "[{":
                depth += 1
            elif ch in "]}" and depth > 0:
                depth -= 1
            elif ch == sep and depth == 0:
                parts.append("".join(buf).strip())
                buf = []
                i += 1
                continue
        buf.append(ch)
        i += 1
    parts.append("".join(buf).strip())
    return parts


def _find_colon(text: str) -> int:
    in_single = False
    in_double = False
    depth = 0
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == "'" and not in_double:
            if in_single and i + 1 < n and text[i + 1] == "'":
                i += 2
                continue
            in_single = not in_single
        elif ch == '"' and not in_single:
            if in_double and i > 0 and text[i - 1] == "\\":
                i += 1
                continue
            in_double = not in_double
        elif not in_single and not in_double:
            if ch in "[{":
                depth += 1
            elif ch in "]}" and depth > 0:
                depth -= 1
            elif ch == ":" and depth == 0:
                if i + 1 == n or text[i + 1].isspace():
                    return i
        i += 1
    return -1


def _parse_scalar(raw: str) -> Any:
    s = raw.strip()
    if not s or s in ("~", "null", "Null", "NULL"):
        return None
    if len(s) >= 2 and s[0] == "'" and s[-1] == "'":
        return s[1:-1].replace("''", "'")
    if len(s) >= 2 and s[0] == '"' and s[-1] == '"':
        inner = s[1:-1]
        return inner.replace('\\"', '"').replace("\\n", "\n").replace("\\\\", "\\")
    if s.startswith("[") and s.endswith("]"):
        body = s[1:-1].strip()
        if not body:
            return []
        return [_parse_scalar(item) for item in _split_top_level(body, ",") if item != ""]
    if s.startswith("{") and s.endswith("}"):
        body = s[1:-1].strip()
        if not body:
            return {}
        out: dict[str, Any] = {}
        for pair in _split_top_level(body, ","):
            if not pair:
                continue
            cidx = _find_colon(pair)
            if cidx != -1:
                k = str(_parse_scalar(pair[:cidx]))
                out[k] = _parse_scalar(pair[cidx + 1 :])
        return out
    low = s.lower()
    if low == "true":
        return True
    if low == "false":
        return False
    try:
        if "." not in s and "e" not in low:
            return int(s)
        return float(s)
    except ValueError:
        return s


def _flow_depth_delta(text: str) -> int:
    in_single = False
    in_double = False
    delta = 0
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == "'" and not in_double:
            if in_single and i + 1 < n and text[i + 1] == "'":
                i += 2
                continue
            in_single = not in_single
        elif ch == '"' and not in_single:
            if in_double and i > 0 and text[i - 1] == "\\":
                i += 1
                continue
            in_double = not in_double
        elif not in_single and not in_double:
            if ch in "[{":
                delta += 1
            elif ch in "]}":
                delta -= 1
        i += 1
    return delta


def _parse_yaml_stdlib(text: str) -> Any:
    raw_lines = text.splitlines()
    cleaned: list[tuple[int, str]] = []
    i = 0
    n = len(raw_lines)
    while i < n:
        raw = raw_lines[i]
        stripped_comment = _strip_yaml_comment(raw)
        if not stripped_comment.strip():
            i += 1
            continue
        indent = len(raw) - len(raw.lstrip(" "))
        content = stripped_comment.strip()
        # Join multi-line flow collections (`{ ... [` across lines)
        flow_balance = _flow_depth_delta(content)
        while flow_balance > 0 and i + 1 < n:
            i += 1
            cont = _strip_yaml_comment(raw_lines[i]).strip()
            if cont:
                content = f"{content} {cont}"
                flow_balance += _flow_depth_delta(cont)
        # Handle literal/folded block scalars (`key: |` or `key: >`)
        cidx = _find_colon(content)
        if cidx != -1 and content[cidx + 1 :].strip() in ("|", "|-", ">", ">-"):
            key_part = content[:cidx]
            block_lines: list[str] = []
            i += 1
            block_indent: int | None = None
            while i < n:
                nxt = raw_lines[i]
                if not nxt.strip():
                    block_lines.append("")
                    i += 1
                    continue
                nxt_indent = len(nxt) - len(nxt.lstrip(" "))
                if nxt_indent <= indent:
                    break
                if block_indent is None:
                    block_indent = nxt_indent
                block_lines.append(nxt[block_indent:])
                i += 1
            joined = "\n".join(block_lines).rstrip("\n")
            escaped = joined.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")
            cleaned.append((indent, f'{key_part}: "{escaped}"'))
            continue
        cleaned.append((indent, content))
        i += 1

    def parse_block(idx: int, min_indent: int) -> tuple[Any, int]:
        if idx >= len(cleaned):
            return {}, idx
        first_indent, first_text = cleaned[idx]
        if first_indent < min_indent:
            return {}, idx

        if first_text == "-" or first_text.startswith("- "):
            items: list[Any] = []
            cur = idx
            seq_indent = first_indent
            while cur < len(cleaned):
                ind, txt = cleaned[cur]
                if ind < seq_indent or not (txt == "-" or txt.startswith("- ")):
                    break
                if ind > seq_indent:
                    break
                after_dash = txt[1:].strip()
                cur += 1
                if not after_dash:
                    child, cur = parse_block(cur, seq_indent + 1)
                    items.append(child)
                else:
                    cidx = _find_colon(after_dash)
                    if cidx != -1 and not (after_dash.startswith("{") or after_dash.startswith("[")):
                        item_dict: dict[str, Any] = {}
                        k = str(_parse_scalar(after_dash[:cidx]))
                        v_raw = after_dash[cidx + 1 :].strip()
                        if v_raw:
                            item_dict[k] = _parse_scalar(v_raw)
                        elif cur < len(cleaned) and cleaned[cur][0] > seq_indent:
                            val, cur = parse_block(cur, cleaned[cur][0])
                            item_dict[k] = val
                        else:
                            item_dict[k] = None
                        if cur < len(cleaned) and cleaned[cur][0] > seq_indent:
                            extra, cur = parse_block(cur, cleaned[cur][0])
                            if isinstance(extra, dict):
                                item_dict.update(extra)
                        items.append(item_dict)
                    else:
                        items.append(_parse_scalar(after_dash))
            return items, cur

        mapping: dict[str, Any] = {}
        cur = idx
        map_indent = first_indent
        while cur < len(cleaned):
            ind, txt = cleaned[cur]
            if ind < map_indent or txt == "-" or txt.startswith("- "):
                break
            if ind > map_indent:
                cur += 1
                continue
            cidx = _find_colon(txt)
            if cidx == -1:
                cur += 1
                continue
            k = str(_parse_scalar(txt[:cidx]))
            v_raw = txt[cidx + 1 :].strip()
            cur += 1
            if v_raw:
                mapping[k] = _parse_scalar(v_raw)
            elif cur < len(cleaned) and cleaned[cur][0] > map_indent:
                child, cur = parse_block(cur, cleaned[cur][0])
                mapping[k] = child
            else:
                mapping[k] = None
        return mapping, cur

    parsed, _ = parse_block(0, 0)
    return parsed


def load_yaml(text: str, *, force_stdlib: bool = False) -> Any:
    """Parse YAML via `yaml.safe_load` when installed, or the zero-dependency stdlib reader."""
    if _pyyaml is not None and not force_stdlib:
        loaded = _pyyaml.safe_load(text)
        return loaded if loaded is not None else {}
    return _parse_yaml_stdlib(text)


# ---------------------------------------------------------------------------
# Family 3: Stage Mathematical Presentation Decks
# ---------------------------------------------------------------------------


def _inspect_chapter_file(chapter_path: pathlib.Path, *, force_stdlib: bool = False) -> dict[str, Any]:
    raw = load_yaml(chapter_path.read_text(encoding="utf-8"), force_stdlib=force_stdlib)
    data = raw if isinstance(raw, dict) else {}
    slides_raw = data.get("slides") or []
    slides: list[dict[str, Any]] = []
    total_steps = 0
    images: list[str] = []

    for slide in slides_raw if isinstance(slides_raw, list) else []:
        if not isinstance(slide, dict):
            continue
        steps_raw = slide.get("steps") or []
        step_summaries: list[dict[str, Any]] = []
        for step in steps_raw if isinstance(steps_raw, list) else []:
            if not isinstance(step, dict):
                continue
            total_steps += 1
            img = step.get("image")
            if isinstance(img, str):
                images.append(img)
            elif isinstance(img, dict) and isinstance(img.get("src"), str):
                images.append(img["src"])
            step_summaries.append(
                {
                    "say": step.get("say", ""),
                    "keys": [k for k in step.keys() if k != "say"],
                }
            )
        slides.append(
            {
                "title": slide.get("title", ""),
                "step_count": len(step_summaries),
                "steps": step_summaries,
            }
        )

    blocks_raw = data.get("blocks")
    points_raw = data.get("points")
    return {
        "file": chapter_path.name,
        "title": data.get("title") or chapter_path.stem,
        "has_net": "net" in data,
        "points_count": len(points_raw) if isinstance(points_raw, dict) else 0,
        "blocks": sorted(blocks_raw.keys()) if isinstance(blocks_raw, dict) else [],
        "slide_count": len(slides),
        "step_count": total_steps,
        "images": images,
        "slides": slides,
    }


def list_stage_decks(*, force_stdlib: bool = False) -> dict[str, Any]:
    """List all Stage mathematical presentation decks in `laika_viewer/examples/stage/`."""
    decks: list[dict[str, Any]] = []
    if STAGE_EXAMPLES_DIR.is_dir():
        for idx_path in sorted(STAGE_EXAMPLES_DIR.glob("*/index.yaml")):
            deck_dir = idx_path.parent
            slug = deck_dir.name
            idx = load_yaml(idx_path.read_text(encoding="utf-8"), force_stdlib=force_stdlib)
            meta = idx if isinstance(idx, dict) else {}
            chapters_list = [str(c) for c in (meta.get("chapters") or [])]
            slide_total = 0
            step_total = 0
            for ch_rel in chapters_list:
                ch_path = deck_dir / ch_rel
                if ch_path.is_file():
                    ch_info = _inspect_chapter_file(ch_path, force_stdlib=force_stdlib)
                    slide_total += ch_info["slide_count"]
                    step_total += ch_info["step_count"]
            decks.append(
                {
                    "slug": slug,
                    "name": meta.get("name") or meta.get("title") or slug,
                    "theme": meta.get("theme", "light"),
                    "chapter_count": len(chapters_list),
                    "chapters": chapters_list,
                    "slide_count": slide_total,
                    "step_count": step_total,
                    "path": f"laika_viewer/examples/stage/{slug}/index.yaml",
                    "live_url": f"https://petrasvestartas.github.io/laika/?stage={slug}",
                }
            )
    return {"count": len(decks), "decks": decks}


def inspect_stage_deck(
    deck: str,
    chapter: str | int | None = None,
    *,
    force_stdlib: bool = False,
) -> dict[str, Any]:
    """Inspect a single Stage deck's `index.yaml` and chapter/slide/step structure."""
    slug = deck.strip().strip("/")
    deck_dir = STAGE_EXAMPLES_DIR / slug
    idx_path = deck_dir / "index.yaml"
    if not idx_path.is_file():
        raise ViewerOpError("not_found", f"Stage deck `{slug}` not found at {idx_path}")

    raw_idx = load_yaml(idx_path.read_text(encoding="utf-8"), force_stdlib=force_stdlib)
    meta = raw_idx if isinstance(raw_idx, dict) else {}
    chapter_files = [str(c) for c in (meta.get("chapters") or [])]

    selected_files = chapter_files
    if chapter is not None:
        if isinstance(chapter, int) or (isinstance(chapter, str) and chapter.isdigit()):
            c_idx = int(chapter) - 1
            if c_idx < 0 or c_idx >= len(chapter_files):
                raise ViewerOpError(
                    "out_of_bounds",
                    f"chapter index {chapter} out of range 1..{len(chapter_files)}",
                )
            selected_files = [chapter_files[c_idx]]
        else:
            q = str(chapter).strip()
            matched = [f for f in chapter_files if f == q or pathlib.Path(f).stem == q]
            if not matched:
                raise ViewerOpError("not_found", f"chapter `{q}` not found in `{slug}`")
            selected_files = matched

    chapters = [
        _inspect_chapter_file(deck_dir / ch_file, force_stdlib=force_stdlib)
        for ch_file in selected_files
    ]
    return {
        "slug": slug,
        "name": meta.get("name") or meta.get("title") or slug,
        "theme": meta.get("theme", "light"),
        "chapter_count": len(chapter_files),
        "chapters": chapters,
        "slide_count": sum(c["slide_count"] for c in chapters),
        "step_count": sum(c["step_count"] for c in chapters),
        "path": f"laika_viewer/examples/stage/{slug}/index.yaml",
    }


def _detect_host_triple() -> str:
    proc = subprocess.run(["rustc", "-vV"], capture_output=True, text=True, check=False)
    for line in proc.stdout.splitlines():
        if line.startswith("host: "):
            return line.split("host: ", 1)[1].strip()
    return "x86_64-unknown-linux-gnu"


def verify_stage_decks(
    test_filter: str = "decks_rest_cleanly_at_every_step",
    *,
    offline_only: bool = False,
) -> dict[str, Any]:
    """Validate all Stage YAML decks statically, plus `laika-viewer-stage` layout/overlap tests."""
    listing = list_stage_decks()
    errors: list[str] = []
    for d in listing["decks"]:
        slug = d["slug"]
        deck_dir = STAGE_EXAMPLES_DIR / slug
        if d["chapter_count"] == 0:
            errors.append(f"{slug}: index.yaml has no chapters")
        for ch_rel in d["chapters"]:
            ch_path = deck_dir / ch_rel
            if not ch_path.is_file():
                errors.append(f"{slug}: missing chapter file `{ch_rel}`")
                continue
            ch_info = _inspect_chapter_file(ch_path)
            if ch_info["slide_count"] == 0 or ch_info["step_count"] == 0:
                errors.append(f"{slug}/{ch_rel}: empty slides or steps")
            for img_rel in ch_info["images"]:
                if not (deck_dir / img_rel).is_file():
                    errors.append(f"{slug}/{ch_rel}: missing image `{img_rel}`")

    if errors:
        raise ViewerOpError("stage_verify_failed", "; ".join(errors))

    cargo_output = ""
    if not offline_only:
        host = _detect_host_triple()
        proc = subprocess.run(
            [
                "cargo",
                "test",
                "--manifest-path",
                str(VIEWER_ROOT / "Cargo.toml"),
                "-p",
                "laika-viewer-stage",
                "--target",
                host,
                "--lib",
                test_filter,
            ],
            capture_output=True,
            text=True,
            check=False,
            env=os.environ.copy(),
        )
        if proc.returncode != 0:
            detail = (proc.stderr or proc.stdout or f"cargo test exited {proc.returncode}").strip()
            raise ViewerOpError("stage_verify_failed", detail)
        cargo_output = proc.stdout.strip()

    return {
        "ok": True,
        "deck_count": listing["count"],
        "test_filter": test_filter,
        "offline_only": offline_only,
        "stdout": cargo_output,
    }


# ---------------------------------------------------------------------------
# Family 4: 13-Stage Cumulative Course, Architecture Audit & Skills
# ---------------------------------------------------------------------------

_ALL_CRATE_DIRS: tuple[str, ...] = (
    "crates/model",
    "crates/geometry",
    "crates/mesh",
    "crates/render",
    "crates/doc",
    "crates/io",
    "crates/engine",
    "crates/ui-egui",
    "apps/laika-viewer",
    "crates/mcp",
    "apps/laika-viewer-cli",
    "crates/stage",
)

_STAGE_TABLE: tuple[tuple[int, str, str, str, int], ...] = (
    (1, "01-model", "L0", "docs/journey/tutorial-one-model.md", 1),
    (2, "02-geometry", "L1", "docs/journey/tutorial-two-geometry.md", 2),
    (3, "03-mesh", "L1", "docs/journey/tutorial-three-mesh.md", 3),
    (4, "04-render-passes", "L1", "docs/journey/tutorial-four-render.md", 4),
    (5, "05-render-picking", "L1", "docs/journey/tutorial-five-picking.md", 4),
    (6, "06-document", "L3", "docs/journey/tutorial-six-document.md", 5),
    (7, "07-formats", "L4", "docs/journey/tutorial-seven-formats.md", 6),
    (8, "08-commands", "L5", "docs/journey/tutorial-eight-commands.md", 7),
    (9, "09-ui-egui", "L6", "docs/journey/tutorial-nine-ui.md", 9),
    (10, "10-mcp", "L6", "docs/journey/tutorial-ten-mcp.md", 10),
    (11, "11-cli", "apps", "docs/journey/tutorial-eleven-cli.md", 11),
    (12, "12-stage", "L6", "docs/journey/tutorial-thirteen-stage.md", 12),
    (13, "13-web-stage-complete", "web", "docs/journey/tutorial-twelve-web.md", 12),
)


def _parse_tutorial_markdown(tut_rel: str) -> dict[str, Any]:
    path = VIEWER_ROOT / tut_rel
    if not path.is_file():
        return {"title": tut_rel, "goal": "", "steps": []}
    lines = path.read_text(encoding="utf-8").splitlines()
    title = ""
    goal_lines: list[str] = []
    section = ""
    steps: list[dict[str, Any]] = []
    current_step: dict[str, Any] | None = None

    for line in lines:
        if line.startswith("# ") and not title:
            title = line[2:].strip()
            continue
        if line.startswith("## "):
            section = line[3:].strip()
            current_step = None
            continue
        if section == "Goal" and line.strip():
            goal_lines.append(line.strip())
        if section == "Build" and line.startswith("### Step "):
            current_step = {"heading": line[4:].strip(), "owned_file": None, "line_count": 0}
            steps.append(current_step)
            continue
        stripped = line.strip()
        if section == "Build" and stripped.startswith('--8<-- "') and stripped.endswith('"'):
            spec = stripped[len('--8<-- "') : -1]
            if spec.startswith("laika_viewer/") and ":" not in spec:
                rel_file = spec[len("laika_viewer/") :]
                fpath = VIEWER_ROOT / rel_file
                lcount = len(fpath.read_text(encoding="utf-8").splitlines()) if fpath.is_file() else 0
                if current_step is not None and current_step["owned_file"] is None:
                    current_step["owned_file"] = rel_file
                    current_step["line_count"] = lcount

    return {
        "title": title or tut_rel,
        "goal": " ".join(goal_lines),
        "steps": steps,
    }


def _stage_verify_commands(num: int) -> list[str]:
    cmds = [
        "cargo clippy --workspace --all-targets --target x86_64-unknown-linux-gnu -- -D warnings",
        "cargo test --workspace --target x86_64-unknown-linux-gnu",
        "cargo check --workspace --target wasm32-unknown-unknown",
    ]
    if num == 13:
        cmds.append("trunk build")
    return cmds


def list_course_stages() -> dict[str, Any]:
    """Return metadata for all 13 cumulative viewer stages (`01-model` .. `13-web-stage-complete`)."""
    stages: list[dict[str, Any]] = []
    prev_n = 0
    for num, slug, layer, tut_rel, n_dirs in _STAGE_TABLE:
        parsed = _parse_tutorial_markdown(tut_rel)
        cumulative = list(_ALL_CRATE_DIRS[:n_dirs]) + (["."] if num == 13 else [])
        added = list(_ALL_CRATE_DIRS[prev_n:n_dirs])
        if not added:
            added = ["crates/render"] if num == 5 else ["."]
        prev_n = n_dirs
        owned_files = [s["owned_file"] for s in parsed["steps"] if s["owned_file"]]
        stages.append(
            {
                "number": num,
                "slug": slug,
                "layer": layer,
                "title": parsed["title"],
                "crates": added,
                "cumulative_crates": cumulative,
                "tutorial_path": f"laika_viewer/{tut_rel}",
                "step_count": len(parsed["steps"]),
                "owned_files": owned_files,
                "verify_commands": _stage_verify_commands(num),
            }
        )
    return {"count": len(stages), "stages": stages}


def get_course_stage(stage: int | str) -> dict[str, Any]:
    """Inspect one of the 13 viewer stages by stage number (`1..13`) or slug (`01-model`, ...)."""
    query = str(stage).strip().lower()
    matched_row: tuple[int, str, str, str, int] | None = None
    for row in _STAGE_TABLE:
        num, slug, _, _, _ = row
        short_slug = slug.split("-", 1)[1] if "-" in slug else slug
        if query in (str(num), f"{num:02d}", slug, short_slug):
            matched_row = row
            break
    if matched_row is None:
        raise ViewerOpError("not_found", f"unknown course stage `{stage}` (expected 1..13 or slug)")

    num, slug, layer, tut_rel, n_dirs = matched_row
    parsed = _parse_tutorial_markdown(tut_rel)
    cumulative = list(_ALL_CRATE_DIRS[:n_dirs]) + (["."] if num == 13 else [])
    return {
        "number": num,
        "slug": slug,
        "layer": layer,
        "title": parsed["title"],
        "goal": parsed["goal"],
        "crates": cumulative,
        "tutorial_path": f"laika_viewer/{tut_rel}",
        "step_count": len(parsed["steps"]),
        "steps": parsed["steps"],
        "verify_commands": _stage_verify_commands(num),
    }


def audit_viewer_architecture(max_file_lines: int = 280) -> dict[str, Any]:
    """Static architecture audit checking `<= max_file_lines`, `--8<--` single ownership, and `L0..L6` DAG."""
    expected: set[str] = {
        ".cargo/config.toml",
        "AGENTS.md",
        "ATTRIBUTION.md",
        "Cargo.toml",
        "Trunk.toml",
        "index.html",
    }
    for top in ("src", "crates", "apps"):
        top_dir = VIEWER_ROOT / top
        if not top_dir.is_dir():
            continue
        for p in top_dir.rglob("*"):
            if p.is_file() and p.suffix in (".rs", ".wgsl", ".toml", ".html"):
                expected.add(p.relative_to(VIEWER_ROOT).as_posix())

    violations: list[str] = []
    for rel in sorted(expected):
        fpath = VIEWER_ROOT / rel
        if not fpath.is_file():
            violations.append(f"missing expected file `{rel}`")
            continue
        line_count = len(fpath.read_text(encoding="utf-8").splitlines())
        if line_count > max_file_lines:
            violations.append(f"{rel} is {line_count} lines (exceeds {max_file_lines}-line cap)")

    full_owners: dict[str, list[str]] = {}
    for _, _, _, tut_rel, _ in _STAGE_TABLE:
        tpath = VIEWER_ROOT / tut_rel
        if not tpath.is_file():
            violations.append(f"missing tutorial `{tut_rel}`")
            continue
        in_build = False
        step_count = 0
        full_in_build = 0
        for line in tpath.read_text(encoding="utf-8").splitlines():
            if line.startswith("## "):
                in_build = line[3:].strip() == "Build"
            if in_build and line.startswith("### Step "):
                step_count += 1
            stripped = line.strip()
            if stripped.startswith('--8<-- "') and stripped.endswith('"'):
                spec = stripped[len('--8<-- "') : -1]
                if not spec.startswith("laika_viewer/"):
                    violations.append(f"{tut_rel}: snippet `{spec}` must start with laika_viewer/")
                    continue
                inner = spec[len("laika_viewer/") :]
                parts = inner.split(":")
                file_rel = parts[0]
                target = VIEWER_ROOT / file_rel
                if not target.is_file():
                    violations.append(f"{tut_rel}: missing snippet target `{file_rel}`")
                    continue
                if len(parts) == 1:
                    full_owners.setdefault(file_rel, []).append(tut_rel)
                    if in_build:
                        full_in_build += 1
        if step_count != full_in_build:
            violations.append(
                f"{tut_rel}: {step_count} `### Step` headings != {full_in_build} full-file Build snippets"
            )

    for rel in sorted(expected):
        owners = full_owners.get(rel, [])
        if not owners:
            violations.append(f"production file `{rel}` missing from Tutorials 1..13")
        elif len(owners) > 1:
            violations.append(f"file `{rel}` duplicated across {owners}")

    dag_rules: tuple[tuple[str, tuple[str, ...]], ...] = (
        ("crates/model/Cargo.toml", ("laika_rs", "wgpu", "egui", "eframe", "winit", "rfd", "laika-viewer-")),
        ("crates/geometry/Cargo.toml", ("wgpu", "egui", "eframe", "winit", "rfd", "laika-viewer-mesh", "laika-viewer-render", "laika-viewer-doc", "laika-viewer-io", "laika-viewer-engine", "laika-viewer-ui")),
        ("crates/mesh/Cargo.toml", ("wgpu", "egui", "eframe", "winit", "rfd", "laika-viewer-geometry", "laika-viewer-render", "laika-viewer-doc")),
        ("crates/render/Cargo.toml", ("egui", "eframe", "winit", "rfd", "laika-viewer-doc", "laika-viewer-io", "laika-viewer-engine", "laika-viewer-ui")),
        ("crates/doc/Cargo.toml", ("egui", "eframe", "winit", "rfd", "laika-viewer-io", "laika-viewer-engine", "laika-viewer-ui")),
        ("crates/io/Cargo.toml", ("egui", "eframe", "winit", "rfd", "laika-viewer-engine", "laika-viewer-ui")),
        ("crates/engine/Cargo.toml", ("egui", "eframe", "winit", "rfd", "laika-viewer-ui", "laika-viewer-mcp")),
    )
    for manifest_rel, forbidden in dag_rules:
        mpath = VIEWER_ROOT / manifest_rel
        if not mpath.is_file():
            continue
        content = mpath.read_text(encoding="utf-8")
        after_deps = content.split("[dependencies]", 1)[1] if "[dependencies]" in content else ""
        deps_section = after_deps.split("\n[", 1)[0]
        for bad in forbidden:
            if bad in deps_section:
                violations.append(f"{manifest_rel} violates L0..L6 boundary by referencing `{bad}`")

    return {
        "ok": len(violations) == 0,
        "max_file_lines": max_file_lines,
        "checked_files": len(expected),
        "tutorial_count": len(_STAGE_TABLE),
        "violations": violations,
    }


def _parse_frontmatter(text: str) -> dict[str, str]:
    lines = text.splitlines()
    if not lines or lines[0].strip() != "---":
        return {}
    meta: dict[str, str] = {}
    for line in lines[1:]:
        if line.strip() == "---":
            break
        if ":" in line:
            k, v = line.split(":", 1)
            meta[k.strip()] = v.strip().strip("'\"")
    return meta


def list_repo_skills() -> dict[str, Any]:
    """List all `.claude/skills` and `.agents/skills` runbooks with byte-for-byte mirror status."""
    claude_dir = LAIKA_ROOT / ".claude" / "skills"
    agents_dir = LAIKA_ROOT / ".agents" / "skills"
    names: set[str] = set()
    if claude_dir.is_dir():
        for p in claude_dir.glob("*/SKILL.md"):
            names.add(p.parent.name)
    if agents_dir.is_dir():
        for p in agents_dir.glob("*/SKILL.md"):
            names.add(p.parent.name)

    skills: list[dict[str, Any]] = []
    mirrored_all = True
    for sname in sorted(names):
        c_file = claude_dir / sname / "SKILL.md"
        a_file = agents_dir / sname / "SKILL.md"
        c_bytes = c_file.read_bytes() if c_file.is_file() else None
        a_bytes = a_file.read_bytes() if a_file.is_file() else None
        mirrored = (
            c_bytes is not None
            and a_bytes is not None
            and not c_file.is_symlink()
            and not a_file.is_symlink()
            and c_bytes == a_bytes
        )
        if not mirrored:
            mirrored_all = False
        raw_text = (c_bytes or a_bytes or b"").decode("utf-8", errors="replace")
        fm = _parse_frontmatter(raw_text)
        skills.append(
            {
                "name": fm.get("name", sname),
                "folder": sname,
                "description": fm.get("description", ""),
                "argument_hint": fm.get("argument-hint", ""),
                "claude_path": f".claude/skills/{sname}/SKILL.md" if c_bytes is not None else None,
                "agents_path": f".agents/skills/{sname}/SKILL.md" if a_bytes is not None else None,
                "mirrored": mirrored,
            }
        )

    return {
        "count": len(skills),
        "mirrored_all": mirrored_all and len(skills) > 0,
        "skills": skills,
    }
