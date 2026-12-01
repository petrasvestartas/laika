//! CPU-to-GPU scene batch (`ScenePacket`), GPU buffer upload helpers (`UploadedGeometry`),
//! and `4x MSAA` 3D Gumball tile overlay (`GizmoDrawState`, `GizmoOverlayGpu`).

use crate::device::RenderDevice;
use crate::pipelines::{
    DEPTH_FORMAT, GIZMO_MSAA_SAMPLES, bgl_entry, build_gizmo_pipelines, color_att, upload_or_dummy,
};
use crate::widget_mesh::{GizmoUniform, compute_gizmo_placement, gizmo_vertices};
use laika_viewer_geometry::{Gizmo, GizmoHandle, OrbitCamera};
use laika_viewer_mesh::{GpuVertex, InstanceRow, MarkerDot, StrokeSegment};

#[derive(Clone, Debug, Default)]
pub struct ScenePacket {
    pub revision: u64,
    pub vertices: Vec<GpuVertex>,
    pub indices: Vec<u32>,
    pub strokes: Vec<StrokeSegment>,
    pub markers: Vec<MarkerDot>,
    pub instances: Vec<InstanceRow>,
    pub world_translations_mm: Vec<[f64; 3]>,
}

/// Optional 3D Gumball overlay state for the current frame.
#[derive(Clone, Debug)]
pub struct GizmoDrawState {
    pub gizmo: Gizmo,
    pub active_handle: Option<GizmoHandle>,
}

pub(crate) struct UploadedGeometry {
    pub instance_buf: wgpu::Buffer,
    pub vertex_buf: wgpu::Buffer,
    pub index_buf: wgpu::Buffer,
    pub stroke_buf: wgpu::Buffer,
    pub marker_buf: wgpu::Buffer,
    pub index_count: u32,
    pub stroke_count: u32,
    pub marker_count: u32,
}

impl ScenePacket {
    pub(crate) fn upload_buffers(&self, dev: &wgpu::Device) -> UploadedGeometry {
        let rows = if self.instances.is_empty() {
            vec![InstanceRow::default()]
        } else {
            self.instances.clone()
        };
        let ssbo = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let (vbo, ibo) = (wgpu::BufferUsages::VERTEX, wgpu::BufferUsages::INDEX);
        UploadedGeometry {
            instance_buf: upload_or_dummy(dev, "instances-ssbo", &rows, ssbo, 80),
            vertex_buf: upload_or_dummy(dev, "mesh-vbo", &self.vertices, vbo, 24),
            index_buf: upload_or_dummy(dev, "mesh-ibo", &self.indices, ibo, 16),
            stroke_buf: upload_or_dummy(dev, "stroke-vbo", &self.strokes, vbo, 48),
            marker_buf: upload_or_dummy(dev, "marker-vbo", &self.markers, vbo, 32),
            index_count: self.indices.len() as u32,
            stroke_count: self.strokes.len() as u32,
            marker_count: self.markers.len() as u32,
        }
    }
}

struct GizmoTile {
    size: [u32; 2],
    views: [wgpu::TextureView; 3], // [msaa_color, msaa_depth, resolved]
    bg: wgpu::BindGroup,
}

pub(crate) struct GizmoOverlayGpu {
    mesh: (wgpu::Buffer, u32),
    ubo: (wgpu::Buffer, wgpu::BindGroup),
    tex_bgl: wgpu::BindGroupLayout,
    pipes: (wgpu::RenderPipeline, wgpu::RenderPipeline),
    tile: Option<GizmoTile>,
    vp: Option<[u32; 2]>,
}

impl GizmoOverlayGpu {
    pub fn new(
        dev: &wgpu::Device,
        frame_bgl: &wgpu::BindGroupLayout,
        fmt: wgpu::TextureFormat,
    ) -> Self {
        let ubo_bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gizmo-ubo-bgl"),
            entries: &[bgl_entry(0, wgpu::BufferBindingType::Uniform)],
        });
        let tex_ty = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let smp_ty = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let frag = wgpu::ShaderStages::FRAGMENT;
        let tex_bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gizmo-tex-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: frag,
                    ty: tex_ty,
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: frag,
                    ty: smp_ty,
                    count: None,
                },
            ],
        });
        let verts = gizmo_vertices();
        let vbo = upload_or_dummy(dev, "gizmo-vbo", &verts, wgpu::BufferUsages::VERTEX, 32);
        let u_use = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let ubo = upload_or_dummy(dev, "gizmo-ubo", &[GizmoUniform::default()], u_use, 112);
        let ubo_bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gizmo-ubo-bg"),
            layout: &ubo_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ubo.as_entire_binding(),
            }],
        });
        let pipes = build_gizmo_pipelines(dev, frame_bgl, &ubo_bgl, &tex_bgl, fmt);
        Self {
            mesh: (vbo, verts.len() as u32),
            ubo: (ubo, ubo_bg),
            tex_bgl,
            pipes,
            tile: None,
            vp: None,
        }
    }

    pub fn prepare(
        &mut self,
        rd: &RenderDevice,
        gs: Option<&GizmoDrawState>,
        cam: &OrbitCamera,
        anc: [f64; 3],
        sz: [u32; 2],
        ppp: f32,
    ) {
        self.vp = None;
        let Some((u, vp, tsz)) = gs.and_then(|s| compute_gizmo_placement(s, cam, anc, sz, ppp))
        else {
            return;
        };
        if self.tile.as_ref().is_none_or(|t| t.size != tsz) {
            self.tile = Some(alloc_gizmo_tile(&rd.device, &self.tex_bgl, tsz));
        }
        rd.queue
            .write_buffer(&self.ubo.0, 0, bytemuck::bytes_of(&u));
        self.vp = Some(vp);
    }

    pub fn draw(
        &self,
        enc: &mut wgpu::CommandEncoder,
        f_bg: &wgpu::BindGroup,
        dst: &wgpu::TextureView,
    ) {
        let (Some(tile), Some([vp_w, vp_h])) = (&self.tile, self.vp) else {
            return;
        };
        let clr_d = wgpu::Operations {
            load: wgpu::LoadOp::Clear(0.0),
            store: wgpu::StoreOp::Store,
        };
        {
            let c_att = [color_att(
                &tile.views[0],
                Some(&tile.views[2]),
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            )];
            let d_att = wgpu::RenderPassDepthStencilAttachment {
                view: &tile.views[1],
                depth_ops: Some(clr_d),
                stencil_ops: None,
            };
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gizmo-msaa"),
                color_attachments: &c_att,
                depth_stencil_attachment: Some(d_att),
                ..Default::default()
            });
            p.set_viewport(0.0, 0.0, vp_w as f32, vp_h as f32, 0.0, 1.0);
            p.set_pipeline(&self.pipes.0);
            p.set_bind_group(0, f_bg, &[]);
            p.set_bind_group(1, &self.ubo.1, &[]);
            p.set_vertex_buffer(0, self.mesh.0.slice(..));
            p.draw(0..self.mesh.1, 0..1);
        }
        let c_att = [color_att(dst, None, wgpu::LoadOp::Load)];
        let mut comp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("gizmo-composite"),
            color_attachments: &c_att,
            ..Default::default()
        });
        comp.set_pipeline(&self.pipes.1);
        comp.set_bind_group(0, f_bg, &[]);
        comp.set_bind_group(1, &self.ubo.1, &[]);
        comp.set_bind_group(2, &tile.bg, &[]);
        comp.draw(0..6, 0..1);
    }
}

fn alloc_gizmo_tile(
    dev: &wgpu::Device,
    tex_bgl: &wgpu::BindGroupLayout,
    [w, h]: [u32; 2],
) -> GizmoTile {
    let size = wgpu::Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let mk = |lbl, format, sample_count, usage| {
        dev.create_texture(&wgpu::TextureDescriptor {
            label: Some(lbl),
            size,
            mip_level_count: 1,
            sample_count,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&Default::default())
    };
    let (rt, rgba) = (
        wgpu::TextureUsages::RENDER_ATTACHMENT,
        wgpu::TextureFormat::Rgba8Unorm,
    );
    let views = [
        mk("gizmo-msaa-c", rgba, GIZMO_MSAA_SAMPLES, rt),
        mk("gizmo-msaa-d", DEPTH_FORMAT, GIZMO_MSAA_SAMPLES, rt),
        mk(
            "gizmo-res",
            rgba,
            1,
            rt | wgpu::TextureUsages::TEXTURE_BINDING,
        ),
    ];
    let lin = wgpu::FilterMode::Linear;
    let smp = dev.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: lin,
        min_filter: lin,
        ..Default::default()
    });
    let bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("gizmo-tile-bg"),
        layout: tex_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&views[2]),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&smp),
            },
        ],
    });
    GizmoTile {
        size: [w, h],
        views,
        bg,
    }
}
