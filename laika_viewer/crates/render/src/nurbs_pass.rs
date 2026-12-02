//! GPU shader-side NURBS curve & surface pass (`NurbsGpuPass`) and `128 MiB`-paged VBO
//! chunk uploader (`upload_vbo_chunks`) keeping `12M+` point clouds and `5M+` curves/meshes
//! safely below WebGPU's `256 MiB` per-buffer validation ceiling.

use crate::pipelines::{bgl_entry, build_pipeline_with_topo, empty_buf, upload_or_dummy};
use crate::shaders::{NURBS_CURVE_WGSL, NURBS_SURF_WGSL};
use bytemuck::Zeroable;
use laika_viewer_mesh::{GpuCurveSpan, GpuSurfaceSpan, NurbsGpuTable};
use wgpu::util::DeviceExt;

/// `128 MiB` per-buffer ceiling (half of WebGPU's `256 MiB` `max_buffer_size`).
pub const MAX_VBO_CHUNK_BYTES: usize = 128 * 1024 * 1024;

/// Split large `Pod` arrays into `<= 128 MiB` `VERTEX` buffers so `10M+` point clouds never panic.
pub(crate) fn upload_vbo_chunks<T: bytemuck::Pod>(
    dev: &wgpu::Device,
    label: &str,
    slice: &[T],
    min_bytes: u64,
) -> Vec<(wgpu::Buffer, u32)> {
    let usage = wgpu::BufferUsages::VERTEX;
    if slice.is_empty() {
        return vec![(empty_buf(dev, label, usage, min_bytes), 0)];
    }
    let elem = core::mem::size_of::<T>().max(1);
    let max_elems = (MAX_VBO_CHUNK_BYTES / elem).max(1);
    slice
        .chunks(max_elems)
        .map(|chunk| {
            let buf = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(chunk),
                usage,
            });
            (buf, chunk.len() as u32)
        })
        .collect()
}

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
    counts: [u32; 3], // [total_curve_segs, opaque_surf_quads, total_surf_quads]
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
            surf_opaque: build_pipeline_with_topo(
                dev,
                &surf_pl,
                "nurbs-surf",
                NURBS_SURF_WGSL,
                &[],
                fmt,
                true,
                false,
                tri,
            ),
            surf_trans: build_pipeline_with_topo(
                dev,
                &surf_pl,
                "nurbs-trans",
                NURBS_SURF_WGSL,
                &[],
                fmt,
                false,
                true,
                tri,
            ),
            curve_ribbon: build_pipeline_with_topo(
                dev,
                &curve_pl,
                "ribbon",
                NURBS_CURVE_WGSL,
                &[],
                fmt,
                false,
                true,
                tri,
            ),
            bgl,
            bg,
            cv_buf,
            knot_buf,
            curve_buf,
            surf_buf,
            counts: [0; 3],
        }
    }

    pub fn upload(&mut self, dev: &wgpu::Device, tbl: &NurbsGpuTable) {
        let ssbo = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        self.cv_buf = if tbl.cvs.is_empty() {
            upload_or_dummy(dev, "nurbs-cvs", &[[0.0_f32; 4]], ssbo, 16)
        } else {
            upload_or_dummy(dev, "nurbs-cvs", &tbl.cvs, ssbo, 16)
        };
        self.knot_buf = if tbl.knots.is_empty() {
            upload_or_dummy(dev, "nurbs-knots", &[0.0_f32, 1.0], ssbo, 16)
        } else {
            upload_or_dummy(dev, "nurbs-knots", &tbl.knots, ssbo, 16)
        };
        self.curve_buf = if tbl.curves.is_empty() {
            upload_or_dummy(dev, "nurbs-curves", &[GpuCurveSpan::zeroed()], ssbo, 48)
        } else {
            upload_or_dummy(dev, "nurbs-curves", &tbl.curves, ssbo, 48)
        };
        self.surf_buf = if tbl.surfaces.is_empty() {
            upload_or_dummy(dev, "nurbs-surfs", &[GpuSurfaceSpan::zeroed()], ssbo, 64)
        } else {
            upload_or_dummy(dev, "nurbs-surfs", &tbl.surfaces, ssbo, 64)
        };
        self.bg = make_nurbs_bg(
            dev,
            &self.bgl,
            [
                &self.cv_buf,
                &self.knot_buf,
                &self.curve_buf,
                &self.surf_buf,
            ],
        );
        self.counts = [
            tbl.total_curve_segs,
            tbl.opaque_surf_quads,
            tbl.total_surf_quads,
        ];
    }

    pub fn curve_segs(&self) -> u32 {
        self.counts[0]
    }

    pub fn total_surf_quads(&self) -> u32 {
        self.counts[2]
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
        let [_, opaque_q, total_q] = self.counts;
        if total_q == 0 {
            return;
        }
        pass.set_bind_group(0, frame_bg, &[]);
        pass.set_bind_group(1, &self.bg, &[]);
        if opaque_q > 0 {
            let p = if xray || opacity < 0.999 {
                &self.surf_trans
            } else {
                &self.surf_opaque
            };
            pass.set_pipeline(p);
            pass.draw(0..6, 0..opaque_q);
        }
        if total_q > opaque_q {
            pass.set_pipeline(&self.surf_trans);
            pass.draw(0..6, opaque_q..total_q);
        }
    }

    pub fn draw_curves<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        frame_bg: &'a wgpu::BindGroup,
        depth_bg: &'a wgpu::BindGroup,
    ) {
        if self.counts[0] > 0 {
            pass.set_pipeline(&self.curve_ribbon);
            pass.set_bind_group(0, frame_bg, &[]);
            pass.set_bind_group(1, &self.bg, &[]);
            pass.set_bind_group(2, depth_bg, &[]);
            pass.draw(0..9, 0..self.counts[0]);
        }
    }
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

impl crate::scene_gpu::SceneGpu {
    pub fn nurbs_bind_group_layout(&self) -> &wgpu::BindGroupLayout {
        self.nurbs.bgl()
    }
    pub(crate) fn opaque_index_count(&self) -> u32 {
        self.counts[1]
    }
    pub(crate) fn marker_count(&self) -> u32 {
        self.counts[3]
    }
    pub(crate) fn has_point_cloud(&self) -> bool {
        self.has_cloud
    }
    pub fn write_instances(
        &self,
        rd: &crate::device::RenderDevice,
        rows: &[laika_viewer_mesh::InstanceRow],
    ) {
        if !rows.is_empty() {
            rd.queue
                .write_buffer(&self.instance_buf, 0, bytemuck::cast_slice(rows));
        }
    }
}
