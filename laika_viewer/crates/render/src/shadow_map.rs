//! `ShadowMap`: cached reverse-Z `Depth32Float` key-light shadow map. Its orthographic light frustum
//! is fitted to the visible solids' world `AABB`, so it does not move or shimmer while the camera
//! orbits; the depth-only caster pass reruns only when its `ShadowKey` changes.

use crate::pipelines::{DEPTH_FORMAT, bgl_entry};
use crate::scene_gpu::SceneGpu;

pub const SHADOW_SIZE: u32 = 2048;
/// Unit direction toward the key light: `55°` above the ground, between the default camera
/// (azimuth `240°`) and its left (`150°`), so shadows fall back and to the right of objects.
pub const KEY_LIGHT_DIR: [f64; 3] = [-0.5507, -0.1502, 0.8211];

/// Everything the shadow map's contents depend on; the camera is deliberately absent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowKey {
    pub doc_id: u64,
    /// `ScenePacket::placement_key`: a selection or colour edit does not move a caster.
    pub revision: u64,
    pub geom_revision: u64,
    pub anchor_mm: [f64; 3],
    pub bounds: Option<([f64; 3], [f64; 3])>,
    pub light_dir: [f64; 3],
    pub clip_planes: [[f64; 4]; crate::device::MAX_CLIP_PLANES],
    pub clip_count: usize,
}

/// Column-major reverse-Z orthographic light view-projection over anchor-relative millimetres whose
/// clip volume encloses `lo..hi` (`1` = light-side near plane, `0` = far), plus its texel size (`mm`).
pub fn fit_light_frustum(
    [lo, hi]: [[f64; 3]; 2],
    anchor: [f64; 3],
    dir: [f64; 3],
) -> ([f32; 16], f64) {
    let unit = |v: [f64; 3]| {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
            .sqrt()
            .max(1.0e-12);
        v.map(|c| c / l)
    };
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let fwd = unit(dir.map(|c| -c));
    let side = if fwd[2].abs() > 0.999 {
        [1.0, 0.0, 0.0]
    } else {
        unit(cross(fwd, [0.0, 0.0, 1.0]))
    };
    let up = cross(side, fwd);
    let centre: [f64; 3] = core::array::from_fn(|k| 0.5 * (lo[k] + hi[k]) - anchor[k]);
    let half: [f64; 3] = core::array::from_fn(|k| (0.5 * (hi[k] - lo[k])).max(0.0));
    // Arvo: the box's half-extent along a unit axis is the sum of |axis_k| * half_k.
    let reach = |a: [f64; 3]| (0..3).map(|k| a[k].abs() * half[k]).sum::<f64>();
    let (sx, sy) = (reach(side).max(1.0) * 1.02, reach(up).max(1.0) * 1.02);
    let sz = reach(fwd).max(1.0) * 1.05;
    let rows = [
        side.map(|c| c / sx),
        up.map(|c| c / sy),
        fwd.map(|c| -0.5 * c / sz),
    ];
    let offs = [
        -dot(centre, side) / sx,
        -dot(centre, up) / sy,
        0.5 + 0.5 * dot(centre, fwd) / sz,
    ];
    let mut m = [0.0_f32; 16];
    for (r, (row, off)) in rows.iter().zip(offs).enumerate() {
        for c in 0..3 {
            m[c * 4 + r] = row[c] as f32;
        }
        m[12 + r] = off as f32;
    }
    m[15] = 1.0;
    (m, 2.0 * sx.max(sy) / f64::from(SHADOW_SIZE))
}

/// Shadow texture, comparison sampler, depth-only caster pipelines and the cache key.
pub struct ShadowMap {
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    caster_bg: wgpu::BindGroup,
    depth_only: wgpu::RenderPipeline,
    clipped: wgpu::RenderPipeline,
    /// `[depth_only, clipped]` pulling GPU scene v2 vertices.
    pulled: [wgpu::RenderPipeline; 2],
    key: Option<ShadowKey>,
    draws: u64,
}

impl ShadowMap {
    pub fn new(
        dev: &wgpu::Device,
        module: &wgpu::ShaderModule,
        frame_bgl: &wgpu::BindGroupLayout,
        light_ubo: &wgpu::Buffer,
    ) -> Self {
        let tex = crate::pass_util::create_tex_2d(
            dev,
            "key-shadow-map",
            SHADOW_SIZE,
            SHADOW_SIZE,
            DEPTH_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let linear = wgpu::FilterMode::Linear;
        let sampler = dev.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("key-shadow-cmp"),
            mag_filter: linear,
            min_filter: linear,
            compare: Some(wgpu::CompareFunction::GreaterEqual),
            ..Default::default()
        });
        let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("caster-bgl"),
            entries: &[bgl_entry(0, wgpu::BufferBindingType::Uniform)],
        });
        let caster_bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("caster-bg"),
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: light_ubo.as_entire_binding(),
            }],
        });
        let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("caster-layout"),
            bind_group_layouts: &[Some(frame_bgl), Some(&bgl)],
            immediate_size: 0,
        });
        let pull = crate::scene2_pipes::pull_bgl(dev);
        let pull_layout = crate::scene2_pipes::layout(dev, &[frame_bgl, &bgl, &pull]);
        Self {
            view: tex.create_view(&Default::default()),
            sampler,
            caster_bg,
            depth_only: caster_pipeline(dev, &layout, module, [false, false]),
            clipped: caster_pipeline(dev, &layout, module, [true, false]),
            pulled: [false, true].map(|c| caster_pipeline(dev, &pull_layout, module, [c, true])),
            key: None,
            draws: 0,
        }
    }

    /// Number of caster passes recorded so far; camera-only frames leave it unchanged.
    pub fn draws(&self) -> u64 {
        self.draws
    }

    /// Force a redraw on the next `update` (packets with `revision == 0` are never cached).
    pub fn invalidate(&mut self) {
        self.key = None;
    }

    /// Redraw the map when `key` differs from the cached one; returns whether a pass was recorded.
    pub fn update(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        gpu: &SceneGpu,
        key: ShadowKey,
    ) -> bool {
        if self.key == Some(key) {
            return false;
        }
        gpu.encode_chain(enc, crate::scene2_cull::MODE_ALL, None);
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("key-shadow-casters"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        let count = gpu.opaque_index_count();
        if key.bounds.is_some() && (count > 0 || gpu.scene2_live()) {
            let clipped = key.clip_count > 0;
            let pipe = if clipped {
                &self.clipped
            } else {
                &self.depth_only
            };
            pass.set_bind_group(1, &self.caster_bg, &[]);
            gpu.draw_pulled(&mut pass, &self.pulled[usize::from(clipped)]);
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, gpu.frame_bind_group(), &[]);
            pass.set_vertex_buffer(0, gpu.vertex_buf.slice(..));
            pass.set_index_buffer(gpu.index_buf.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..count, 0, 0..1);
        }
        drop(pass);
        self.key = Some(key);
        self.draws += 1;
        true
    }
}

/// Position + row only (`24 B` stride shared with `mesh_vbo_layout`); slope-scaled bias pushes
/// casters away from the light, which is toward `0` in reverse-Z.
fn caster_pipeline(
    dev: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    [clipped, pull]: [bool; 2],
) -> wgpu::RenderPipeline {
    const ATTRS: [wgpu::VertexAttribute; 2] = [
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: 0,
            shader_location: 0,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Uint32,
            offset: 20,
            shader_location: 3,
        },
    ];
    let buffers = [wgpu::VertexBufferLayout {
        array_stride: 24,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRS,
    }];
    dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if clipped { "caster-clipped" } else { "caster" }),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(if pull { "vs_caster_pull" } else { "vs_caster" }),
            buffers: if pull { &[] } else { &buffers },
            compilation_options: Default::default(),
        },
        fragment: clipped.then(|| wgpu::FragmentState {
            module,
            entry_point: Some("fs_caster"),
            targets: &[],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: wgpu::DepthBiasState {
                constant: -2,
                slope_scale: -1.5,
                clamp: 0.0,
            },
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
