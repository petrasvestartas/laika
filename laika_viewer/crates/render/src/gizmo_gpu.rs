//! `4x MSAA` 3D Gumball tile overlay (`GizmoOverlayGpu`) rendered into a monotonically
//! grown offscreen sub-tile and alpha-composited on top of the CAD frame.

use crate::device::RenderDevice;
use crate::packet::GizmoDrawState;
use crate::pipelines::{
    DEPTH_FORMAT, GIZMO_MSAA_SAMPLES, bgl_entry, build_gizmo_pipelines, color_att, upload_or_dummy,
};
use crate::widget_mesh::{GizmoUniform, compute_gizmo_placement, gizmo_vertices};
use laika_viewer_geometry::OrbitCamera;

struct GizmoTile {
    size: [u32; 2],
    msaa_color: wgpu::TextureView,
    msaa_depth: wgpu::TextureView,
    resolved_color: wgpu::TextureView,
    bg: wgpu::BindGroup,
}

pub(crate) struct GizmoOverlayGpu {
    vbo: wgpu::Buffer,
    vertex_count: u32,
    ubo_buf: wgpu::Buffer,
    ubo_bg: wgpu::BindGroup,
    tex_bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    mesh_pipe: wgpu::RenderPipeline,
    composite_pipe: wgpu::RenderPipeline,
    tile: Option<GizmoTile>,
    viewport_px: Option<[u32; 2]>,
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
        let flt = wgpu::TextureSampleType::Float { filterable: true };
        let smp_ty = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let tex_bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gizmo-tex-bgl"),
            entries: &[
                crate::pass_util::tex_bgl_entry(0, flt),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: smp_ty,
                    count: None,
                },
            ],
        });
        let lin = wgpu::FilterMode::Linear;
        let sampler = dev.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("gizmo-tile-smp"),
            mag_filter: lin,
            min_filter: lin,
            ..Default::default()
        });
        let verts = gizmo_vertices();
        let vbo = upload_or_dummy(dev, "gizmo-vbo", &verts, wgpu::BufferUsages::VERTEX, 32);
        let u_use = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let ubo_buf = upload_or_dummy(dev, "gizmo-ubo", &[GizmoUniform::default()], u_use, 112);
        let ubo_bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gizmo-ubo-bg"),
            layout: &ubo_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ubo_buf.as_entire_binding(),
            }],
        });
        let (mesh_pipe, composite_pipe) =
            build_gizmo_pipelines(dev, frame_bgl, &ubo_bgl, &tex_bgl, fmt);
        Self {
            vbo,
            vertex_count: verts.len() as u32,
            ubo_buf,
            ubo_bg,
            tex_bgl,
            sampler,
            mesh_pipe,
            composite_pipe,
            tile: None,
            viewport_px: None,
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
        self.viewport_px = None;
        let Some((mut u, vp, tsz)) = gs.and_then(|s| compute_gizmo_placement(s, cam, anc, sz, ppp))
        else {
            return;
        };
        let grow_to = match &self.tile {
            Some(t) if t.size[0] >= tsz[0] && t.size[1] >= tsz[1] => None,
            Some(t) => Some([t.size[0].max(tsz[0]), t.size[1].max(tsz[1])]),
            None => Some(tsz),
        };
        if let Some(alloc_sz) = grow_to {
            self.tile = Some(alloc_gizmo_tile(
                &rd.device,
                &self.tex_bgl,
                &self.sampler,
                alloc_sz,
            ));
        }
        if let Some(tile) = &self.tile {
            u.uv_scale = [
                vp[0] as f32 / tile.size[0] as f32,
                vp[1] as f32 / tile.size[1] as f32,
                0.0,
                0.0,
            ];
        }
        rd.queue
            .write_buffer(&self.ubo_buf, 0, bytemuck::bytes_of(&u));
        self.viewport_px = Some(vp);
    }

    pub fn draw(
        &self,
        enc: &mut wgpu::CommandEncoder,
        f_bg: &wgpu::BindGroup,
        dst: &wgpu::TextureView,
    ) {
        let (Some(tile), Some([vp_w, vp_h])) = (&self.tile, self.viewport_px) else {
            return;
        };
        let clr_d = wgpu::Operations {
            load: wgpu::LoadOp::Clear(0.0),
            store: wgpu::StoreOp::Store,
        };
        {
            let c_att = [color_att(
                &tile.msaa_color,
                Some(&tile.resolved_color),
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            )];
            let d_att = wgpu::RenderPassDepthStencilAttachment {
                view: &tile.msaa_depth,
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
            p.set_pipeline(&self.mesh_pipe);
            p.set_bind_group(0, f_bg, &[]);
            p.set_bind_group(1, &self.ubo_bg, &[]);
            p.set_vertex_buffer(0, self.vbo.slice(..));
            p.draw(0..self.vertex_count, 0..1);
        }
        let c_att = [color_att(dst, None, wgpu::LoadOp::Load)];
        let mut comp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("gizmo-composite"),
            color_attachments: &c_att,
            ..Default::default()
        });
        comp.set_pipeline(&self.composite_pipe);
        comp.set_bind_group(0, f_bg, &[]);
        comp.set_bind_group(1, &self.ubo_bg, &[]);
        comp.set_bind_group(2, &tile.bg, &[]);
        comp.draw(0..6, 0..1);
    }
}

fn alloc_gizmo_tile(
    dev: &wgpu::Device,
    tex_bgl: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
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
    let rt = wgpu::TextureUsages::RENDER_ATTACHMENT;
    let rgba = wgpu::TextureFormat::Rgba8Unorm;
    let msaa_color = mk("gizmo-msaa-c", rgba, GIZMO_MSAA_SAMPLES, rt);
    let msaa_depth = mk("gizmo-msaa-d", DEPTH_FORMAT, GIZMO_MSAA_SAMPLES, rt);
    let resolved_color = mk(
        "gizmo-res",
        rgba,
        1,
        rt | wgpu::TextureUsages::TEXTURE_BINDING,
    );
    let bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("gizmo-tile-bg"),
        layout: tex_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&resolved_color),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    GizmoTile {
        size: [w, h],
        msaa_color,
        msaa_depth,
        resolved_color,
        bg,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_geometry::{ARM, Gizmo};

    #[test]
    fn gizmo_mesh_is_finite_bounded_and_covers_all_13_handles() {
        let verts = gizmo_vertices();
        assert!(verts.len() > 5_000 && verts.len() < 24_000);
        let mut seen = [false; 13];
        for v in verts {
            seen[v.handle_id as usize] = true;
            assert!(v.pos_px.iter().all(|c| c.abs() <= ARM as f32 + 3.0));
            assert!(v.normal.iter().all(|c| c.is_finite()));
        }
        assert!(seen.into_iter().all(|b| b));
    }

    #[test]
    fn tile_keeps_a_whole_pixel_ratio_on_dense_screens() {
        let state = GizmoDrawState {
            gizmo: Gizmo::world_at([0.0; 3]),
            active_handle: None,
        };
        let cam = OrbitCamera::default();
        for ppp in [1.0_f32, 1.5, 2.0, 3.0, 4.0] {
            let size = [(1800.0 * ppp) as u32, (1000.0 * ppp) as u32];
            let (u, vp, _) = compute_gizmo_placement(&state, &cam, [0.0; 3], size, ppp).unwrap();
            let ratio = f64::from(vp[0]) / (f64::from(u.canvas_rect[2]) * 0.5 * f64::from(size[0]));
            assert!((ratio - ratio.round()).abs() < 1.0e-3, "{ppp}: {ratio}");
        }
    }
}
