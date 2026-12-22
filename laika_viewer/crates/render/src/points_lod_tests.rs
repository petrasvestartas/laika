//! Compute point tables and GPU LOD: level-ordered nodes and chunk-split batches, LOD selection
//! that shrinks with distance and respects the point budget, and frustum-culled batches.

use crate::device::{DisplayStyle, RenderOptions};
use crate::packet::ScenePacket;
use crate::points_cs::{PointLod, PointRasterMode};
use crate::points_cs_data::build_point_tables;
use crate::points_test_util::{TestFrame, camera, shared_device, two_clouds, wave_cloud};
use laika_viewer_geometry::laika_rs::{Geometry, PointCloud};
use laika_viewer_mesh::{CloudNode, ExtractLimits, InstanceRow, NO_PARENT, extract_geometry};
use std::rc::Rc;

#[test]
fn tables_order_nodes_by_level_and_split_batches_at_chunks() {
    let mut pkt = two_clouds(30);
    let n0 = 30 * 30;
    pkt.cloud_nodes = vec![
        CloudNode {
            first: 100,
            count: 300,
            parent: 1,
            level: 1,
            spacing_mm: 2.0,
        },
        CloudNode {
            first: 0,
            count: 100,
            parent: NO_PARENT,
            level: 0,
            spacing_mm: 8.0,
        },
        CloudNode {
            first: 380,
            count: 50,
            parent: 1,
            level: 1,
            spacing_mm: 2.0,
        },
    ];
    let t = build_point_tables(&pkt, 256).unwrap();
    let levels: Vec<u32> = t.nodes.iter().map(|n| n.level).collect();
    assert_eq!(levels, [0, 0, 0, 1]);
    assert_eq!(
        (t.nodes[0].count, t.nodes[0].parent, t.nodes[3].parent),
        (100, NO_PARENT, 0)
    );
    assert_eq!(t.level_start[..3], [0, 3, 4]);
    assert_eq!(t.cloud_points as usize, 2 * n0);
    assert_eq!(t.splat_runs, [[2 * n0 as u32, 2 * n0 as u32 + 2]]);
    let mut points = 0;
    for (k, list) in t.chunk_batches.iter().enumerate() {
        for b in list {
            let count = (b.node_count >> 24) as usize + 1;
            assert!(
                count <= 128 && b.first as usize + count <= 256,
                "batch crosses chunk {k}"
            );
            points += count;
        }
    }
    assert_eq!(points, 2 * n0);
    pkt.markers[150].object_row = 1;
    let t = build_point_tables(&pkt, 256).unwrap();
    assert!(
        t.nodes.iter().all(|n| n.count != 300),
        "a mixed-row node falls back to implicit runs"
    );
}

/// A `side²` sheet with a real `laika_rs` octree, extracted like a document row.
fn octree_cloud(side: usize) -> ScenePacket {
    let mut coords = Vec::with_capacity(side * side * 3);
    for p in wave_cloud(side, 2.0, 0, 3) {
        coords.extend(p.position.map(f64::from));
    }
    let mut cloud = PointCloud::from_coords(coords, Vec::new(), Vec::new());
    cloud.build_lod(48.0, 2_048);
    let geo = Geometry::PointCloud(Rc::new(cloud));
    let b = extract_geometry(
        &geo,
        0,
        [0.5, 0.6, 0.7, 1.0],
        [0.1; 4],
        ExtractLimits::default(),
    )
    .unwrap();
    assert!(b.cloud_nodes.len() > 8 && b.markers.len() == side * side);
    ScenePacket {
        doc_id: 7,
        revision: 1,
        geom_revision: 1,
        has_point_cloud: true,
        markers: b.markers,
        cloud_nodes: b.cloud_nodes,
        instances: vec![InstanceRow::default()],
        world_translations_mm: vec![[0.0; 3]],
        ..ScenePacket::default()
    }
}

/// `None` without a GPU adapter, so the caller skips.
fn lod_frame(lod: PointLod) -> Option<TestFrame> {
    let mut frame = TestFrame::new(shared_device()?, 480, 320);
    let points = &mut frame.composer.section.edl.points;
    (points.mode, points.lod, points.stats) = (PointRasterMode::Compute32, lod, true);
    Some(frame)
}

fn opts() -> RenderOptions {
    RenderOptions {
        style: DisplayStyle::Shaded,
        show_grid: false,
        ..RenderOptions::default()
    }
}

#[test]
fn lod_selection_shrinks_with_distance_and_respects_the_budget() {
    let pkt = octree_cloud(400);
    let total = pkt.markers.len() as u32;
    let mut roots = 0_u32;
    for node in &pkt.cloud_nodes {
        if node.parent == NO_PARENT {
            roots += node.count;
        }
    }
    let lod = PointLod {
        enabled: true,
        budget: u32::MAX,
        spacing_px: 1.5,
    };
    let Some(mut frame) = lod_frame(lod) else {
        return;
    };
    let mut last = u32::MAX;
    for d in [1.5, 3.0, 6.0, 12.0, 24.0] {
        frame.render(&pkt, &camera(d, -1.2, 1.1), &opts());
        let s = frame.stats();
        assert!(
            s[5] <= last && s[5] >= roots,
            "{d} m selects {} after {last}",
            s[5]
        );
        last = s[5];
    }
    assert!(last < total / 4, "far view still selects {last} of {total}");
    let budget = total / 3;
    frame.composer.section.edl.points.lod = PointLod {
        budget,
        spacing_px: 0.0,
        ..lod
    };
    frame.render(&pkt, &camera(2.0, -1.2, 1.1), &opts());
    let s = frame.stats();
    assert!(
        s[5] <= budget.max(roots) && s[5] > budget / 2,
        "budget {budget} took {}",
        s[5]
    );
    assert_eq!(s[3] + s[2] + s[1], s[0]);
}

#[test]
fn frustum_culled_batches_are_skipped() {
    let pkt = octree_cloud(300);
    let Some(mut frame) = lod_frame(PointLod {
        enabled: false,
        ..PointLod::default()
    }) else {
        return;
    };
    frame.render(&pkt, &camera(2.0, -1.2, 1.4), &opts());
    let all = frame.stats();
    assert_eq!(
        (all[0], all[1], all[2]),
        (all[3], 0, 0),
        "whole sheet in view: {all:?}"
    );
    let mut near = camera(0.12, -1.2, 0.5);
    near.target_m = [0.25, 0.25, 0.0];
    frame.render(&pkt, &near, &opts());
    let part = frame.stats();
    assert_eq!(part[0], all[0]);
    let skipped = part[1] + part[2];
    assert!(
        skipped > part[0] / 2 && part[2] > 0 && part[3] > 0,
        "corner view: {part:?}"
    );
    let mut away = camera(0.3, core::f64::consts::PI, -0.2);
    away.target_m = [5.0, 0.0, 0.0];
    frame.render(&pkt, &away, &opts());
    assert_eq!(
        frame.stats()[3],
        0,
        "no batch survives a view of empty space"
    );
}
