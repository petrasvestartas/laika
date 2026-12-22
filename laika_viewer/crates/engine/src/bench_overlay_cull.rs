//! Ignored GPU benchmark of overlay culling at `1920 × 1080`: the timber floor, the showcase vault
//! and any `LAIKA_BENCH_PB=a.pb,b.pb` scenes, in the fitted, low (outside, across the scene) and
//! close views, culling off, frustum only, frustum plus ink pyramid, and the shipped thresholds.
//! `LAIKA_BENCH_ADAPTER=nvidia|intel`, `LAIKA_BENCH_FRAMES=60`; run with `--ignored --nocapture`.
//! Frame: GPU timestamps around `encode_cad_frame`; ink: the strokes and curves cull plus overlay
//! pass recorded once more after it. Medians of the timed frames.

use crate::run_by_id;
use laika_viewer_doc::Document;
use laika_viewer_geometry::OrbitCamera;
use laika_viewer_model::{LayerId, ThemeTokens};
use laika_viewer_render::overlay_sync::OverlayFrame;
use laika_viewer_render::{DisplayStyle, FrameComposer, RenderDevice, ScenePacket};
use serde_json::json;

const W: u32 = 1920;
const H: u32 = 1080;
const LABELS: [&str; 4] = [
    "off",
    "frustum",
    "frustum + ink pyramid",
    "shipped thresholds",
];

fn open(name: &str) -> Option<RenderDevice> {
    let inst = &laika_viewer_render::device::HEADLESS_INSTANCE;
    let adapters = pollster::block_on(inst.enumerate_adapters(wgpu::Backends::all()));
    let adapter = adapters
        .into_iter()
        .find(|a| a.get_info().name.to_lowercase().contains(name))?;
    println!("adapter: {}", adapter.get_info().name);
    let ts = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    let limits = wgpu::Limits::default().using_resolution(adapter.limits());
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: ts,
        required_limits: limits,
        ..Default::default()
    }))
    .ok()?;
    Some(RenderDevice::from_parts(device, queue))
}

fn scenes() -> Vec<(String, Document)> {
    let load = |path: &str| {
        let bytes = std::fs::read(path).unwrap();
        let mut doc = Document::new();
        doc.load_session(
            laika_viewer_io::decode_session_pb(&bytes).unwrap(),
            LayerId::DEFAULT,
        );
        doc
    };
    let floor = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/scenes/view_floor.pb"
    );
    let mut vault = Document::new();
    run_by_id(&mut vault, "doc.demo_scene", &json!({})).unwrap();
    let mut out = vec![
        ("timber floor".to_owned(), load(floor)),
        ("vault".to_owned(), vault),
    ];
    let extra = std::env::var("LAIKA_BENCH_PB").unwrap_or_default();
    for p in extra.split(',').filter(|p| !p.is_empty()) {
        out.push((p.rsplit('/').next().unwrap_or(p).to_owned(), load(p)));
    }
    out
}

struct Bench {
    rd: RenderDevice,
    views: [wgpu::TextureView; 2],
    qs: wgpu::QuerySet,
    bufs: [wgpu::Buffer; 3],
}

impl Bench {
    fn new(rd: RenderDevice) -> Self {
        let tex = |format, usage| {
            rd.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: W,
                    height: H,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let u = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let color = tex(wgpu::TextureFormat::Rgba8Unorm, u);
        let depth = tex(wgpu::TextureFormat::Depth32Float, u);
        let views = [&color, &depth].map(|t| t.create_view(&Default::default()));
        let qs = rd.device.create_query_set(&wgpu::QuerySetDescriptor {
            label: None,
            ty: wgpu::QueryType::Timestamp,
            count: 3,
        });
        use wgpu::BufferUsages as U;
        let usages = [U::QUERY_RESOLVE | U::COPY_SRC, U::MAP_READ | U::COPY_DST];
        let buf = |size, usage| {
            rd.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let bufs = [buf(24, usages[0]), buf(24, usages[1]), buf(512, usages[1])];
        Self {
            rd,
            views,
            qs,
            bufs,
        }
    }

    fn map(&self, b: &wgpu::Buffer) -> Vec<u8> {
        b.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.rd
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let v = b.slice(..).get_mapped_range().to_vec();
        b.unmap();
        v
    }

    /// Per composer, median frame and ink milliseconds and the strokes and curve segments its last
    /// frame drew (`all` when it culled nothing). Composers take turns frame by frame, so clock
    /// changes hit every mode alike.
    fn run(
        &self,
        comps: &mut [FrameComposer],
        pkt: &ScenePacket,
        cam: &OrbitCamera,
        style: DisplayStyle,
    ) -> Vec<[f64; 3]> {
        let (rd, [cv, dv]) = (&self.rd, &self.views);
        let ao = style == DisplayStyle::Arctic;
        let opts = laika_viewer_render::RenderOptions::from_legacy(style, 1.0, None, false, ao);
        let (bg, cp) = (
            ThemeTokens::wood_light().viewport_bg,
            laika_viewer_geometry::CPlane::world_xy(),
        );
        let frames: usize = std::env::var("LAIKA_BENCH_FRAMES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(60);
        let all = pkt.strokes.len() as u32 + pkt.nurbs.total_curve_segs;
        let mut times = vec![(Vec::new(), Vec::new(), 0); comps.len()];
        for i in 0..frames + 10 {
            for (comp, (frame, ink, drawn)) in comps.iter_mut().zip(&mut times) {
                let mut enc = rd.device.create_command_encoder(&Default::default());
                enc.write_timestamp(&self.qs, 0);
                let size = [W, H];
                comp.encode_cad_frame(
                    rd, &mut enc, pkt, cv, dv, cam, &cp, size, 1.0, bg, &opts, None,
                );
                enc.write_timestamp(&self.qs, 1);
                let args = comp.gpu.overlay.args_buf();
                enc.copy_buffer_to_buffer(args, 0, &self.bufs[2], 0, 512);
                let kinds = [true, false, true];
                let (opts, tested) = (&opts, true);
                let ov = OverlayFrame {
                    cam,
                    size,
                    opts,
                    kinds,
                    tested,
                };
                comp.gpu.encode_overlay_cull(rd, &mut enc, dv, &ov);
                comp.gpu.encode_overlay_pass(&rd.device, &mut enc, cv, dv);
                enc.write_timestamp(&self.qs, 2);
                enc.resolve_query_set(&self.qs, 0..3, &self.bufs[0], 0);
                enc.copy_buffer_to_buffer(&self.bufs[0], 0, &self.bufs[1], 0, 24);
                rd.queue.submit(Some(enc.finish()));
                let raw = self.map(&self.bufs[1]);
                let t: Vec<f64> = raw
                    .chunks(8)
                    .map(|c| u64::from_le_bytes(c.try_into().unwrap()) as f64)
                    .collect();
                let ms = f64::from(rd.queue.get_timestamp_period()) * 1.0e-6;
                if i >= 10 {
                    frame.push((t[1] - t[0]) * ms);
                    ink.push((t[2] - t[1]) * ms);
                }
                let raw = self.map(&self.bufs[2]);
                let w = |k: usize| u32::from_le_bytes(raw[4 * k..4 * k + 4].try_into().unwrap());
                let o = &comp.gpu.overlay;
                let slots = o.slots().iter().enumerate().filter(|(_, s)| s.kind != 1);
                let live = o.live();
                let n = |(s, slot): (usize, &laika_viewer_render::overlay_chunks::OverlaySlot)| {
                    match live[slot.kind as usize] {
                        true => w(24 + 8 * s + 1) + w(24 + 8 * s + 5),
                        false => slot.items,
                    }
                };
                *drawn = if o.slots().is_empty() {
                    all
                } else {
                    slots.map(n).sum()
                };
            }
        }
        let median = |v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        };
        let out = times
            .iter_mut()
            .map(|(f, i, d)| [median(f), median(i), f64::from(*d)]);
        out.collect()
    }
}

#[test]
#[ignore]
fn bench_overlay_culling() {
    let name = std::env::var("LAIKA_BENCH_ADAPTER").unwrap_or_else(|_| "nvidia".to_owned());
    let Some(rd) = open(&name.to_lowercase()) else {
        return;
    };
    let bench = Bench::new(rd.clone());
    println!(
        "| scene | view | style | culling | frame ms | ink ms | strokes + curve segments drawn |"
    );
    println!("|---|---|---|---|---:|---:|---:|");
    for (scene, mut doc) in scenes() {
        let (pkt, bounds, _) = doc.build_scene_packet().unwrap();
        doc.camera
            .fit_bounds(&bounds, f64::from(W) / f64::from(H))
            .unwrap();
        let fit = doc.camera.clone();
        let low = OrbitCamera {
            pitch_rad: 0.05,
            ..fit.clone()
        };
        let close = OrbitCamera {
            distance_m: fit.distance_m * 0.25,
            ..fit.clone()
        };
        let items = pkt.strokes.len() as u32 + pkt.nurbs.total_curve_segs;
        println!(
            "<!-- {scene}: {} rows, {items} strokes + curve segments -->",
            pkt.instances.len()
        );
        let mut comps: Vec<FrameComposer> = (0..4)
            .map(|mode| {
                let mut comp = laika_viewer_render::snapshot_composer(&rd);
                let o = &mut comp.gpu.overlay;
                (o.enabled, o.occlusion) = (mode > 0, mode > 1);
                if mode < 3 {
                    (o.min_items, o.hzb_min_items) = (0, 0);
                }
                comp
            })
            .collect();
        for (view, cam) in [("whole", &fit), ("low outside", &low), ("close", &close)] {
            for style in [DisplayStyle::ShadedEdges, DisplayStyle::Arctic] {
                let rows = bench.run(&mut comps, &pkt, cam, style);
                for ([f, i, d], label) in rows.iter().zip(LABELS) {
                    println!("| {scene} | {view} | {style:?} | {label} | {f:.3} | {i:.3} | {d} |");
                }
            }
        }
    }
}
