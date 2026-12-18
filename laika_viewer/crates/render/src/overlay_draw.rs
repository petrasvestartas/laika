//! `OverlayDraw`: the `vs_pull` ribbon, marker and NURBS curve pipelines that read the ids
//! `OverlayCull` kept, with one bind group and two indirect draws per slot: the culled draw, then
//! the full page draw the scan chose instead when culling would remove too little. Both use
//! `first_instance = 0`, so they need no optional WebGPU feature.

use crate::overlay_chunks::{KIND_CURVE, KIND_MARKER, KIND_STROKE, OverlaySlot};
use crate::overlay_cull::slot_args;
use crate::pipelines::{PipelineSpec, build_spec_pipeline_vs};
use crate::scene_gpu::SceneGpu;
use crate::shaders::{NURBS_CURVE_WGSL, POINT_WGSL, RIBBON_WGSL};

fn vs_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub struct OverlayDraw {
    /// Binding `7`: a stroke or marker page; binding `8`: its slot's kept ids.
    bgl: wgpu::BindGroupLayout,
    /// Pull pipelines by kind: ribbons, markers, curves.
    pipes: [wgpu::RenderPipeline; 3],
    bgs: Vec<wgpu::BindGroup>,
}

impl OverlayDraw {
    /// `layouts` = the scene, ribbon depth and NURBS bind group layouts.
    pub fn new(
        dev: &wgpu::Device,
        [scene, depth, nurbs]: [&wgpu::BindGroupLayout; 3],
        format: wgpu::TextureFormat,
    ) -> Self {
        let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay-draw-bgl"),
            entries: &[vs_entry(7), vs_entry(8)],
        });
        let pipe = |label, wgsl, groups: &[Option<&wgpu::BindGroupLayout>], depth_write, strip| {
            let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            });
            let topology = if strip {
                wgpu::PrimitiveTopology::TriangleStrip
            } else {
                wgpu::PrimitiveTopology::TriangleList
            };
            let spec = PipelineSpec {
                label,
                wgsl,
                buffers: &[],
                format,
                depth_write,
                alpha_blend: !strip,
                topology,
            };
            build_spec_pipeline_vs(dev, &pl, spec, "vs_pull")
        };
        let b = Some(&bgl);
        let pipes = [
            pipe(
                "ribbon-pull",
                RIBBON_WGSL,
                &[Some(scene), Some(depth), b],
                None,
                false,
            ),
            pipe(
                "point-pull",
                POINT_WGSL,
                &[Some(scene), b],
                Some(true),
                true,
            ),
            pipe(
                "curve-pull",
                NURBS_CURVE_WGSL,
                &[Some(scene), Some(nurbs), Some(depth), b],
                None,
                false,
            ),
        ];
        Self {
            bgl,
            pipes,
            bgs: Vec::new(),
        }
    }

    /// One bind group per slot: its page (curves read their spans elsewhere) and its id region.
    pub(crate) fn bind(
        &mut self,
        dev: &wgpu::Device,
        slots: &[OverlaySlot],
        [strokes, markers]: [&[(wgpu::Buffer, u32)]; 2],
        visible: &wgpu::Buffer,
    ) {
        self.bgs = slots
            .iter()
            .map(|s| {
                let (pages, stride) = match s.kind {
                    KIND_STROKE => (strokes, 48),
                    KIND_MARKER => (markers, 32),
                    _ => (&[][..], 4),
                };
                let page = pages.get(s.page as usize).map_or(visible, |(b, _)| b);
                let items = u64::from(s.items.max(1));
                let at = |binding, buffer, offset, bytes: u64| wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer,
                        offset,
                        size: wgpu::BufferSize::new(bytes.min(buffer.size() - offset)),
                    }),
                };
                dev.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("overlay-draw-bg"),
                    layout: &self.bgl,
                    entries: &[
                        at(7, page, 0, stride * items),
                        at(8, visible, 4 * u64::from(s.region), 4 * items),
                    ],
                })
            })
            .collect();
    }
}

impl SceneGpu {
    /// Draw kind `kind` from the ids this frame kept, its bind group at `group`; `full` draws a
    /// slot's whole page when the scan chose so. `false` when this frame did not cull the kind.
    pub(crate) fn draw_culled<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        kind: u32,
        group: u32,
        full: &'a wgpu::RenderPipeline,
    ) -> bool {
        let o = &self.overlay;
        if !o.live.get(kind as usize).copied().unwrap_or(false) {
            return false;
        }
        let pages = match kind {
            KIND_STROKE => self.stroke_chunks.as_slice(),
            KIND_MARKER => self.marker_chunks.as_slice(),
            _ => &[],
        };
        for (s, (slot, bg)) in o.slots.iter().zip(&o.draw.bgs).enumerate() {
            if slot.kind != kind {
                continue;
            }
            pass.set_pipeline(&o.draw.pipes[kind.min(KIND_CURVE) as usize]);
            pass.set_bind_group(group, bg, &[]);
            pass.draw_indirect(&o.args_buf, slot_args(s));
            pass.set_pipeline(full);
            if let Some((buf, _)) = pages.get(slot.page as usize) {
                pass.set_vertex_buffer(0, buf.slice(..));
            }
            pass.draw_indirect(&o.args_buf, slot_args(s) + 16);
        }
        true
    }
}
