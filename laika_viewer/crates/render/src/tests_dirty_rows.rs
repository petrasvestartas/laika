//! Dirty-row uploads on the GPU: buffers and pictures after range writes equal whole uploads, and
//! a selection edit keeps the cached Realistic shadow map while a move redraws it.

use crate::device::{DisplayStyle, RenderOptions};
use crate::dirty_rows::{DIRECT_RANGES, RANGE_GAP_ROWS, SolidBlocks, row_ranges};
use crate::packet::{RowSpan, ScenePacket};
use crate::pick::map_buffer_sync;
use crate::points_test_util::{TestFrame, camera, shared_device};
use crate::scene_gpu::SceneGpu;
use laika_viewer_geometry::laika_rs::{BRep, Geometry};
use laika_viewer_mesh::{ExtractLimits, FLAG_SELECTED, GpuVertex, InstanceRow, extract_geometry};
use std::rc::Rc;

/// `side²` cubes on a `80 mm` grid, one row each.
fn grid(side: usize) -> ScenePacket {
    let g = Geometry::BRep(Rc::new(BRep::create_box(40.0, 40.0, 40.0)));
    let b = extract_geometry(
        &g,
        0,
        [0.8, 0.7, 0.6, 1.0],
        [0.1; 4],
        ExtractLimits::default(),
    )
    .unwrap();
    let (lo, hi) = (b.local_bounds.min_point(), b.local_bounds.max_point());
    let mut pkt = ScenePacket {
        doc_id: 7,
        revision: 1,
        geom_revision: 1,
        placement_revision: 1,
        ..ScenePacket::default()
    };
    let half = side as f64 * 40.0;
    for r in 0..side * side {
        let (v0, i0) = (pkt.vertices.len() as u32, pkt.indices.len() as u32);
        let row = r as u32;
        let verts = b.vertices.iter().map(|v| GpuVertex {
            object_row: row,
            ..*v
        });
        pkt.vertices.extend(verts);
        pkt.indices.extend(b.indices.iter().map(|i| i + v0));
        pkt.row_spans.push(RowSpan {
            vtx: [v0, pkt.vertices.len() as u32],
            idx: [i0, pkt.indices.len() as u32],
            ..RowSpan::default()
        });
        pkt.instances.push(InstanceRow {
            entity_slot: row + 1,
            ..InstanceRow::default()
        });
        let at = [
            (r % side) as f64 * 80.0 - half,
            (r / side) as f64 * 80.0 - half,
            20.0,
        ];
        pkt.world_translations_mm.push(at);
        pkt.local_bounds
            .push(Some(([lo[0], lo[1], lo[2]], [hi[0], hi[1], hi[2]])));
        pkt.solid_rows.push(true);
        pkt.local_origins_mm.push([0.0; 3]);
    }
    pkt.opaque_index_count = pkt.indices.len() as u32;
    pkt.solid_blocks = SolidBlocks::rebuild(&pkt);
    pkt
}

/// Apply `f` to `rows` the way a dirty refresh does; `moved` also bumps the placement revision.
fn edit(
    pkt: &mut ScenePacket,
    rows: &[u32],
    moved: bool,
    f: impl Fn(&mut InstanceRow, &mut [f64; 3]),
) {
    for &r in rows {
        let r = r as usize;
        f(&mut pkt.instances[r], &mut pkt.world_translations_mm[r]);
    }
    let mut sorted = rows.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    (pkt.dirty_rows, pkt.dirty_base) = (row_ranges(&sorted, RANGE_GAP_ROWS), pkt.revision);
    pkt.revision += 1;
    if moved {
        pkt.placement_revision = pkt.revision;
    }
    let mut blocks = std::mem::take(&mut pkt.solid_blocks);
    blocks.update(pkt, &sorted);
    blocks.revision = pkt.revision;
    pkt.solid_blocks = blocks;
}

/// The same packet without its ranges, so `SceneGpu::upload` writes every row.
fn whole(pkt: &ScenePacket) -> ScenePacket {
    ScenePacket {
        dirty_base: 0,
        dirty_rows: Vec::new(),
        ..pkt.clone()
    }
}

fn read(gpu: &SceneGpu, rd: &crate::device::RenderDevice, n: usize) -> (Vec<u8>, Vec<u8>) {
    let copy = |src: &wgpu::Buffer, size: usize| {
        let dst = rd.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: size as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = rd.device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(src, 0, &dst, 0, size as u64);
        rd.queue.submit(Some(enc.finish()));
        map_buffer_sync(&rd.device, &dst).unwrap()
    };
    (
        copy(&gpu.instance_buf, n * 112),
        copy(&gpu.translation_buf, n * 16),
    )
}

#[test]
fn range_writes_leave_the_same_buffers_as_whole_uploads() {
    let Some(rd) = shared_device() else {
        return;
    };
    let fmt = wgpu::TextureFormat::Rgba8Unorm;
    let (mut a, mut b) = (SceneGpu::new(&rd, fmt), SceneGpu::new(&rd, fmt));
    let mut pkt = grid(64);
    let n = pkt.instances.len();
    let (mut target, mut seed) = ([0.0_f64; 3], 0x2545_f491_u64);
    let mut paths = [false; 2];
    a.upload(&rd, &pkt, target);
    b.upload(&rd, &whole(&pkt), target);
    for step in 0..40_u32 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let count = if step % 13 == 12 {
            700
        } else {
            1 + (seed >> 60) as usize
        };
        let rows: Vec<u32> = (0..count)
            .map(|k| (((seed >> 20) as usize + k * 97) % n) as u32)
            .collect();
        let s = step as f32;
        edit(&mut pkt, &rows, true, |inst, t| {
            (inst.model[0], inst.tint_rgba[1], t[2]) = (1.0 + 0.01 * s, 0.5, f64::from(s) * 3.0);
            inst.flags ^= FLAG_SELECTED;
        });
        if step % 10 == 9 {
            target[0] += 60_000.0;
        }
        a.upload(&rd, &pkt, target);
        b.upload(&rd, &whole(&pkt), target);
        let full = (n * 128) as u64;
        assert_eq!(b.row_upload_bytes, full);
        let ranged = step % 10 != 9 && step % 13 != 12;
        assert_eq!(
            a.row_upload_bytes < full,
            ranged,
            "step {step}: {}",
            a.row_upload_bytes
        );
        assert!(read(&a, &rd, n) == read(&b, &rd, n), "step {step}");
        if ranged {
            paths[usize::from(pkt.dirty_rows.len() > DIRECT_RANGES)] = true;
        }
    }
    assert_eq!(paths, [true; 2], "direct writes and staged copies both ran");
}

#[test]
fn drag_frames_match_whole_uploads_pixel_for_pixel() {
    let Some(rd) = shared_device() else {
        return;
    };
    let cam = camera(4.5, 0.7, 0.6);
    for style in [DisplayStyle::ShadedEdges, DisplayStyle::Realistic] {
        let opts = RenderOptions {
            style,
            ..RenderOptions::default()
        };
        let (mut a, mut b) = (
            TestFrame::new(rd.clone(), 320, 200),
            TestFrame::new(rd.clone(), 320, 200),
        );
        let mut pkt = grid(12);
        assert!(a.render(&pkt, &cam, &opts) == b.render(&whole(&pkt), &cam, &opts));
        for frame in 0..6 {
            edit(&mut pkt, &[17, 18], frame != 3, |inst, t| match frame {
                3 => inst.flags |= FLAG_SELECTED,
                _ => (t[0], t[2]) = (t[0] + 35.0, t[2] + 15.0),
            });
            let (pa, pb) = (
                a.render(&pkt, &cam, &opts),
                b.render(&whole(&pkt), &cam, &opts),
            );
            assert!(a.composer.gpu.row_upload_bytes < b.composer.gpu.row_upload_bytes);
            assert!(pa == pb, "{style:?} frame {frame}");
        }
    }
}

#[test]
fn a_selection_keeps_the_shadow_map_and_a_move_redraws_it() {
    let Some(rd) = shared_device() else {
        return;
    };
    let cam = camera(4.5, 0.7, 0.6);
    let opts = RenderOptions {
        style: DisplayStyle::Realistic,
        ..RenderOptions::default()
    };
    let mut frame = TestFrame::new(rd, 160, 100);
    let mut pkt = grid(6);
    let draws = |f: &TestFrame| f.composer.realistic.as_ref().map(|r| r.shadow.draws());
    frame.render(&pkt, &cam, &opts);
    assert_eq!(draws(&frame), Some(1));
    edit(&mut pkt, &[4], false, |inst, _| inst.flags |= FLAG_SELECTED);
    frame.render(&pkt, &cam, &opts);
    edit(&mut pkt, &[4, 5], false, |inst, _| {
        inst.tint_rgba = [0.2, 0.4, 0.9, 1.0]
    });
    frame.render(&pkt, &cam, &opts);
    assert_eq!(
        draws(&frame),
        Some(1),
        "selection and colour keep the cached map"
    );
    edit(&mut pkt, &[4], true, |_, t| t[2] += 120.0);
    frame.render(&pkt, &cam, &opts);
    assert_eq!(draws(&frame), Some(2), "a moved row redraws it");
    let top = pkt.solid_bounds().map(|(_, hi)| hi[2]);
    pkt.solid_blocks = SolidBlocks::default();
    assert_eq!(
        top,
        pkt.solid_bounds().map(|(_, hi)| hi[2]),
        "blocks track the move"
    );
}
