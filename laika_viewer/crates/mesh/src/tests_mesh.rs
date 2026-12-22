//! Unit, boundary, and memory-footprint tests for `laika-viewer-mesh` (`BRep`, GPU `NurbsSurface`
//! & `NurbsCurve` span tables, polygonal `Mesh` crease welding, `PointCloud` LOD, and `NaN` guards).

use crate::cloud_ext::push_point_cloud;
use crate::curves::push_point;
use crate::extract::{DisplayBatch, ExtractLimits, extract_geometry};
use crate::octahedral::{NO_NORMAL, OCT_NORMAL_UNLIT, oct32_decode};
use laika_rs::{BRep, Geometry, Line, Mesh, Point, PointCloud, Primitives, Vector};
use std::rc::Rc;

#[test]
fn brep_box_extracts_twelve_triangles_and_twelve_sharp_creases_without_diagonals() {
    let brep = Geometry::BRep(Rc::new(BRep::create_box(120.0, 240.0, 600.0)));
    let lim = ExtractLimits::default();
    let b = extract_geometry(&brep, 0, [0.84, 0.74, 0.60, 1.0], [0.12; 4], lim).unwrap();
    assert_eq!((b.indices.len(), b.strokes.len()), (36, 12));
    for v in &b.vertices {
        let n = oct32_decode(v.normal).unwrap();
        assert!(n[0].abs().max(n[1].abs()).max(n[2].abs()) > 0.999);
    }
}

#[test]
fn brep_cylinder_and_nurbs_wave_surface_preserve_analytic_normals_and_clean_borders() {
    let cyl = Geometry::BRep(Rc::new(BRep::create_cylinder(100.0, 300.0)));
    let lim = ExtractLimits::default();
    let cb = extract_geometry(&cyl, 0, [0.84, 0.74, 0.60, 1.0], [0.12; 4], lim).unwrap();
    assert!(
        cb.indices.len() >= 96
            && cb
                .strokes
                .iter()
                .all(|s| (s.p0[2] - s.p1[2]).abs() < 1.0e-3)
    );

    let wave = Geometry::NurbsSurface(Rc::new(Primitives::wave_surface(400.0, 45.0)));
    let wb = extract_geometry(&wave, 1, [0.52, 0.68, 0.78, 1.0], [0.12; 4], lim).unwrap();
    assert!(wb.vertices.is_empty() && wb.indices.is_empty() && wb.strokes.is_empty());
    assert!(wb.nurbs.total_surf_quads >= 576 && !wb.nurbs.curves.is_empty());
    let (_, nrm) = wb.nurbs.eval_surface_span(&wb.nurbs.surfaces[0], 1, 1);
    assert!((nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2] - 1.0).abs() < 1.0e-4);
}

#[test]
fn open_multi_face_brep_suppresses_smooth_seams_while_keeping_sharp_creases() {
    let mut open_cyl = BRep::create_cylinder(120.0, 300.0);
    open_cyl.m_solids.clear();
    let b = extract_geometry(
        &Geometry::BRep(Rc::new(open_cyl)),
        0,
        [0.8; 4],
        [0.1; 4],
        ExtractLimits::default(),
    )
    .unwrap();
    assert!(b.strokes.iter().all(|s| (s.p0[2] - s.p1[2]).abs() < 1.0e-3));
}

#[test]
fn nurbs_surface_and_curved_vault_mesh_emit_only_outer_and_hole_boundaries() {
    let (lim, col, ink) = (ExtractLimits::default(), [0.58, 0.69, 0.90, 1.0], [0.1; 4]);
    let ext = |g: &Geometry| extract_geometry(g, 0, col, ink, lim).unwrap();
    let w = Primitives::wave_surface(400.0, 60.0);
    let wb = ext(&Geometry::NurbsSurface(Rc::new(w)));
    assert!(wb.vertices.is_empty() && wb.strokes.is_empty() && !wb.nurbs.surfaces.is_empty());
    let on_b = |p: [f32; 3]| {
        [p[0], 400.0 - p[0], p[1], 400.0 - p[1]]
            .into_iter()
            .any(|d| d.abs() < 0.5)
    };
    assert!(!wb.nurbs.curves.is_empty());
    for sp in &wb.nurbs.curves {
        let (p0, p1) = (
            wb.nurbs.eval_curve_span(sp, 0),
            wb.nurbs.eval_curve_span(sp, sp.seg_count),
        );
        assert!(on_b(p0) && on_b(p1));
    }
    let circle = Primitives::circle(0.0, 0.0, 0.0, 120.0);
    let cb = ext(&Geometry::NurbsCurve(Rc::new(circle)));
    assert!(cb.strokes.is_empty() && !cb.nurbs.curves.is_empty());
    for sp in &cb.nurbs.curves {
        for k in 0..=sp.seg_count {
            let p = cb.nurbs.eval_curve_span(sp, k);
            assert!(((p[0] * p[0] + p[1] * p[1]).sqrt() - 120.0).abs() < 0.05);
        }
    }
    let pts: Vec<Point> = (0..49)
        .map(|k| {
            let x = (k / 7) as f64 * 100.0 - 300.0;
            let y = (k % 7) as f64 * 100.0 - 300.0;
            Point::new(x, y, 220.0 - 0.0022 * (x * x + y * y))
        })
        .collect();
    // 6 x 6 faces over 7 x 7 points, with the middle 2 x 2 faces left open.
    let mut faces: Vec<Vec<usize>> = Vec::new();
    for row in 0..6 {
        for col in 0..6 {
            let in_hole = (2..4).contains(&row) && (2..4).contains(&col);
            if !in_hole {
                let a = row * 7 + col;
                faces.push(vec![a, a + 7, a + 8, a + 1]);
            }
        }
    }
    let vault = Mesh::from_vertices_and_faces(pts, faces);
    assert_eq!(ext(&Geometry::Mesh(Rc::new(vault))).strokes.len(), 32);
    let cube = Mesh::create_box(100.0, 100.0, 100.0);
    assert_eq!(ext(&Geometry::Mesh(Rc::new(cube))).strokes.len(), 12);
}

#[test]
fn point_cloud_encodes_negative_spacing_and_lod_point_ids_while_cad_point_is_positive() {
    let s = 100.0 / 9.0;
    let pts: Vec<Point> = (0..100)
        .map(|k| Point::new(f64::from(k % 10) * s, f64::from(k / 10) * s, 0.0))
        .collect();
    let z = Vector::new(0.0, 0.0, 0.0);
    let mut cloud = PointCloud::new(pts.clone(), vec![z; 100], vec![]);
    let [mut b0, mut b1, mut bp] = core::array::from_fn(|_| DisplayBatch::default());
    push_point_cloud(&mut b0, &cloud, 0, [0.8; 4], ExtractLimits::default()).unwrap();
    assert_eq!(
        (b0.markers.len(), b0.markers[0].normal_oct),
        (100, OCT_NORMAL_UNLIT)
    );
    assert!((b0.markers[0].radius_px + 10.0).abs() < 1.0e-4);

    cloud.build_lod(20.0, 8);
    let lim = ExtractLimits {
        max_points: 25,
        ..ExtractLimits::default()
    };
    push_point_cloud(&mut b1, &cloud, 0, [0.8; 4], lim).unwrap();
    assert_eq!(b1.markers.len(), 25);
    let mut ids: Vec<u32> = b1.markers.iter().map(|m| m.sub_id).collect();
    ids.sort_unstable();
    let mut want: Vec<u32> = (0..25).map(|k| cloud.point_id(k)).collect();
    want.sort_unstable();
    assert_eq!(ids, want);
    let nodes = &b1.cloud_nodes;
    assert!(!nodes.is_empty() && nodes.iter().map(|n| n.count).sum::<u32>() == 25);
    for m in &b1.markers {
        let orig = &pts[m.sub_id as usize];
        assert!((m.position[0] - orig[0] as f32).abs() < 1.0e-4 && m.radius_px < 0.0);
    }
    push_point(&mut bp, &Point::new(1.0, 2.0, 3.0), 0, [0.8; 4], 7).unwrap();
    assert!(bp.markers[0].radius_px > 0.0 && bp.markers[0].normal_oct == NO_NORMAL);

    let bad_line = Geometry::Line(Rc::new(Line::new(0.0, 0.0, 0.0, 1.0, f64::NAN, 0.0)));
    assert!(extract_geometry(&bad_line, 0, [1.0; 4], [0.0; 4], ExtractLimits::default()).is_err());
}
