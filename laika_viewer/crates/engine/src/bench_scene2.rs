//! Ignored GPU benchmark of GPU scene v2 against v1 at `1920 × 1080`: `240k` running-bond bricks
//! (oblique and front views), `10⁶` one-triangle rows and the timber floor. Per scene: packet
//! build and first-upload CPU time, uploaded and resident mesh bytes, bytes one moved object
//! uploads, and median GPU frame time (timestamps around `encode_cad_frame`).
//! `LAIKA_BENCH_ADAPTER=nvidia|intel`, `LAIKA_BENCH_FRAMES=30`; run with `--ignored --nocapture`.

use crate::bench_scene2_scenes::{bricks, floor, million_rows, open};
use laika_rs::Xform;
use laika_viewer_doc::Document;
use laika_viewer_doc::pool_sync::SceneV2;
use laika_viewer_geometry::OrbitCamera;
use laika_viewer_model::ThemeTokens;
use laika_viewer_render::{DisplayStyle, FrameComposer, RenderDevice, RenderOptions, ScenePacket};
use std::time::Instant;

const W: u32 = 1920;
const H: u32 = 1080;

struct Rig {
    rd: RenderDevice,
    views: [wgpu::TextureView; 2],
    qs: wgpu::QuerySet,
    bufs: [wgpu::Buffer; 2],
}

impl Rig {
    fn new(rd: RenderDevice) -> Self {
        let tex = |format| {
            let size = wgpu::Extent3d {
                width: W,
                height: H,
                depth_or_array_layers: 1,
            };
            let usage =
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
            let desc = wgpu::TextureDescriptor {
                label: None,
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            };
            rd.device
                .create_texture(&desc)
                .create_view(&Default::default())
        };
        let views = [
            tex(wgpu::TextureFormat::Rgba8Unorm),
            tex(wgpu::TextureFormat::Depth32Float),
        ];
        let qs = rd.device.create_query_set(&wgpu::QuerySetDescriptor {
            label: None,
            ty: wgpu::QueryType::Timestamp,
            count: 2,
        });
        use wgpu::BufferUsages as U;
        let buf = |usage| {
            rd.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 16,
                usage,
                mapped_at_creation: false,
            })
        };
        let bufs = [
            buf(U::QUERY_RESOLVE | U::COPY_SRC),
            buf(U::MAP_READ | U::COPY_DST),
        ];
        Self {
            rd,
            views,
            qs,
            bufs,
        }
    }

    /// GPU milliseconds of one frame.
    fn frame(
        &self,
        comp: &mut FrameComposer,
        pkt: &ScenePacket,
        cam: &OrbitCamera,
        style: DisplayStyle,
    ) -> f64 {
        let (rd, [cv, dv]) = (&self.rd, &self.views);
        let opts =
            RenderOptions::from_legacy(style, 1.0, None, false, style == DisplayStyle::Arctic);
        let (bg, cp) = (
            ThemeTokens::wood_light().viewport_bg,
            laika_viewer_geometry::CPlane::world_xy(),
        );
        let mut enc = rd.device.create_command_encoder(&Default::default());
        enc.write_timestamp(&self.qs, 0);
        comp.encode_cad_frame(
            rd,
            &mut enc,
            pkt,
            cv,
            dv,
            cam,
            &cp,
            [W, H],
            1.0,
            bg,
            &opts,
            None,
        );
        enc.write_timestamp(&self.qs, 1);
        enc.resolve_query_set(&self.qs, 0..2, &self.bufs[0], 0);
        enc.copy_buffer_to_buffer(&self.bufs[0], 0, &self.bufs[1], 0, 16);
        rd.queue.submit(Some(enc.finish()));
        let b = &self.bufs[1];
        b.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        rd.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let raw = b.slice(..).get_mapped_range().to_vec();
        b.unmap();
        let t: Vec<u64> = raw
            .chunks(8)
            .map(|c| u64::from_le_bytes(c.try_into().unwrap()))
            .collect();
        (t[1] - t[0]) as f64 * f64::from(rd.queue.get_timestamp_period()) * 1.0e-6
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn mib(b: u64) -> f64 {
    b as f64 / (1024.0 * 1024.0)
}

/// Bytes a whole upload of `pkt` writes: geometry plus `128 B` per row (`+ 32 B` with a pool).
fn upload_bytes(pkt: &ScenePacket) -> u64 {
    let rows = pkt.instances.len() as u64 * if pkt.row_mesh.is_empty() { 128 } else { 160 };
    24 * pkt.vertices.len() as u64 + 4 * pkt.indices.len() as u64 + pkt.pool.gpu_bytes() + rows
}

/// `views`: label, yaw (`None`: the fitted one) and pitch.
fn bench_scene(rig: &Rig, name: &str, mut doc: Document, views: &[(&str, Option<f64>, f64)]) {
    let frames: usize = std::env::var("LAIKA_BENCH_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    let mut built = Vec::new();
    // Tessellate once, so both builds below hit the shape cache.
    let _ = doc.build_scene_packet().unwrap();
    for mode in [SceneV2::Off, SceneV2::On] {
        doc.gpu_scene_v2 = mode;
        let t = Instant::now();
        let (mut pkt, bounds, _) = doc.build_scene_packet().unwrap();
        let build = t.elapsed().as_secs_f64() * 1e3;
        let mut comp = laika_viewer_render::snapshot_composer(&rig.rd);
        // The first upload also compiles the GPU scene v2 pipelines; time a second geometry upload.
        comp.gpu.upload(&rig.rd, &pkt, doc.camera.target_mm());
        rig.rd
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        pkt.geom_revision += 1;
        let t = Instant::now();
        comp.gpu.upload(&rig.rd, &pkt, doc.camera.target_mm());
        let up = t.elapsed().as_secs_f64() * 1e3;
        pkt.geom_revision -= 1;
        comp.gpu.upload(&rig.rd, &pkt, doc.camera.target_mm());
        rig.rd
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let mut moved = pkt.clone();
        let (r, base) = (
            doc.records.len() / 2,
            doc.session.xform(&doc.records[doc.records.len() / 2].guid),
        );
        doc.place_xforms(
            &Xform::translation(5.0, 0.0, 0.0),
            [(doc.records[r].id, &base)],
            false,
        );
        assert!(doc.refresh_packet_instances(&mut moved));
        comp.gpu.upload(&rig.rd, &moved, doc.camera.target_mm());
        let one = comp.gpu.row_upload_bytes;
        doc.place_xforms(&Xform::identity(), [(doc.records[r].id, &base)], false);
        built.push((pkt, bounds, comp, [build, up], one));
    }
    doc.gpu_scene_v2 = SceneV2::Auto;
    let t = Instant::now();
    let auto = doc.build_scene_packet().unwrap().0;
    let ms = t.elapsed().as_secs_f64() * 1e3;
    let pick = ["v2", "v1"][usize::from(auto.row_mesh.is_empty())];
    println!("| {name} | auto: {pick} | build {ms:.0} ms | | | |");
    doc.camera
        .fit_bounds(&built[0].1, f64::from(W) / f64::from(H))
        .unwrap();
    let fit = doc.camera.clone();
    for (k, (pkt, _, comp, [build, up], one)) in built.iter().enumerate() {
        let [geo, scratch] = comp.gpu.mesh_gpu_bytes();
        let up_mib = mib(upload_bytes(pkt));
        println!(
            "| {name} | v{} | build {build:.0} ms, upload {up:.0} ms | {up_mib:.1} MiB | {:.1} + {:.1} MiB | {one} B |",
            k + 1,
            mib(geo),
            mib(scratch)
        );
    }
    for &(view, yaw, pitch) in views {
        let cam = OrbitCamera {
            yaw_rad: yaw.unwrap_or(fit.yaw_rad),
            pitch_rad: pitch,
            ..fit.clone()
        };
        for style in [DisplayStyle::Shaded, DisplayStyle::ShadedEdges] {
            let mut times = [Vec::new(), Vec::new()];
            for i in 0..frames + 10 {
                for (k, (pkt, _, comp, _, _)) in built.iter_mut().enumerate() {
                    let ms = rig.frame(comp, pkt, &cam, style);
                    if i >= 10 {
                        times[k].push(ms);
                    }
                }
            }
            let [a, b] = times.map(median);
            println!("| {name} | {view} | {style:?} | v1 {a:.3} ms | v2 {b:.3} ms |");
        }
    }
}

#[test]
#[ignore = "benchmark: run with --ignored --nocapture"]
fn bench_gpu_scene_v2() {
    let name = std::env::var("LAIKA_BENCH_ADAPTER").unwrap_or_else(|_| "nvidia".to_owned());
    let Some(rd) = open(&name.to_lowercase()) else {
        return;
    };
    let rig = Rig::new(rd);
    println!(
        "| scene | packet | CPU build, upload | full upload | resident mesh + cull scratch | one moved object |"
    );
    bench_scene(
        &rig,
        "240k bricks",
        bricks(),
        &[
            ("oblique", None, 0.5),
            ("front", Some(-std::f64::consts::FRAC_PI_2), 0.02),
        ],
    );
    bench_scene(&rig, "10⁶ rows", million_rows(), &[("fitted", None, 0.6)]);
    bench_scene(&rig, "timber floor", floor(), &[("fitted", None, 0.6)]);
}
