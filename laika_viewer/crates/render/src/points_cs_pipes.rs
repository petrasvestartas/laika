//! Bind-group layouts and pipelines of the compute point rasterizer: `u64` raster (native only),
//! `u32` depth + id fallback, single-workgroup LOD, batch compaction and the full-screen resolve.

use crate::pass_util::build_entry_pipeline;
use crate::shaders::{
    POINTS_COMPACT_WGSL, POINTS_CS32_WGSL, POINTS_CS64_WGSL, POINTS_LOD_WGSL, POINTS_RESOLVE_WGSL,
};

/// Optional device features the native `u64` path needs; request them when the adapter has both.
pub const POINT_RASTER_FEATURES: wgpu::Features =
    wgpu::Features::SHADER_INT64.union(wgpu::Features::SHADER_INT64_ATOMIC_MIN_MAX);

fn entry(
    binding: u32,
    stage: wgpu::ShaderStages,
    ty: wgpu::BindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: stage,
        ty,
        count: None,
    }
}

fn buffer(
    binding: u32,
    stage: wgpu::ShaderStages,
    ty: wgpu::BufferBindingType,
) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    entry(binding, stage, ty)
}

fn layout(
    dev: &wgpu::Device,
    label: &str,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::BindGroupLayout {
    dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries,
    })
}

/// A bind group whose entries bind `list` in order from `binding(0)`.
pub fn bind_group(
    dev: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    list: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry<'_>> = list
        .iter()
        .enumerate()
        .map(|(i, r)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: r.clone(),
        })
        .collect();
    dev.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}

/// Layouts and pipelines; `raster64` is `None` without `POINT_RASTER_FEATURES`.
pub struct PointPipes {
    pub frame_bgl: wgpu::BindGroupLayout,
    pub raster_bgl: wgpu::BindGroupLayout,
    pub lod_bgl: wgpu::BindGroupLayout,
    pub compact_bgl: wgpu::BindGroupLayout,
    pub resolve_bgl: wgpu::BindGroupLayout,
    pub raster64: Option<wgpu::ComputePipeline>,
    pub depth32: wgpu::ComputePipeline,
    pub id32: wgpu::ComputePipeline,
    pub lod: wgpu::ComputePipeline,
    pub compact: wgpu::ComputePipeline,
    pub args: wgpu::ComputePipeline,
    pub resolve: wgpu::RenderPipeline,
}

impl PointPipes {
    pub fn new(
        dev: &wgpu::Device,
        fmt: wgpu::TextureFormat,
        scene_bgl: &wgpu::BindGroupLayout,
    ) -> Self {
        use wgpu::BufferBindingType::{Storage, Uniform};
        let cs = wgpu::ShaderStages::COMPUTE;
        let (ro, rw) = (Storage { read_only: true }, Storage { read_only: false });
        let frame_bgl = layout(
            dev,
            "pts-frame-bgl",
            &[buffer(0, cs, Uniform), buffer(1, cs, ro), buffer(2, cs, ro)],
        );
        let depth = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let raster_bgl = layout(
            dev,
            "pts-raster-bgl",
            &[
                buffer(0, cs, Uniform),
                buffer(1, cs, rw),
                buffer(2, cs, ro),
                buffer(3, cs, ro),
                buffer(4, cs, ro),
                buffer(5, cs, ro),
                entry(6, cs, depth),
            ],
        );
        let compact_bgl = layout(
            dev,
            "pts-compact-bgl",
            &[
                buffer(0, cs, Uniform),
                buffer(1, cs, ro),
                buffer(2, cs, ro),
                buffer(3, cs, ro),
                buffer(4, cs, rw),
                buffer(5, cs, rw),
                buffer(6, cs, rw),
            ],
        );
        let lod_bgl = layout(
            dev,
            "pts-lod-bgl",
            &[
                buffer(0, cs, Uniform),
                buffer(1, cs, ro),
                buffer(2, cs, rw),
                buffer(3, cs, rw),
            ],
        );
        let fs = wgpu::ShaderStages::FRAGMENT;
        let resolve_bgl = layout(
            dev,
            "pts-resolve-bgl",
            &[
                buffer(0, fs, Uniform),
                buffer(1, fs, ro),
                buffer(2, fs, ro),
                buffer(3, fs, ro),
                buffer(4, fs, ro),
                buffer(5, fs, ro),
            ],
        );
        let compute = |label, bgl: &wgpu::BindGroupLayout, src: &str, entry_point| {
            let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            });
            let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(&frame_bgl), Some(bgl)],
                immediate_size: 0,
            });
            dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                module: &module,
                entry_point: Some(entry_point),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let raster64 = dev
            .features()
            .contains(POINT_RASTER_FEATURES)
            .then(|| compute("pts-raster64", &raster_bgl, POINTS_CS64_WGSL, "cs_raster64"));
        let depth32 = compute("pts-depth32", &raster_bgl, POINTS_CS32_WGSL, "cs_depth32");
        let id32 = compute("pts-id32", &raster_bgl, POINTS_CS32_WGSL, "cs_id32");
        let lod = compute("pts-lod", &lod_bgl, POINTS_LOD_WGSL, "cs_lod");
        let compact = compute(
            "pts-compact",
            &compact_bgl,
            POINTS_COMPACT_WGSL,
            "cs_compact",
        );
        let args = compute("pts-args", &compact_bgl, POINTS_COMPACT_WGSL, "cs_args");
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pts-resolve"),
            source: wgpu::ShaderSource::Wgsl(POINTS_RESOLVE_WGSL.into()),
        });
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pts-resolve"),
            bind_group_layouts: &[Some(scene_bgl), Some(&resolve_bgl)],
            immediate_size: 0,
        });
        let resolve = build_entry_pipeline(
            dev,
            &pl,
            &module,
            "vs_resolve",
            "fs_resolve",
            &[],
            fmt,
            None,
            true,
        );
        Self {
            frame_bgl,
            raster_bgl,
            lod_bgl,
            compact_bgl,
            resolve_bgl,
            raster64,
            depth32,
            id32,
            lod,
            compact,
            args,
            resolve,
        }
    }
}
