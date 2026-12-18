//! Overlay culling fixtures: a wall of bricks hiding a crowd of bricks, each brick with its edges and
//! a CAD point, plus NURBS curves in front of and behind the wall, assembled into one packet the way
//! `Document::build_scene_packet` does; and an offscreen frame that reads back the overlay draws.

use crate::composer::FrameComposer;
use crate::device::{DisplayStyle, RenderDevice, RenderOptions};
use crate::packet::{RowSpan, ScenePacket};
use crate::pick::map_buffer_sync;
use crate::snapshot::{create_depth_texture, create_tex_2d};
use laika_viewer_geometry::laika_rs::{BRep, Geometry, NurbsCurve, Point};
use laika_viewer_geometry::{CPlane, OrbitCamera};
use laika_viewer_mesh::{
    DisplayBatch, ExtractLimits, GpuVertex, InstanceRow, MarkerDot, StrokeSegment, extract_geometry,
};
use laika_viewer_model::ThemeTokens;
use std::rc::Rc;

pub(crate) const W: u32 = 320;
pub(crate) const H: u32 = 200;

fn push_row(pkt: &mut ScenePacket, b: &DisplayBatch, at: [f64; 3], dot: bool) {
    let lb = &b.local_bounds;
    let row = pkt.instances.len() as u32;
    let (v0, i0, s0, m0) = (
        pkt.vertices.len() as u32,
        pkt.indices.len() as u32,
        pkt.strokes.len() as u32,
        pkt.markers.len() as u32,
    );
    let v = b.vertices.iter().map(|v| GpuVertex {
        object_row: row,
        ..*v
    });
    pkt.vertices.extend(v);
    pkt.indices.extend(b.indices.iter().map(|i| v0 + i));
    let s = b.strokes.iter().map(|s| StrokeSegment {
        object_row: row,
        ..*s
    });
    pkt.strokes.extend(s);
    if dot {
        pkt.markers.push(MarkerDot {
            position: [lb.cx as f32, (lb.cy - lb.hy - 1.0) as f32, lb.cz as f32],
            radius_px: 4.0,
            color_rgba: 0xff20_40c0,
            normal_oct: 0x8000_8001,
            object_row: row,
            sub_id: 0,
        });
    }
    let (crv, srf) = pkt.nurbs.append_entity(&b.nurbs, row, None);
    pkt.row_spans.push(RowSpan {
        vtx: [v0, pkt.vertices.len() as u32],
        idx: [i0, pkt.indices.len() as u32],
        strk: [s0, pkt.strokes.len() as u32],
        mrk: [m0, pkt.markers.len() as u32],
        nurbs_crv: crv,
        nurbs_srf: srf,
    });
    pkt.instances.push(InstanceRow {
        tint_rgba: [0.6 + (row % 7) as f32 * 0.05, 0.8, 1.0, 1.0],
        ..InstanceRow::default()
    });
    pkt.world_translations_mm.push(at);
}

/// A `32 × 32` wall of touching `200 mm` bricks at `y = 0`, `crowd` bricks behind it, one CAD
/// point on each brick's front face, and `24` NURBS curves in the `xz` plane, `16` behind the wall
/// and `8` in front of it.
pub(crate) fn assembly(crowd: u32) -> ScenePacket {
    let (c, e, lim) = ([0.8, 0.7, 0.6, 1.0], [0.1; 4], ExtractLimits::default());
    let brep = Geometry::BRep(Rc::new(BRep::create_box(200.0, 200.0, 200.0)));
    let brick = extract_geometry(&brep, 0, c, e, lim).unwrap();
    let pts: Vec<Point> = (0..7)
        .map(|k| Point::new(150.0 * f64::from(k), 0.0, 120.0 * f64::from(k % 2)))
        .collect();
    let crv = Geometry::NurbsCurve(Rc::new(NurbsCurve::create(false, 3, &pts)));
    let curve = extract_geometry(&crv, 0, c, e, lim).unwrap();
    assert!(!curve.nurbs.curves.is_empty());
    let mut pkt = ScenePacket {
        revision: 1,
        geom_revision: 1,
        ..ScenePacket::default()
    };
    for (x, z) in (0..32 * 32).map(|i| (i % 32, i / 32)) {
        let at = [200.0 * f64::from(x), 0.0, 200.0 * f64::from(z)];
        push_row(&mut pkt, &brick, at, true);
    }
    for i in 0..crowd {
        let (x, z, y) = (i % 21, (i / 21) % 21, i / 441);
        let at = [
            300.0 * f64::from(x),
            600.0 + 300.0 * f64::from(y),
            300.0 * f64::from(z),
        ];
        push_row(&mut pkt, &brick, at, true);
    }
    for k in 0..24 {
        let y = if k < 16 { 900.0 } else { -700.0 };
        let at = [
            1400.0 + 400.0 * f64::from(k % 8),
            y,
            2000.0 + 700.0 * f64::from(k / 8),
        ];
        push_row(&mut pkt, &curve, at, false);
    }
    pkt.opaque_index_count = pkt.indices.len() as u32;
    pkt
}

/// Level camera `distance` metres in front of the wall, looking along `+y` at `(x, 0, 3.1)` m.
pub(crate) fn front(x: f64, distance: f64) -> OrbitCamera {
    OrbitCamera {
        target_m: [x, 0.0, 3.1],
        distance_m: distance,
        yaw_rad: -std::f64::consts::FRAC_PI_2,
        pitch_rad: 0.0,
        ..OrbitCamera::default()
    }
}

pub(crate) fn opts(style: DisplayStyle, sec: Option<[f64; 4]>) -> RenderOptions {
    RenderOptions::from_legacy(style, 1.0, sec, true, false)
}

/// One frame's pixels, the `128` overlay argument words and the kinds it culled.
pub(crate) type Frame = (Vec<u8>, Vec<u32>, [bool; 3]);

/// One viewport's composer and targets, kept across frames like the live viewer.
pub(crate) struct OverlayFrames {
    pub(crate) comp: FrameComposer,
    color: wgpu::Texture,
    views: [wgpu::TextureView; 2],
    read: [wgpu::Buffer; 2],
}

impl OverlayFrames {
    /// `mode`: `0` draws every overlay, `1` culls against the frustum, `2` also the ink pyramid.
    /// Every scene is worth culling here, however small.
    pub(crate) fn new(rd: &RenderDevice, mode: u32) -> Self {
        let fmt = wgpu::TextureFormat::Rgba8Unorm;
        let mut comp = FrameComposer::new(rd, fmt);
        let o = &mut comp.gpu.overlay;
        (o.enabled, o.occlusion, o.min_items, o.hzb_min_items) = (mode > 0, mode > 1, 0, 0);
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let color = create_tex_2d(&rd.device, "ov-color", W, H, fmt, usage);
        let depth = create_depth_texture(&rd.device, W, H);
        let views = [&color, &depth].map(|t| t.create_view(&Default::default()));
        let read = [u64::from(4 * W * H), 512].map(|size| {
            rd.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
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

    pub(crate) fn draw(
        &mut self,
        rd: &RenderDevice,
        pkt: &ScenePacket,
        cam: &OrbitCamera,
        opts: &RenderOptions,
    ) -> Frame {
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
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * W),
            rows_per_image: Some(H),
        };
        let buffer = &self.read[0];
        let dst = wgpu::TexelCopyBufferInfo { buffer, layout };
        enc.copy_texture_to_buffer(self.color.as_image_copy(), dst, self.color.size());
        let args = self.comp.gpu.overlay.args_buf();
        enc.copy_buffer_to_buffer(args, 0, &self.read[1], 0, 512);
        rd.queue.submit(Some(enc.finish()));
        let px = map_buffer_sync(&rd.device, &self.read[0]).unwrap();
        let words = map_buffer_sync(&rd.device, &self.read[1]).unwrap();
        let live = self.comp.gpu.overlay.live();
        (px, bytemuck::cast_slice(&words).to_vec(), live)
    }

    /// Items of `kind` the frame drew: kept ids or whole pages, everything when it did not cull.
    pub(crate) fn drawn(&self, fr: &Frame, kind: u32) -> u32 {
        let slots = self.comp.gpu.overlay.slots().iter().enumerate();
        let of = slots.filter(|(_, s)| s.kind == kind);
        let live = fr.2[kind as usize];
        let n = |s: usize, items: u32| match live {
            true => fr.1[24 + 8 * s + 1] + fr.1[24 + 8 * s + 5],
            false => items,
        };
        of.map(|(s, slot)| n(s, slot.items)).sum()
    }
}
