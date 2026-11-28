//! `SceneGpu`: uploads `GpuVertex`, `u32` triangle indices, `StrokeSegment`, `MarkerDot`,
//! `InstanceRow`, and camera-rebased `[f32; 4]` translations to `wgpu` buffers, and encodes
//! Reverse-Z CAD passes (`grid` -> `solids` -> `ribbons` -> `points` -> `gizmo`).

use crate::device::{DisplayStyle, FrameUniform, RenderDevice};
use crate::shaders::{GIZMO_WGSL, GRID_WGSL, MESH_WGSL, POINT_WGSL, RIBBON_WGSL};
use laika_viewer_geometry::{CPlane, Gizmo, GizmoAxis, GizmoHandle, OrbitCamera};
use laika_viewer_mesh::{
    AnchorRebase, GpuVertex, InstanceRow, MarkerDot, NO_FACING, StrokeSegment, pack_rgba8,
};
use wgpu::util::DeviceExt;

/// CPU-side scene batch assembled by `Document` and synchronized to `SceneGpu`.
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

/// GPU-resident buffers and cached pipelines for a `wgpu::TextureFormat`.
pub struct SceneGpu {
    target_format: wgpu::TextureFormat,
    frame_buf: wgpu::Buffer,
    instance_buf: wgpu::Buffer,
    translation_buf: wgpu::Buffer,
    vertex_buf: wgpu::Buffer,
    index_buf: wgpu::Buffer,
    stroke_buf: wgpu::Buffer,
    marker_buf: wgpu::Buffer,
    gizmo_buf: wgpu::Buffer,
    bind_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    grid_pipe: wgpu::RenderPipeline,
    mesh_pipe: wgpu::RenderPipeline,
    xray_pipe: wgpu::RenderPipeline,
    ribbon_pipe: wgpu::RenderPipeline,
    point_pipe: wgpu::RenderPipeline,
    gizmo_pipe: wgpu::RenderPipeline,
    index_count: u32,
    stroke_count: u32,
    marker_count: u32,
    gizmo_count: u32,
    uploaded_revision: u64,
    world_translations_mm: Vec<[f64; 3]>,
    pub rebase: AnchorRebase,
}

pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

impl SceneGpu {
    pub fn new(rd: &RenderDevice, target_format: wgpu::TextureFormat) -> Self {
        let dev = &rd.device;
        let bind_layout = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("laika-frame-bgl"),
            entries: &[
                bgl_entry(0, wgpu::BufferBindingType::Uniform),
                bgl_entry(1, wgpu::BufferBindingType::Storage { read_only: true }),
                bgl_entry(2, wgpu::BufferBindingType::Storage { read_only: true }),
            ],
        });
        let pipe_layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("laika-pipe-layout"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });

        let frame_buf = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("frame-ubo"),
            contents: bytemuck::bytes_of(&FrameUniform::zeroed_default()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let instance_buf = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("instances-ssbo"),
            contents: bytemuck::cast_slice(&[InstanceRow::default()]),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let translation_buf = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("translations-ssbo"),
            contents: bytemuck::cast_slice(&[[0.0_f32; 4]]),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let vertex_buf = empty_buf(dev, "mesh-vbo", wgpu::BufferUsages::VERTEX, 24);
        let index_buf = empty_buf(dev, "mesh-ibo", wgpu::BufferUsages::INDEX, 16);
        let stroke_buf = empty_buf(dev, "stroke-vbo", wgpu::BufferUsages::VERTEX, 48);
        let marker_buf = empty_buf(dev, "marker-vbo", wgpu::BufferUsages::VERTEX, 32);
        let gizmo_buf = empty_buf(dev, "gizmo-vbo", wgpu::BufferUsages::VERTEX, 48 * 24);
        let bind_group = make_bind_group(
            dev,
            &bind_layout,
            &frame_buf,
            &instance_buf,
            &translation_buf,
        );

        let grid_pipe = build_pipeline(
            dev,
            &pipe_layout,
            "grid",
            GRID_WGSL,
            &[],
            target_format,
            false,
            true,
        );
        let mesh_pipe = build_pipeline(
            dev,
            &pipe_layout,
            "mesh",
            MESH_WGSL,
            &[mesh_vbo_layout()],
            target_format,
            true,
            false,
        );
        let xray_pipe = build_pipeline(
            dev,
            &pipe_layout,
            "mesh-xray",
            MESH_WGSL,
            &[mesh_vbo_layout()],
            target_format,
            false,
            true,
        );
        let ribbon_pipe = build_pipeline(
            dev,
            &pipe_layout,
            "ribbon",
            RIBBON_WGSL,
            &[stroke_vbo_layout()],
            target_format,
            false,
            true,
        );
        let point_pipe = build_pipeline(
            dev,
            &pipe_layout,
            "point",
            POINT_WGSL,
            &[marker_vbo_layout()],
            target_format,
            false,
            true,
        );
        let gizmo_pipe = build_gizmo_pipeline(dev, &pipe_layout, target_format);

        Self {
            target_format,
            frame_buf,
            instance_buf,
            translation_buf,
            vertex_buf,
            index_buf,
            stroke_buf,
            marker_buf,
            gizmo_buf,
            bind_layout,
            bind_group,
            grid_pipe,
            mesh_pipe,
            xray_pipe,
            ribbon_pipe,
            point_pipe,
            gizmo_pipe,
            index_count: 0,
            stroke_count: 0,
            marker_count: 0,
            gizmo_count: 0,
            uploaded_revision: 0,
            world_translations_mm: Vec::new(),
            rebase: AnchorRebase::default(),
        }
    }

    pub fn target_format(&self) -> wgpu::TextureFormat {
        self.target_format
    }

    /// Synchronize scene geometry and instance tables whenever `packet.revision` advances.
    pub fn upload(&mut self, rd: &RenderDevice, packet: &ScenePacket, camera_target_mm: [f64; 3]) {
        let dev = &rd.device;
        let revision_changed = packet.revision != self.uploaded_revision || packet.revision == 0;
        let anchor_changed = self.rebase.update(camera_target_mm);

        if revision_changed {
            self.uploaded_revision = packet.revision;
            self.world_translations_mm
                .clone_from(&packet.world_translations_mm);

            let rows = if packet.instances.is_empty() {
                vec![InstanceRow::default()]
            } else {
                packet.instances.clone()
            };
            self.instance_buf = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("instances-ssbo"),
                contents: bytemuck::cast_slice(&rows),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            });
            self.vertex_buf = upload_or_dummy(
                dev,
                "mesh-vbo",
                &packet.vertices,
                wgpu::BufferUsages::VERTEX,
                24,
            );
            self.index_buf = upload_or_dummy(
                dev,
                "mesh-ibo",
                &packet.indices,
                wgpu::BufferUsages::INDEX,
                16,
            );
            self.stroke_buf = upload_or_dummy(
                dev,
                "stroke-vbo",
                &packet.strokes,
                wgpu::BufferUsages::VERTEX,
                48,
            );
            self.marker_buf = upload_or_dummy(
                dev,
                "marker-vbo",
                &packet.markers,
                wgpu::BufferUsages::VERTEX,
                32,
            );
            self.index_count = packet.indices.len() as u32;
            self.stroke_count = packet.strokes.len() as u32;
            self.marker_count = packet.markers.len() as u32;
        }

        if revision_changed || anchor_changed {
            let rebased = if self.world_translations_mm.is_empty() {
                vec![[0.0_f32; 4]]
            } else {
                self.rebase.rebase_translations(&self.world_translations_mm)
            };
            self.translation_buf = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("translations-ssbo"),
                contents: bytemuck::cast_slice(&rebased),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            });
            self.bind_group = make_bind_group(
                dev,
                &self.bind_layout,
                &self.frame_buf,
                &self.instance_buf,
                &self.translation_buf,
            );
        }
    }

    /// Update per-frame camera/section uniforms and optional Gumball handle segments.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_frame(
        &mut self,
        rd: &RenderDevice,
        camera: &OrbitCamera,
        cplane: &CPlane,
        viewport_w: u32,
        viewport_h: u32,
        style: DisplayStyle,
        opacity: f32,
        section_world: Option<[f64; 4]>,
        gizmo_state: Option<&GizmoDrawState>,
    ) {
        self.rebase.update(camera.target_mm());
        let ubo = FrameUniform::from_camera(
            camera,
            cplane,
            self.rebase.anchor_mm,
            [viewport_w, viewport_h],
            style,
            opacity,
            section_world,
        );
        rd.queue
            .write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&ubo));

        if let Some(gs) = gizmo_state {
            let segs = build_gizmo_segments(gs, camera, viewport_h as f64, self.rebase.anchor_mm);
            self.gizmo_count = segs.len() as u32;
            if !segs.is_empty() {
                self.gizmo_buf = rd
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("gizmo-vbo"),
                        contents: bytemuck::cast_slice(&segs),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
            }
        } else {
            self.gizmo_count = 0;
        }
    }

    /// Record all CAD draw calls into an open `wgpu::RenderPass` (paired with `Depth32Float`).
    pub fn draw_into_pass<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        style: DisplayStyle,
        show_grid: bool,
    ) {
        pass.set_bind_group(0, &self.bind_group, &[]);
        if show_grid {
            pass.set_pipeline(&self.grid_pipe);
            pass.draw(0..6, 0..1);
        }
        if style.draws_solids() && self.index_count > 0 {
            let pipe = if style == DisplayStyle::XRay {
                &self.xray_pipe
            } else {
                &self.mesh_pipe
            };
            pass.set_pipeline(pipe);
            pass.set_vertex_buffer(0, self.vertex_buf.slice(..));
            pass.set_index_buffer(self.index_buf.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.index_count, 0, 0..1);
        }
        if (style.draws_edges() || self.index_count == 0) && self.stroke_count > 0 {
            pass.set_pipeline(&self.ribbon_pipe);
            pass.set_vertex_buffer(0, self.stroke_buf.slice(..));
            pass.draw(0..9, 0..self.stroke_count);
        }
        if self.marker_count > 0 {
            pass.set_pipeline(&self.point_pipe);
            pass.set_vertex_buffer(0, self.marker_buf.slice(..));
            pass.draw(0..6, 0..self.marker_count);
        }
        if self.gizmo_count > 0 {
            pass.set_pipeline(&self.gizmo_pipe);
            pass.set_vertex_buffer(0, self.gizmo_buf.slice(..));
            pass.draw(0..9, 0..self.gizmo_count);
        }
    }

    pub fn buffers_for_pick(
        &self,
    ) -> (
        &wgpu::BindGroup,
        &wgpu::Buffer,
        &wgpu::Buffer,
        u32,
        &wgpu::Buffer,
        u32,
    ) {
        (
            &self.bind_group,
            &self.vertex_buf,
            &self.index_buf,
            self.index_count,
            &self.stroke_buf,
            self.stroke_count,
        )
    }

    pub fn bind_group_layout(&self) -> &wgpu::BindGroupLayout {
        &self.bind_layout
    }
}

impl FrameUniform {
    fn zeroed_default() -> Self {
        bytemuck::Zeroable::zeroed()
    }
}

fn build_gizmo_segments(
    gs: &GizmoDrawState,
    camera: &OrbitCamera,
    vh: f64,
    anchor_mm: [f64; 3],
) -> Vec<StrokeSegment> {
    let arm = gs.gizmo.arm_length_mm(camera, vh);
    let o = [
        (gs.gizmo.origin_mm[0] - anchor_mm[0]) as f32,
        (gs.gizmo.origin_mm[1] - anchor_mm[1]) as f32,
        (gs.gizmo.origin_mm[2] - anchor_mm[2]) as f32,
    ];
    let palette = [
        [0.84, 0.22, 0.20, 1.0],
        [0.15, 0.62, 0.31, 1.0],
        [0.18, 0.44, 0.84, 1.0],
    ];
    let mut out = Vec::with_capacity(9);
    for axis in GizmoAxis::ALL {
        let dir = gs.gizmo.axes[axis.index()];
        let tip = [
            o[0] + (dir[0] * arm) as f32,
            o[1] + (dir[1] * arm) as f32,
            o[2] + (dir[2] * arm) as f32,
        ];
        let h = GizmoHandle::Translate(axis);
        out.push(StrokeSegment {
            p0: o,
            width_px: 3.0,
            p1: tip,
            object_row: h.shader_id(),
            color_rgba: pack_rgba8(palette[axis.index()]),
            head_kind: 1,
            sub_id: u32::from(gs.active_handle == Some(h)),
            facing_oct: NO_FACING,
        });
    }
    out
}

fn bgl_entry(binding: u32, ty: wgpu::BufferBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn empty_buf(
    dev: &wgpu::Device,
    label: &str,
    usage: wgpu::BufferUsages,
    size: u64,
) -> wgpu::Buffer {
    dev.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn upload_or_dummy<T: bytemuck::Pod>(
    dev: &wgpu::Device,
    label: &str,
    slice: &[T],
    usage: wgpu::BufferUsages,
    min_bytes: u64,
) -> wgpu::Buffer {
    if slice.is_empty() {
        empty_buf(dev, label, usage, min_bytes)
    } else {
        dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(slice),
            usage,
        })
    }
}

fn make_bind_group(
    dev: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    frame: &wgpu::Buffer,
    instances: &wgpu::Buffer,
    translations: &wgpu::Buffer,
) -> wgpu::BindGroup {
    dev.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("laika-frame-bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: instances.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: translations.as_entire_binding(),
            },
        ],
    })
}

pub(crate) fn mesh_vbo_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Uint32,
        2 => Uint32,
        3 => Uint32,
    ];
    wgpu::VertexBufferLayout {
        array_stride: 24,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRS,
    }
}

pub(crate) fn stroke_vbo_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32,
        2 => Float32x3,
        3 => Uint32,
        4 => Uint32,
        5 => Uint32,
        6 => Uint32,
        7 => Uint32,
    ];
    wgpu::VertexBufferLayout {
        array_stride: 48,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &ATTRS,
    }
}

fn marker_vbo_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32,
        2 => Uint32,
        3 => Uint32,
        4 => Uint32,
        5 => Uint32,
    ];
    wgpu::VertexBufferLayout {
        array_stride: 32,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &ATTRS,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_pipeline(
    dev: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    label: &str,
    wgsl: &str,
    buffers: &[wgpu::VertexBufferLayout<'_>],
    format: wgpu::TextureFormat,
    depth_write: bool,
    alpha_blend: bool,
) -> wgpu::RenderPipeline {
    let shader = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(wgsl.into()),
    });
    dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers,
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: alpha_blend.then_some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(depth_write),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn build_gizmo_pipeline(
    dev: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("gizmo"),
        source: wgpu::ShaderSource::Wgsl(GIZMO_WGSL.into()),
    });
    dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("gizmo"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[stroke_vbo_layout()],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}
