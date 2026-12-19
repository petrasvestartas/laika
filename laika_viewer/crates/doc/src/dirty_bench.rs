//! Dirty-row benchmark: edit, `refresh_packet_instances` and `SceneGpu::upload` time, bytes
//! uploaded, and whole `1920×1080` drag frames, at `LAIKA_BENCH_ROWS` thousand one-triangle rows:
//! `CARGO_PROFILE_DEV_OPT_LEVEL=2 LAIKA_BENCH_ROWS=100,1000 cargo xtest -p laika-viewer-doc --
//! rows_benchmark --ignored --nocapture`.

use crate::Document;
use crate::world::Node;
use laika_rs::{Geometry, InstanceRef, Mesh, Point, Session, Xform};
use laika_viewer_geometry::{CPlane, OrbitCamera};
use laika_viewer_model::{EntityId, LayerId, Rgba8};
use laika_viewer_render::{DisplayStyle, FrameComposer, RenderDevice, RenderOptions, ScenePacket};
use std::rc::Rc;
use std::time::Instant;

/// Instances per group, which `load_session` also turns into one layer.
const GROUP: usize = 10_000;
const FRAMES: usize = 30;

/// `rows` one-triangle instances on a grid, `GROUP` per group and layer.
pub(crate) fn scene(rows: usize) -> (Document, Vec<Node>) {
    let mut s = Session::new("bench");
    let p = |x, y, z| Point::new(x, y, z);
    let tri = Mesh::from_vertices_and_faces(
        vec![p(0.0, 0.0, 0.0), p(30.0, 0.0, 0.0), p(0.0, 30.0, 20.0)],
        vec![vec![0, 1, 2]],
    );
    let def = s.add_definition(Geometry::Mesh(Rc::new(tri)));
    let groups: Vec<Node> = (0..rows.div_ceil(GROUP))
        .map(|g| s.add_group(&format!("G{g}")))
        .collect();
    let side = (rows as f64).sqrt().ceil() as usize;
    for i in 0..rows {
        let at = Xform::translation((i % side) as f64 * 50.0, (i / side) as f64 * 50.0, 0.0);
        let inst = InstanceRef::new(&def, Xform::identity());
        s.add_instance(inst, at, Some(&groups[i / GROUP])).unwrap();
    }
    let mut doc = Document::new();
    doc.load_session(s, LayerId::DEFAULT);
    (doc, groups)
}

struct Rig {
    rd: RenderDevice,
    comp: FrameComposer,
    views: [wgpu::TextureView; 2],
}

impl Rig {
    fn new() -> Option<Self> {
        let rd = RenderDevice::open_headless().ok()?;
        let fmt = wgpu::TextureFormat::Rgba8Unorm;
        let tex = |format| {
            rd.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d {
                        width: 1920,
                        height: 1080,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let views = [tex(fmt), tex(laika_viewer_render::DEPTH_FORMAT)];
        let comp = FrameComposer::new(&rd, fmt);
        Some(Self { rd, comp, views })
    }

    fn frame(&mut self, pkt: &ScenePacket, cam: &OrbitCamera, style: DisplayStyle) {
        let opts = RenderOptions {
            style,
            ..RenderOptions::default()
        };
        let mut enc = self.rd.device.create_command_encoder(&Default::default());
        let [c, d] = &self.views;
        let (cp, bg) = (CPlane::world_xy(), Rgba8::rgb(240, 240, 238));
        self.comp.encode_cad_frame(
            &self.rd,
            &mut enc,
            pkt,
            c,
            d,
            cam,
            &cp,
            [1920, 1080],
            1.0,
            bg,
            &opts,
            None,
        );
        self.rd.queue.submit(Some(enc.finish()));
        let _ = self.rd.device.poll(wgpu::PollType::wait_indefinitely());
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// Median edit, refresh and upload milliseconds and uploaded bytes of `FRAMES` edits.
fn measure(
    label: &str,
    (doc, pkt, rig): (&mut Document, &mut ScenePacket, &mut Rig),
    mut edit: impl FnMut(&mut Document, usize),
) {
    let target = doc.camera.target_mm();
    let (mut ed, mut cpu, mut up, mut bytes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for f in 0..FRAMES {
        let t = Instant::now();
        edit(doc, f);
        ed.push(ms(t));
        let t = Instant::now();
        if !doc.refresh_packet_instances(pkt) {
            *pkt = doc.build_scene_packet().unwrap().0;
        }
        cpu.push(ms(t));
        let t = Instant::now();
        rig.comp.gpu.upload(&rig.rd, pkt, target);
        rig.rd.queue.submit(None);
        let _ = rig.rd.device.poll(wgpu::PollType::wait_indefinitely());
        up.push(ms(t));
        bytes.push(rig.comp.gpu.row_upload_bytes as f64);
    }
    let (e, c, u, b) = (median(ed), median(cpu), median(up), median(bytes));
    println!("| {label} | {e:.3} | {c:.3} | {u:.3} | {:.1} |", b / 1024.0);
}

fn drag_frames(label: &str, (doc, pkt, rig): (&mut Document, &mut ScenePacket, &mut Rig)) {
    let id = doc.records[doc.records.len() / 2].id;
    let base = doc.session.xform(&doc.records[doc.records.len() / 2].guid);
    for style in [DisplayStyle::Shaded, DisplayStyle::Realistic] {
        let cam = doc.camera.clone();
        rig.frame(pkt, &cam, style);
        let mut times = Vec::new();
        for f in 0..FRAMES {
            let t = Instant::now();
            let d = Xform::translation(f as f64 * 7.0, 0.0, f as f64 * 3.0);
            doc.place_xforms(&d, [(id, &base)], false);
            if !doc.refresh_packet_instances(pkt) {
                *pkt = doc.build_scene_packet().unwrap().0;
            }
            rig.frame(pkt, &cam, style);
            times.push(ms(t));
        }
        println!("| {label} drag frame, {style:?} | {:.3} |", median(times));
    }
}

#[test]
#[ignore = "benchmark: run with --ignored --nocapture"]
fn rows_benchmark() {
    let sizes = std::env::var("LAIKA_BENCH_ROWS").unwrap_or_else(|_| "100".into());
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for k in sizes
        .split(',')
        .filter_map(|s| s.trim().parse::<usize>().ok())
    {
        let t = Instant::now();
        let (mut doc, groups) = scene(k * 1_000);
        let (mut pkt, bounds, _) = doc.build_scene_packet().unwrap();
        doc.camera.fit_bounds(&bounds, 16.0 / 9.0).unwrap();
        println!("{k}k rows built in {:.1} s", t.elapsed().as_secs_f64());
        let n = doc.records.len();
        let ids: Vec<EntityId> = doc.records.iter().map(|r| r.id).collect();
        let base = |doc: &Document, at: &[usize]| -> Vec<(EntityId, Xform)> {
            at.iter()
                .map(|&r| (ids[r], doc.session.xform(&doc.records[r].guid)))
                .collect()
        };
        let one = base(&doc, &[n / 2]);
        let many = base(
            &doc,
            &(0..1_000).map(|i| i * (n / 1_000)).collect::<Vec<_>>(),
        );
        let layer = doc.records[n / 2].layer;
        println!("| {k}k rows | edit ms | refresh ms | upload ms | uploaded KiB |");
        let mv = |f: usize| Xform::translation(f as f64, 2.0, 0.0);
        measure("drag one object", (&mut doc, &mut pkt, &mut rig), |d, f| {
            d.place_xforms(&mv(f), one.iter().map(|(i, x)| (*i, x)), false);
        });
        measure(
            "drag 1,000 selected",
            (&mut doc, &mut pkt, &mut rig),
            |d, f| {
                d.place_xforms(&mv(f), many.iter().map(|(i, x)| (*i, x)), false);
            },
        );
        measure(
            "select / deselect one",
            (&mut doc, &mut pkt, &mut rig),
            |d, _| {
                d.selection.toggle(ids[n / 3]);
                d.touch_flags();
            },
        );
        measure(
            "hide / show a 10k-row layer",
            (&mut doc, &mut pkt, &mut rig),
            |d, _| {
                let l = d.layer_mut(layer).unwrap();
                l.visible = !l.visible;
                d.touch_flags();
            },
        );
        let group = &groups[groups.len() / 2];
        measure(
            "move a 10k-child group",
            (&mut doc, &mut pkt, &mut rig),
            |d, f| {
                d.place_node_xform(group, mv(f).m, false);
            },
        );
        drag_frames(&format!("{k}k"), (&mut doc, &mut pkt, &mut rig));
    }
}
