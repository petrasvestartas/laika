//! GPU scene v2 against v1: the same frames byte for byte in every style, with sections, X-Ray and
//! occlusion; pool memory; cluster culling below chunk culling; picking and dirty-row uploads.

use crate::device::{DisplayStyle, RenderDevice};
use crate::occlusion_tests::{Frames, boxes, front, opts, wall_and_crowd};
use crate::packet::{RowSpan, ScenePacket};
use crate::packet_pool::{pooled, unpool};
use crate::pick::map_buffer_sync;
use crate::points_test_util::shared_device;
use laika_viewer_geometry::OrbitCamera;
use laika_viewer_geometry::laika_rs::{BRep, Geometry};
use laika_viewer_mesh::{ExtractLimits, GpuVertex, InstanceRow, NO_MESH, extract_geometry};
use std::rc::Rc;

/// `shape` at `cells` (mm), one row each, rows from `first_trans` on translucent.
pub(crate) fn shapes(shape: BRep, cells: &[[f64; 3]], first_trans: usize) -> ScenePacket {
    let g = Geometry::BRep(Rc::new(shape));
    let (c, e) = ([0.55, 0.7, 0.8, 1.0], [0.1; 4]);
    let b = extract_geometry(&g, 0, c, e, ExtractLimits::default()).unwrap();
    let mut pkt = ScenePacket {
        doc_id: 3,
        revision: 1,
        geom_revision: 1,
        ..ScenePacket::default()
    };
    for (r, &at) in cells.iter().enumerate() {
        if r == first_trans {
            pkt.opaque_index_count = pkt.indices.len() as u32;
            pkt.has_translucent = true;
        }
        let (v0, i0, row) = (
            pkt.vertices.len() as u32,
            pkt.indices.len() as u32,
            r as u32,
        );
        let v = b.vertices.iter().map(|v| GpuVertex {
            object_row: row,
            ..*v
        });
        pkt.vertices.extend(v);
        pkt.indices.extend(b.indices.iter().map(|i| v0 + i));
        let (vtx, idx) = (
            [v0, pkt.vertices.len() as u32],
            [i0, pkt.indices.len() as u32],
        );
        pkt.row_spans.push(RowSpan {
            vtx,
            idx,
            ..RowSpan::default()
        });
        let alpha = if r >= first_trans { 0.5 } else { 1.0 };
        pkt.instances.push(InstanceRow {
            tint_rgba: [0.7 + (r % 5) as f32 * 0.06, 0.9, 1.0, alpha],
            entity_slot: row + 1,
            ..InstanceRow::default()
        });
        pkt.world_translations_mm.push(at);
    }
    pkt
}

/// Append `more`'s rows after `pkt`'s, all opaque.
pub(crate) fn append(pkt: &mut ScenePacket, more: &ScenePacket) {
    let (v0, i0, r0) = (
        pkt.vertices.len() as u32,
        pkt.indices.len() as u32,
        pkt.instances.len() as u32,
    );
    let vs = more.vertices.iter().map(|v| GpuVertex {
        object_row: v.object_row + r0,
        ..*v
    });
    pkt.vertices.extend(vs);
    pkt.indices.extend(more.indices.iter().map(|i| i + v0));
    pkt.row_spans.extend(more.row_spans.iter().map(|s| RowSpan {
        vtx: s.vtx.map(|x| x + v0),
        idx: s.idx.map(|x| x + i0),
        ..*s
    }));
    let rows = more.instances.iter().map(|i| InstanceRow {
        entity_slot: i.entity_slot + r0,
        ..*i
    });
    pkt.instances.extend(rows);
    pkt.world_translations_mm
        .extend_from_slice(&more.world_translations_mm);
}

/// `n × n` spheres of `150 mm` radius on a `400 mm` grid in the `x z` plane at `y`.
fn sphere_wall(n: usize, y: f64, first_trans: usize) -> ScenePacket {
    let cells: Vec<_> = (0..n * n)
        .map(|i| [400.0 * (i % n) as f64, y, 400.0 * (i / n) as f64])
        .collect();
    shapes(BRep::create_sphere(150.0), &cells, first_trans)
}

/// Words `0..32` of the GPU scene v2 argument buffer.
pub(crate) fn args2(rd: &RenderDevice, f: &Frames) -> Vec<u32> {
    let dst = rd.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 128,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = rd.device.create_command_encoder(&Default::default());
    enc.copy_buffer_to_buffer(&f.comp.gpu.scene2.bufs.args, 0, &dst, 0, 128);
    rd.queue.submit(Some(enc.finish()));
    bytemuck::cast_slice(&map_buffer_sync(&rd.device, &dst).unwrap()).to_vec()
}

/// Draw `views` with v1 and v2 composers, occlusion on and off, and require equal pixels.
fn same_frames(
    rd: &RenderDevice,
    v1: &ScenePacket,
    views: &[(OrbitCamera, DisplayStyle, Option<[f64; 4]>)],
) {
    let v2 = pooled(v1);
    assert!(!v2.pool.meshes.is_empty(), "the fixture pools");
    for occl in [true, false] {
        let (mut a, mut b) = (Frames::new(rd, occl), Frames::new(rd, occl));
        for (i, (cam, st, sec)) in views.iter().enumerate() {
            let o = opts(*st, *sec);
            let (pa, _) = a.draw(rd, v1, cam, &o);
            let (pb, _) = b.draw(rd, &v2, cam, &o);
            assert!(b.comp.gpu.scene2_live());
            let diff = pa
                .chunks(4)
                .zip(pb.chunks(4))
                .filter(|(x, y)| x != y)
                .count();
            assert_eq!(
                diff, 0,
                "view {i} {st:?} {sec:?} occlusion {occl}: pixels differ"
            );
        }
    }
}

fn all_styles(
    cam: &OrbitCamera,
    cut: Option<[f64; 4]>,
) -> Vec<(OrbitCamera, DisplayStyle, Option<[f64; 4]>)> {
    use DisplayStyle as S;
    let styles = [
        S::ShadedEdges,
        S::Shaded,
        S::Wireframe,
        S::Arctic,
        S::XRay,
        S::Realistic,
    ];
    let mut v: Vec<_> = styles.iter().map(|&s| (cam.clone(), s, None)).collect();
    v.extend([S::Shaded, S::Realistic, S::Arctic].map(|s| (cam.clone(), s, cut)));
    v
}

#[test]
fn pooled_frames_equal_v1_frames_for_boxes_and_breps_in_every_style() {
    let Some(rd) = shared_device() else {
        return;
    };
    let cells: Vec<_> = (0..400)
        .map(|r| [300.0 * (r % 20) as f64, 300.0 * (r / 20) as f64, 100.0])
        .collect();
    let field = boxes(&cells, 340);
    let cam = OrbitCamera {
        target_m: [0.3, 0.3, 0.1],
        distance_m: 1.2,
        pitch_rad: 0.4,
        ..OrbitCamera::default()
    };
    same_frames(
        &rd,
        &field,
        &all_styles(&cam, Some([0.0, -1.0, 0.0, 1500.0])),
    );
    let mut torus = shapes(
        BRep::create_torus(300.0, 90.0),
        &[[0.0; 3], [700.0, 0.0, 0.0], [0.0, 700.0, 0.0]],
        2,
    );
    torus.instances[1].model[0] = 1.5;
    let cam = OrbitCamera {
        target_m: [0.35, 0.35, 0.0],
        distance_m: 2.5,
        pitch_rad: 0.6,
        ..OrbitCamera::default()
    };
    same_frames(
        &rd,
        &torus,
        &all_styles(&cam, Some([1.0, 0.0, 0.0, -100.0])),
    );
}

#[test]
fn pooled_frames_equal_v1_frames_behind_a_wall_with_occlusion() {
    let Some(rd) = shared_device() else {
        return;
    };
    let side = OrbitCamera {
        yaw_rad: -0.3,
        pitch_rad: 0.35,
        ..front(3.1)
    };
    let cut = Some([-1.0, 0.0, 0.0, 3100.0]);
    let views = [
        (front(3.1), DisplayStyle::Shaded, None),
        (front(3.1), DisplayStyle::Shaded, None),
        (front(3.4), DisplayStyle::Arctic, None),
        (front(3.4), DisplayStyle::Shaded, cut),
        (side.clone(), DisplayStyle::Realistic, cut),
        (side, DisplayStyle::ShadedEdges, None),
        (front(3.1), DisplayStyle::XRay, None),
        (front(3.1), DisplayStyle::Shaded, None),
    ];
    same_frames(&rd, &wall_and_crowd(), &views);
}

#[test]
fn unpool_restores_the_v1_triangles_and_translucent_rows_stay_indexed() {
    let v1 = sphere_wall(4, 0.0, 12);
    let v2 = pooled(&v1);
    assert_eq!(v2.pool.meshes.len(), 1, "equal rows share one mesh");
    assert!(v2.row_mesh[..12].iter().all(|&m| m == 0));
    assert!(
        v2.row_mesh[12..].iter().all(|&m| m == NO_MESH),
        "translucent rows are not pooled"
    );
    assert_eq!(v2.opaque_index_count, 0);
    assert_eq!(v2.indices.len(), 4 * (v1.indices.len() / 16));
    for r in 0..16 {
        let (a, b): (Vec<_>, Vec<_>) = (v1.row_tris(r).collect(), v2.row_tris(r).collect());
        assert_eq!(a, b, "row {r}: triangles and their order");
    }
    let back = unpool(&v2);
    assert_eq!(back.indices.len(), v1.indices.len());
    assert_eq!(back.opaque_index_count, v1.opaque_index_count);
    for r in 0..16 {
        assert!(back.row_tris(r).eq(v1.row_tris(r)), "row {r}");
    }
}
