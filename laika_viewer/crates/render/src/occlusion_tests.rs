use crate::composer::FrameComposer;
use crate::device::{DisplayStyle, RenderDevice, RenderOptions};
use crate::occlusion::OCCLUSION_MIN_INDICES;
use crate::packet::{RowSpan, ScenePacket};
use crate::pick::map_buffer_sync;
use crate::snapshot::{create_depth_texture, create_tex_2d};
use laika_viewer_geometry::laika_rs::{BRep, Geometry};
use laika_viewer_geometry::{CPlane, OrbitCamera};
use laika_viewer_mesh::{ExtractLimits, GpuVertex, InstanceRow, extract_geometry};
use laika_viewer_model::ThemeTokens;
use std::rc::Rc;

const W: u32 = 320;
const H: u32 = 200;

/// `200 mm` boxes at `cells` (mm); rows from `first_trans` on are translucent and drawn last.
pub(crate) fn boxes(cells: &[[f64; 3]], first_trans: usize) -> ScenePacket {
    let brep = Geometry::BRep(Rc::new(BRep::create_box(200.0, 200.0, 200.0)));
    let (c, e) = ([0.8, 0.7, 0.6, 1.0], [0.1; 4]);
    let b = extract_geometry(&brep, 0, c, e, ExtractLimits::default()).unwrap();
    let mut pkt = ScenePacket {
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
        let idx = [i0, pkt.indices.len() as u32];
        pkt.row_spans.push(RowSpan {
            idx,
            ..RowSpan::default()
        });
        let alpha = if r >= first_trans { 0.5 } else { 1.0 };
        pkt.instances.push(InstanceRow {
            tint_rgba: [0.6 + (r % 7) as f32 * 0.05, 0.8, 1.0, alpha],
            ..InstanceRow::default()
        });
        pkt.world_translations_mm.push(at);
    }
    pkt
}

/// A `32 × 32` wall of touching boxes at `y = 0`, `21 × 21 × 70` boxes behind it, `32` differently
/// tinted copies of wall boxes (coplanar ties), and a row of `16` translucent boxes in front:
/// `31,942` rows, just over `OCCLUSION_MIN_INDICES`.
pub(crate) fn wall_and_crowd() -> ScenePacket {
    let mut cells = Vec::new();
    for (x, z) in (0..32 * 32).map(|i| (i % 32, i / 32)) {
        cells.push([200.0 * f64::from(x), 0.0, 200.0 * f64::from(z)]);
    }
    for i in 0..21 * 21 * 70 {
        let (x, z, y) = (i % 21, (i / 21) % 21, i / 441);
        cells.push([
            300.0 * f64::from(x),
            600.0 + 300.0 * f64::from(y),
            300.0 * f64::from(z),
        ]);
    }
    cells.extend_from_within(..32);
    let first_trans = cells.len();
    cells.extend((0..16).map(|x| [400.0 * f64::from(x), -900.0, 1000.0]));
    let pkt = boxes(&cells, first_trans);
    assert!(pkt.indices.len() as u32 > OCCLUSION_MIN_INDICES);
    pkt
}

/// Level camera `12 m` in front of the wall, looking along `+y` at `(x, 0, 3.1)` m.
pub(crate) fn front(x: f64) -> OrbitCamera {
    OrbitCamera {
        target_m: [x, 0.0, 3.1],
        distance_m: 12.0,
        yaw_rad: -std::f64::consts::FRAC_PI_2,
        pitch_rad: 0.0,
        ..OrbitCamera::default()
    }
}

/// One viewport's composer and targets, kept across frames like the live viewer.
pub(crate) struct Frames {
    pub(crate) comp: FrameComposer,
    color: wgpu::Texture,
    views: [wgpu::TextureView; 2],
    read: [wgpu::Buffer; 2],
}

impl Frames {
    pub(crate) fn new(rd: &RenderDevice, occlusion: bool) -> Self {
        let fmt = wgpu::TextureFormat::Rgba8Unorm;
        let mut comp = FrameComposer::new(rd, fmt);
        comp.gpu.cull.occlusion = occlusion;
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let color = create_tex_2d(&rd.device, "occl-color", W, H, fmt, usage);
        let depth = create_depth_texture(&rd.device, W, H);
        let views = [&color, &depth].map(|t| t.create_view(&Default::default()));
        let read = [u64::from(4 * W * H), 512].map(|size| {
            rd.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("occl-read"),
                size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        });
        Self {
            comp,
            color,
            views,
            read,
        }
    }

    /// Render one frame; returns its pixels and the `128` cull argument words.
    pub(crate) fn draw(
        &mut self,
        rd: &RenderDevice,
        pkt: &ScenePacket,
        cam: &OrbitCamera,
        opts: &RenderOptions,
    ) -> (Vec<u8>, Vec<u32>) {
        let mut enc = rd.device.create_command_encoder(&Default::default());
        let (cp, bg) = (CPlane::world_xy(), ThemeTokens::wood_light().viewport_bg);
        let [color_v, depth_v] = &self.views;
        self.comp.encode_cad_frame(
            rd,
            &mut enc,
            pkt,
            color_v,
            depth_v,
            cam,
            &cp,
            [W, H],
            1.0,
            bg,
            opts,
            None,
        );
        enc.copy_texture_to_buffer(
            self.color.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.read[0],
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * W),
                    rows_per_image: Some(H),
                },
            },
            self.color.size(),
        );
        let args = &self.comp.gpu.cull.args_buf;
        enc.copy_buffer_to_buffer(args, 0, &self.read[1], 0, 512);
        rd.queue.submit(Some(enc.finish()));
        let px = map_buffer_sync(&rd.device, &self.read[0]).unwrap();
        let words = map_buffer_sync(&rd.device, &self.read[1]).unwrap();
        (px, bytemuck::cast_slice(&words).to_vec())
    }
}

pub(crate) fn opts(style: DisplayStyle, sec: Option<[f64; 4]>) -> RenderOptions {
    RenderOptions::from_legacy(style, 1.0, sec, true, false)
}

/// Whether the frame drew a phase-1 depth pass (`args[24]`: its index count).
pub(crate) fn phase1(args: &[u32]) -> bool {
    args[24] > 0
}

/// Indices the color pass draws: the compacted pair, or the full-buffer pair.
pub(crate) fn drawn(args: &[u32]) -> u32 {
    args[0] + args[5] + args[10] + args[15]
}

#[test]
fn occlusion_keeps_frames_byte_identical_across_views_styles_and_sections() {
    let Ok(rd) = RenderDevice::open_headless() else {
        return;
    };
    let pkt = wall_and_crowd();
    let (mut on, mut off) = (Frames::new(&rd, true), Frames::new(&rd, false));
    let side = OrbitCamera {
        yaw_rad: -0.3,
        pitch_rad: 0.35,
        ..front(3.1)
    };
    // The plane keeps `x <= 3.1 m`: it opens the right half of the wall.
    let cut = Some([-1.0, 0.0, 0.0, 3100.0]);
    let path = [
        (front(3.1), DisplayStyle::Shaded, None),
        (front(3.1), DisplayStyle::Shaded, None),
        (front(3.4), DisplayStyle::Arctic, None),
        (front(3.4), DisplayStyle::Shaded, cut),
        (side.clone(), DisplayStyle::Shaded, cut),
        (side, DisplayStyle::Arctic, None),
        (front(3.1), DisplayStyle::XRay, None),
    ];
    for (i, (cam, st, sec)) in path.iter().enumerate() {
        let o = opts(*st, *sec);
        let (a, args) = on.draw(&rd, &pkt, cam, &o);
        assert!(
            a == off.draw(&rd, &pkt, cam, &o).0,
            "frame {i}: picture changed"
        );
        assert_eq!(on.comp.gpu.occlusion_active(), *st != DisplayStyle::XRay);
        if i == 1 || i == 3 {
            assert!(phase1(&args), "frame {i}: steady views run phase 1");
        }
    }
    // A slow orbit: each frame reuses the last one's visibility.
    for k in 0..8 {
        let cam = OrbitCamera {
            yaw_rad: -1.4 + 0.04 * f64::from(k),
            pitch_rad: 0.1,
            ..front(3.1)
        };
        let o = opts(DisplayStyle::Shaded, None);
        let (a, args) = on.draw(&rd, &pkt, &cam, &o);
        assert!(
            a == off.draw(&rd, &pkt, &cam, &o).0,
            "orbit {k}: picture changed"
        );
        assert!(k == 0 || phase1(&args), "orbit {k}");
    }
}

#[test]
fn phase_two_draws_far_fewer_indices_than_frustum_culling_behind_a_wall() {
    let Ok(rd) = RenderDevice::open_headless() else {
        return;
    };
    let (pkt, cam, o) = (
        wall_and_crowd(),
        front(3.1),
        opts(DisplayStyle::Shaded, None),
    );
    let mut on = Frames::new(&rd, true);
    let first = on.draw(&rd, &pkt, &cam, &o).1;
    assert_eq!(
        first[24], 0,
        "the first frame has no history: frustum survivors, then learn"
    );
    let args = on.draw(&rd, &pkt, &cam, &o).1;
    let pyramid = on.comp.gpu.hzb().map(|(_, size)| size);
    assert_eq!(
        pyramid,
        Some([W, H]),
        "later passes can test against this frame's pyramid"
    );
    let frustum = Frames::new(&rd, false).draw(&rd, &pkt, &cam, &o).1;
    assert!(args[30] as usize <= pkt.indices.len() && args[30] > drawn(&args));
    let wall = 32 * 32 * 36;
    assert!(args[24] >= wall && args[24] < 2 * wall, "phase 1: the wall");
    assert!(
        drawn(&args) < drawn(&frustum) / 10,
        "{args:?} vs {frustum:?}"
    );
    assert_eq!(args[5], 16 * 36, "the translucent boxes in front survive");
}
