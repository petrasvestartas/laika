//! GPU shader-side NURBS curve & surface pass (`NurbsGpuPass`) reusing SSBO capacity via
//! `write_or_grow_buf` and rebuilding `@group(1)` bind groups ONLY when a buffer grows.

use crate::device::RenderDevice;
use crate::pass_util::write_or_grow_buf;
use crate::pipelines::{PipelineSpec, bgl_entry, build_spec_pipeline, upload_or_dummy};
use crate::shaders::{NURBS_CURVE_WGSL, NURBS_SURF_WGSL};
use bytemuck::Zeroable;
use laika_viewer_mesh::{GpuCurveSpan, GpuSurfaceSpan, NurbsGpuTable};

/// `128 MiB` per-buffer ceiling (half of WebGPU's `256 MiB` `max_buffer_size`).
pub const MAX_VBO_CHUNK_BYTES: usize = 128 * 1024 * 1024;

/// `@group(1)` SSBOs (`cvs`, `knots`, `curves`, `surfaces`) and pipelines for GPU NURBS evaluation.
pub struct NurbsGpuPass {
    bgl: wgpu::BindGroupLayout,
    bg: wgpu::BindGroup,
    cv_buf: wgpu::Buffer,
    knot_buf: wgpu::Buffer,
    curve_buf: wgpu::Buffer,
    surf_buf: wgpu::Buffer,
    surf_opaque: wgpu::RenderPipeline,
    surf_trans: wgpu::RenderPipeline,
    curve_ribbon: wgpu::RenderPipeline,
    total_curve_segs: u32,
    opaque_surf_quads: u32,
    total_surf_quads: u32,
}

impl NurbsGpuPass {
    pub fn new(
        dev: &wgpu::Device,
        frame_bgl: &wgpu::BindGroupLayout,
        depth_bgl: &wgpu::BindGroupLayout,
        fmt: wgpu::TextureFormat,
    ) -> Self {
        let ro = wgpu::BufferBindingType::Storage { read_only: true };
        let entries = [
            bgl_entry(0, ro),
            bgl_entry(1, ro),
            bgl_entry(2, ro),
            bgl_entry(3, ro),
        ];
        let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("nurbs-bgl"),
            entries: &entries,
        });
        let surf_pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("nurbs-surf-pl"),
            bind_group_layouts: &[Some(frame_bgl), Some(&bgl)],
            immediate_size: 0,
        });
        let curve_pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("nurbs-curve-pl"),
            bind_group_layouts: &[Some(frame_bgl), Some(&bgl), Some(depth_bgl)],
            immediate_size: 0,
        });
        let ssbo = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let cv_buf = upload_or_dummy(dev, "nurbs-cvs", &[[0.0_f32; 4]], ssbo, 16);
        let knot_buf = upload_or_dummy(dev, "nurbs-knots", &[0.0_f32, 1.0], ssbo, 16);
        let curve_buf = upload_or_dummy(dev, "nurbs-curves", &[GpuCurveSpan::zeroed()], ssbo, 48);
        let surf_buf = upload_or_dummy(dev, "nurbs-surfs", &[GpuSurfaceSpan::zeroed()], ssbo, 64);
        let bg = make_nurbs_bg(dev, &bgl, [&cv_buf, &knot_buf, &curve_buf, &surf_buf]);
        let tri = wgpu::PrimitiveTopology::TriangleList;
        Self {
            surf_opaque: build_spec_pipeline(
                dev,
                &surf_pl,
                PipelineSpec {
                    label: "nurbs-surf",
                    wgsl: NURBS_SURF_WGSL,
                    buffers: &[],
                    format: fmt,
                    depth_write: Some(true),
                    alpha_blend: false,
                    topology: tri,
                },
            ),
            surf_trans: build_spec_pipeline(
                dev,
                &surf_pl,
                PipelineSpec {
                    label: "nurbs-trans",
                    wgsl: NURBS_SURF_WGSL,
                    buffers: &[],
                    format: fmt,
                    depth_write: Some(false),
                    alpha_blend: true,
                    topology: tri,
                },
            ),
            curve_ribbon: build_spec_pipeline(
                dev,
                &curve_pl,
                PipelineSpec {
                    label: "nurbs-curve",
                    wgsl: NURBS_CURVE_WGSL,
                    buffers: &[],
                    format: fmt,
                    depth_write: None,
                    alpha_blend: true,
                    topology: tri,
                },
            ),
            bgl,
            bg,
            cv_buf,
            knot_buf,
            curve_buf,
            surf_buf,
            total_curve_segs: 0,
            opaque_surf_quads: 0,
            total_surf_quads: 0,
        }
    }

    pub fn upload(&mut self, rd: &RenderDevice, tbl: &NurbsGpuTable) {
        let ssbo = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let mut rebind = false;
        if !tbl.cvs.is_empty() {
            rebind |= write_or_grow_buf(rd, &mut self.cv_buf, "nurbs-cvs", &tbl.cvs, ssbo, 16);
        }
        if !tbl.knots.is_empty() {
            rebind |=
                write_or_grow_buf(rd, &mut self.knot_buf, "nurbs-knots", &tbl.knots, ssbo, 16);
        }
        rebind |= sync_span_buf(rd, &mut self.curve_buf, "nurbs-curves", &tbl.curves, 48);
        rebind |= sync_span_buf(rd, &mut self.surf_buf, "nurbs-surfs", &tbl.surfaces, 64);
        if rebind {
            self.bg = make_nurbs_bg(
                &rd.device,
                &self.bgl,
                [
                    &self.cv_buf,
                    &self.knot_buf,
                    &self.curve_buf,
                    &self.surf_buf,
                ],
            );
        }
        self.total_curve_segs = tbl.total_curve_segs;
        self.opaque_surf_quads = tbl.opaque_surf_quads;
        self.total_surf_quads = tbl.total_surf_quads;
    }

    pub fn curve_segs(&self) -> u32 {
        self.total_curve_segs
    }

    pub fn total_surf_quads(&self) -> u32 {
        self.total_surf_quads
    }

    pub fn bgl(&self) -> &wgpu::BindGroupLayout {
        &self.bgl
    }

    pub fn bg(&self) -> &wgpu::BindGroup {
        &self.bg
    }

    pub fn draw_surfaces<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        frame_bg: &'a wgpu::BindGroup,
        xray: bool,
        opacity: f32,
    ) {
        if self.total_surf_quads == 0 {
            return;
        }
        pass.set_bind_group(0, frame_bg, &[]);
        pass.set_bind_group(1, &self.bg, &[]);
        if self.opaque_surf_quads > 0 {
            let p = if xray || opacity < 0.999 {
                &self.surf_trans
            } else {
                &self.surf_opaque
            };
            pass.set_pipeline(p);
            pass.draw(0..6, 0..self.opaque_surf_quads);
        }
        if self.total_surf_quads > self.opaque_surf_quads {
            pass.set_pipeline(&self.surf_trans);
            pass.draw(0..6, self.opaque_surf_quads..self.total_surf_quads);
        }
    }

    pub fn draw_curves<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        frame_bg: &'a wgpu::BindGroup,
        depth_bg: &'a wgpu::BindGroup,
    ) {
        if self.total_curve_segs > 0 {
            pass.set_pipeline(&self.curve_ribbon);
            self.bind_curves(pass, frame_bg, depth_bg);
            pass.draw(0..9, 0..self.total_curve_segs);
        }
    }

    /// The curve bind groups at `0..3`, shared with the culled draw (`overlay_draw.rs`).
    pub(crate) fn bind_curves<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        frame_bg: &'a wgpu::BindGroup,
        depth_bg: &'a wgpu::BindGroup,
    ) {
        pass.set_bind_group(0, frame_bg, &[]);
        pass.set_bind_group(1, &self.bg, &[]);
        pass.set_bind_group(2, depth_bg, &[]);
    }

    pub(crate) fn curve_pipe(&self) -> &wgpu::RenderPipeline {
        &self.curve_ribbon
    }
}

/// Write `spans` into `buf` and fill any trailing capacity with `0xFF` so WGSL `arrayLength`
/// binary search (`prefix_segs` / `prefix_quads`) always bounds active spans accurately.
fn sync_span_buf<T: bytemuck::Pod>(
    rd: &RenderDevice,
    buf: &mut wgpu::Buffer,
    label: &str,
    spans: &[T],
    min_bytes: u64,
) -> bool {
    if spans.is_empty() {
        return false;
    }
    let ssbo = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
    let grew = write_or_grow_buf(rd, buf, label, spans, ssbo, min_bytes);
    let used = (core::mem::size_of_val(spans)) as u64;
    if buf.size() > used {
        let pad = vec![0xFF_u8; (buf.size() - used) as usize];
        rd.queue.write_buffer(buf, used, &pad);
    }
    grew
}

fn make_nurbs_bg(
    dev: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    bufs: [&wgpu::Buffer; 4],
) -> wgpu::BindGroup {
    let entries = [0, 1, 2, 3].map(|b| wgpu::BindGroupEntry {
        binding: b as u32,
        resource: bufs[b].as_entire_binding(),
    });
    dev.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("nurbs-bg"),
        layout,
        entries: &entries,
    })
}
