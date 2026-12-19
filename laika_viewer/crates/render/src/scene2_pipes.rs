//! GPU scene v2 layouts and pipelines: the vertex-pulling `@group(2)` layout every pulled
//! pipeline shares, the culling compute layout and entry points, and `SceneGpu`'s pulled mesh
//! pipelines (opaque, see-through, X-Ray and the occlusion depth pass).

use crate::pass_util::cs_entry;
use crate::pipelines::{PipelineSpec, build_spec_pipeline_vs};
use crate::shaders::{MESH_WGSL, SCENE2_WGSL};
use wgpu::BufferBindingType as B;

/// Compute entry points, in `Scene2Pipes::compute` order.
pub(crate) const ROWS: usize = 0;
pub(crate) const ROW_SCAN: usize = 1;
pub(crate) const ITEMS: usize = 2;
pub(crate) const ITEM_SCAN: usize = 3;
pub(crate) const EXPAND: usize = 4;
pub(crate) const ROWS_OCCL: usize = 5;
pub(crate) const ITEMS_OCCL: usize = 6;
pub(crate) const DECIDE: usize = 7;
const ENTRIES: [&str; 8] = [
    "cs_rows",
    "cs_row_scan",
    "cs_items",
    "cs_item_scan",
    "cs_expand",
    "cs_rows_occl",
    "cs_items_occl",
    "cs_decide",
];

/// `pull.wgsl`: pool vertices, words, clusters, the draw list and the entry offset.
pub(crate) fn pull_bgl(dev: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let ro = B::Storage { read_only: true };
    dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("pull-bgl"),
        entries: &[
            entry(0, ro),
            entry(1, ro),
            entry(2, ro),
            entry(3, ro),
            entry(4, B::Uniform),
        ],
    })
}

/// `scene2.wgsl` `@group(1)`.
pub(crate) fn compute_bgl(dev: &wgpu::Device) -> wgpu::BindGroupLayout {
    let (ro, rw) = (
        B::Storage { read_only: true },
        B::Storage { read_only: false },
    );
    let kinds = [B::Uniform, ro, ro, ro, rw, ro, rw];
    let entries: Vec<_> = (0..7).map(|i| cs_entry(i as u32, kinds[i])).collect();
    dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("scene2-bgl"),
        entries: &entries,
    })
}

/// A pipeline layout over `groups`, for pulled pipelines `[scene, own group 1, pull]`.
pub(crate) fn layout(
    dev: &wgpu::Device,
    groups: &[&wgpu::BindGroupLayout],
) -> wgpu::PipelineLayout {
    let groups: Vec<_> = groups.iter().map(|g| Some(*g)).collect();
    dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("scene2-layout"),
        bind_group_layouts: &groups,
        immediate_size: 0,
    })
}

pub(crate) struct Scene2Pipes {
    pub compute: [wgpu::ComputePipeline; 8],
    /// `vs_pull` twins of `SceneGpu`'s opaque, see-through and X-Ray mesh pipelines.
    pub mesh: [wgpu::RenderPipeline; 3],
    pub depth: wgpu::RenderPipeline,
    /// Empty `@group(1)` of the mesh pipelines, which bind the pool at `@group(2)`.
    pub empty_bg: wgpu::BindGroup,
}

pub(crate) struct PipeInputs<'a> {
    pub frame_bgl: &'a wgpu::BindGroupLayout,
    pub scene2_bgl: &'a wgpu::BindGroupLayout,
    pub hzb_bgl: &'a wgpu::BindGroupLayout,
    pub scene_bgl: &'a wgpu::BindGroupLayout,
    pub pull_bgl: &'a wgpu::BindGroupLayout,
    pub format: wgpu::TextureFormat,
}

impl Scene2Pipes {
    pub fn new(dev: &wgpu::Device, inp: &PipeInputs<'_>) -> Self {
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene2.wgsl"),
            source: wgpu::ShaderSource::Wgsl(SCENE2_WGSL.into()),
        });
        let base = layout(dev, &[inp.frame_bgl, inp.scene2_bgl]);
        let occl = layout(dev, &[inp.frame_bgl, inp.scene2_bgl, inp.hzb_bgl]);
        let compute = core::array::from_fn(|i| {
            let lay = if i >= ROWS_OCCL && i != DECIDE {
                &occl
            } else {
                &base
            };
            dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(ENTRIES[i]),
                layout: Some(lay),
                module: &module,
                entry_point: Some(ENTRIES[i]),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        let empty_bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("empty-bgl"),
            entries: &[],
        });
        let empty_bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("empty-bg"),
            layout: &empty_bgl,
            entries: &[],
        });
        let pl = layout(dev, &[inp.scene_bgl, &empty_bgl, inp.pull_bgl]);
        let tri = wgpu::PrimitiveTopology::TriangleList;
        let mk = |label, depth_write, alpha_blend| {
            let spec = PipelineSpec {
                label,
                wgsl: MESH_WGSL,
                buffers: &[],
                format: inp.format,
                depth_write,
                alpha_blend,
                topology: tri,
            };
            build_spec_pipeline_vs(dev, &pl, spec, "vs_pull")
        };
        Self {
            compute,
            mesh: [
                mk("mesh-pull", Some(true), false),
                mk("trans-pull", Some(false), true),
                mk("xray-pull", Some(false), true),
            ],
            depth: crate::occlusion::depth_pipeline(dev, &pl, "vs_pull", &[]),
            empty_bg,
        }
    }
}
