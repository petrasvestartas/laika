use crate::device::DisplayStyle;
use crate::overlay_chunks::{KIND_CURVE, KIND_MARKER, KIND_STROKE, OVERLAY_CHUNK};
use crate::overlay_chunks::{OverlayLayout, build_overlay_layout};
use crate::overlay_test_util::{OverlayFrames, assembly, front, opts};
use crate::points_test_util::{shared_device, two_clouds};
use laika_viewer_geometry::OrbitCamera;

/// The row of item `i` of the chunk's kind.
fn item_row(pkt: &crate::packet::ScenePacket, kind: u32, i: usize) -> u32 {
    match kind {
        KIND_STROKE => pkt.strokes[i].object_row,
        KIND_MARKER => pkt.markers[i].object_row,
        _ => {
            let k = pkt
                .nurbs
                .curves
                .partition_point(|c| c.prefix_segs <= i as u32);
            pkt.nurbs.curves[k].object_row
        }
    }
}

fn check_layout(pkt: &crate::packet::ScenePacket, l: &OverlayLayout) {
    let mut ids = 0;
    for (s, slot) in l.slots.iter().enumerate() {
        assert_eq!(slot.region % 64, 0, "256 B aligned id regions");
        assert!(u64::from(slot.region) >= ids && u64::from(slot.region + slot.items) <= l.ids);
        ids = u64::from(slot.region + slot.items);
        let chunks = &l.chunks[slot.first_chunk as usize..slot.end_chunk as usize];
        let mut next = 0;
        for c in chunks {
            assert_eq!((c.pad[0], c.pad[2] & 3), (s as u32, slot.kind));
            assert!(c.count > 0 && c.count as usize <= OVERLAY_CHUNK);
            assert_eq!(c.first, next, "chunks cover the page in order, once");
            for i in c.first..c.first + c.count {
                let at = slot.page as usize * page_items(slot.kind) + i as usize;
                assert_eq!(
                    item_row(pkt, slot.kind, at),
                    c.row,
                    "a chunk never crosses a row"
                );
            }
            next += c.count;
        }
        assert_eq!(next, slot.items);
    }
}

fn page_items(kind: u32) -> usize {
    let stride = if kind == KIND_MARKER { 32 } else { 48 };
    crate::nurbs_pass::MAX_VBO_CHUNK_BYTES / stride
}

#[test]
fn chunks_never_cross_a_row_and_cover_every_overlay_once() {
    let pkt = assembly(882);
    let l = build_overlay_layout(&pkt, u64::MAX).unwrap();
    check_layout(&pkt, &l);
    let items = |kind: u32| {
        let mut total = 0_u32;
        for slot in &l.slots {
            if slot.kind == kind {
                total += slot.items;
            }
        }
        total
    };
    assert_eq!(items(KIND_STROKE) as usize, pkt.strokes.len());
    assert_eq!(items(KIND_MARKER) as usize, pkt.markers.len());
    assert_eq!(items(KIND_CURVE), pkt.nurbs.total_curve_segs);
    // Rows changing every third stroke split every third stroke.
    let mut tiny = assembly(0);
    for (i, stroke) in tiny.strokes.iter_mut().enumerate() {
        stroke.object_row = (i / 3) as u32 % 7;
    }
    let l = build_overlay_layout(&tiny, u64::MAX).unwrap();
    check_layout(&tiny, &l);
    for chunk in &l.chunks {
        if chunk.pad[2] & 3 == KIND_STROKE {
            assert!(chunk.count <= 3);
        }
    }
}

fn views() -> Vec<OrbitCamera> {
    let side = OrbitCamera {
        yaw_rad: -1.2,
        pitch_rad: 0.35,
        ..front(3.1, 12.0)
    };
    // Inside the wall's corner, so bricks straddle the near plane and the screen edges.
    let close = OrbitCamera {
        target_m: [0.3, 0.2, 0.3],
        distance_m: 0.6,
        yaw_rad: -0.9,
        pitch_rad: 0.2,
        ..front(0.0, 1.0)
    };
    let ortho = OrbitCamera {
        orthographic: true,
        ..side.clone()
    };
    vec![front(3.1, 12.0), front(5.5, 4.0), side, close, ortho]
}

#[test]
fn overlay_culling_keeps_frames_byte_identical_across_views_styles_and_sections() {
    let Some(rd) = shared_device() else {
        return;
    };
    let pkt = assembly(882);
    let mut f: Vec<OverlayFrames> = (0..3).map(|m| OverlayFrames::new(&rd, m)).collect();
    // The plane keeps `x <= 3.1 m`: it opens the right half of the wall.
    let cut = Some([-1.0, 0.0, 0.0, 3100.0]);
    let styles = [
        DisplayStyle::ShadedEdges,
        DisplayStyle::Arctic,
        DisplayStyle::Wireframe,
        DisplayStyle::XRay,
        DisplayStyle::Realistic,
    ];
    let mut culled = [0_u32; 3];
    for (v, cam) in views().iter().enumerate() {
        for (s, style) in styles.iter().enumerate() {
            for sec in [None, cut] {
                let o = opts(*style, sec);
                let [off, frustum, hzb] = [0, 1, 2].map(|m| f[m].draw(&rd, &pkt, cam, &o));
                let at = format!("view {v} style {s} section {}", sec.is_some());
                assert!(off.0 == frustum.0, "frustum culling changed pixels: {at}");
                assert!(off.0 == hzb.0, "ink pyramid culling changed pixels: {at}");
                for k in 0..3 {
                    let all = [pkt.strokes.len() as u32, 1, pkt.nurbs.total_curve_segs][k];
                    let n = f[2].drawn(&hzb, k as u32);
                    culled[k] += u32::from(hzb.2[k] && n < all && k != 1);
                }
            }
        }
    }
    assert!(
        culled[0] > 10 && culled[2] > 10,
        "culling ran and hid something: {culled:?}"
    );
}

#[test]
fn hidden_edges_cost_far_fewer_segments_behind_a_wall() {
    let Some(rd) = shared_device() else {
        return;
    };
    let pkt = assembly(882 * 4);
    let (mut frustum, mut hzb) = (OverlayFrames::new(&rd, 1), OverlayFrames::new(&rd, 2));
    let (cam, o) = (front(3.1, 12.0), opts(DisplayStyle::ShadedEdges, None));
    let a = frustum.draw(&rd, &pkt, &cam, &o);
    let b = hzb.draw(&rd, &pkt, &cam, &o);
    assert!(
        a.0 == b.0 && b.2 == [true; 3],
        "the pyramid culls every kind"
    );
    let total = pkt.strokes.len() as u32;
    let wall = 32 * 32 * (pkt.strokes.len() as u32 / (32 * 32 + 882 * 4 + 24));
    let (fs, hs) = (frustum.drawn(&a, KIND_STROKE), hzb.drawn(&b, KIND_STROKE));
    assert!(
        fs > total * 3 / 4,
        "the frustum keeps most edges: {fs} of {total}"
    );
    assert!(
        hs < wall * 2,
        "the pyramid keeps about the wall's edges: {hs} (wall {wall})"
    );
    let (fm, hm) = (frustum.drawn(&a, KIND_MARKER), hzb.drawn(&b, KIND_MARKER));
    assert!(hm * 2 < fm, "markers behind the wall go too: {hm} of {fm}");
    let (fc, hc) = (frustum.drawn(&a, KIND_CURVE), hzb.drawn(&b, KIND_CURVE));
    assert!(
        hc * 2 < fc && hc > 0,
        "only the curves in front stay: {hc} of {fc}"
    );
}

#[test]
fn culling_falls_back_to_full_draws_when_it_cannot_pay() {
    let Some(rd) = shared_device() else {
        return;
    };
    let pkt = assembly(882);
    let (mut off, mut on) = (OverlayFrames::new(&rd, 0), OverlayFrames::new(&rd, 2));
    let whole = front(3.1, 60.0);
    // Every overlay on screen and no pyramid (X-Ray shows hidden edges): the CPU skips culling.
    let o = opts(DisplayStyle::XRay, None);
    let (a, b) = (
        off.draw(&rd, &pkt, &whole, &o),
        on.draw(&rd, &pkt, &whole, &o),
    );
    assert!(a.0 == b.0 && b.2 == [false; 3]);
    // A few bricks off screen: culling runs, keeps over 7/8 and draws whole pages instead.
    let wide = front(3.1, 6.0);
    let (a, b) = (
        off.draw(&rd, &pkt, &wide, &o),
        on.draw(&rd, &pkt, &wide, &o),
    );
    let words = &b.1[24..24 + 8 * on.comp.gpu.overlay.slots().len()];
    assert!(a.0 == b.0 && b.2[0], "culling ran: {:?} {words:?}", b.2);
    let slots = on.comp.gpu.overlay.slots().to_vec();
    for (s, slot) in slots
        .iter()
        .enumerate()
        .filter(|(_, s)| s.kind == KIND_STROKE)
    {
        let w = &b.1[24 + 8 * s..32 + 8 * s];
        assert_eq!(
            (w[1], w[4], w[5]),
            (0, 9, slot.items),
            "slot {s} draws its page"
        );
    }
    // Turning culling off mid-session draws everything again.
    on.comp.gpu.overlay.enabled = false;
    let c = on.draw(
        &rd,
        &pkt,
        &front(3.1, 12.0),
        &opts(DisplayStyle::ShadedEdges, None),
    );
    let d = off.draw(
        &rd,
        &pkt,
        &front(3.1, 12.0),
        &opts(DisplayStyle::ShadedEdges, None),
    );
    assert!(c.0 == d.0 && c.2 == [false; 3]);
}

#[test]
fn point_clouds_and_eye_dome_lighting_keep_markers_identical() {
    let Some(rd) = shared_device() else {
        return;
    };
    let pkt = two_clouds(96);
    let (mut off, mut on) = (OverlayFrames::new(&rd, 0), OverlayFrames::new(&rd, 2));
    let cam = OrbitCamera {
        target_m: [0.0, 0.0, 0.1],
        distance_m: 0.5,
        pitch_rad: 0.6,
        ..OrbitCamera::default()
    };
    for (edl, size) in [(0.0, 1.0), (1.0, 1.0), (1.0, 4.0)] {
        let mut o = opts(DisplayStyle::ShadedEdges, None);
        (o.edl_strength, o.point_size) = (edl, size);
        let (a, b) = (off.draw(&rd, &pkt, &cam, &o), on.draw(&rd, &pkt, &cam, &o));
        assert!(a.0 == b.0, "markers changed with edl {edl} size {size}");
    }
}
