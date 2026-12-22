//! `HzbPass`: the Hi-Z pyramid of a `Depth32Float` target, an `R32Float` mip chain of farthest
//! depths built by indirect compute dispatches of up to four mips each (`hzb.wgsl`).

use crate::device::RenderDevice;
use crate::pass_util::cs_entry;
use crate::pipelines::{DEPTH_FORMAT, empty_buf};
use crate::shaders::HZB_WGSL;
use wgpu::TextureUsages as T;

/// Pyramid mips the argument buffer reserves: a `16,384`-pixel-wide target.
pub const MAX_MIPS: u32 = 14;
/// Mips one dispatch writes: WebGPU's default of four storage textures per stage.
pub const MIPS_PER_PASS: u32 = 4;
/// Uniform slots are `256 B` apart, the WebGPU uniform offset alignment.
const SLOT: u64 = 256;

fn tex_entry(binding: u32, sample_type: wgpu::TextureSampleType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn store_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: wgpu::TextureFormat::R32Float,
            view_dimension: wgpu::TextureViewDimension::D2,
        },
        count: None,
    }
}

fn r32(dev: &wgpu::Device, size: [u32; 2], mips: u32) -> wgpu::Texture {
    dev.create_texture(&wgpu::TextureDescriptor {
        label: Some("hzb"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R32Float,
        usage: T::STORAGE_BINDING | T::TEXTURE_BINDING,
        view_formats: &[],
    })
}

fn view(tex: &wgpu::Texture, mip: u32, count: u32) -> wgpu::TextureView {
    tex.create_view(&wgpu::TextureViewDescriptor {
        label: Some("hzb-view"),
        base_mip_level: mip,
        mip_level_count: Some(count),
        ..Default::default()
    })
}

pub struct HzbPass {
    pipes: [wgpu::ComputePipeline; 2],
    bgls: [wgpu::BindGroupLayout; 2],
    /// `@group(2)` layout of the occlusion test: all mips, read with `textureLoad`.
    pub(crate) test_bgl: wgpu::BindGroupLayout,
    levels: wgpu::Buffer,
    /// Target for the storage bindings a last, shorter dispatch leaves unused.
    spare: wgpu::TextureView,
    depth: Option<wgpu::TextureView>,
    /// Per dispatch: its bind group and workgroup counts.
    build_bgs: Vec<(wgpu::BindGroup, [u32; 2])>,
    pub(crate) test_bg: Option<wgpu::BindGroup>,
    pub(crate) all: Option<wgpu::TextureView>,
    /// Depth target size and pyramid mips.
    pub(crate) size: [u32; 2],
    pub(crate) mips: u32,
}

impl HzbPass {
    pub fn new(dev: &wgpu::Device) -> Self {
        Self::from_source(dev, "cs_from_depth")
    }

    /// A pyramid whose mip `0` comes from entry point `first` (`cs_from_ink` for overlays).
    pub fn from_source(dev: &wgpu::Device, first: &str) -> Self {
        let float = wgpu::TextureSampleType::Float { filterable: false };
        let layout = |label, src| {
            let mut entries = vec![cs_entry(0, wgpu::BufferBindingType::Uniform)];
            entries.extend((1..5).map(store_entry));
            entries.push(src);
            dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            })
        };
        let depth = tex_entry(5, wgpu::TextureSampleType::Depth);
        let bgls = [
            layout("hzb-depth-bgl", depth),
            layout("hzb-down-bgl", tex_entry(6, float)),
        ];
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hzb.wgsl"),
            source: wgpu::ShaderSource::Wgsl(HZB_WGSL.into()),
        });
        let pipe = |bgl: &wgpu::BindGroupLayout, entry_point| {
            let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry_point),
                bind_group_layouts: &[Some(bgl)],
                immediate_size: 0,
            });
            dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&layout),
                module: &module,
                entry_point: Some(entry_point),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let pipes = [pipe(&bgls[0], first), pipe(&bgls[1], "cs_down")];
        let test_bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hzb-test-bgl"),
            entries: &[tex_entry(0, float)],
        });
        let passes = u64::from(MAX_MIPS.div_ceil(MIPS_PER_PASS));
        let levels = empty_buf(
            dev,
            "hzb-levels",
            wgpu::BufferUsages::UNIFORM,
            SLOT * passes,
        );
        Self {
            pipes,
            bgls,
            test_bgl,
            levels,
            spare: view(&r32(dev, [1, 1], 1), 0, 1),
            depth: None,
            build_bgs: Vec::new(),
            test_bg: None,
            all: None,
            size: [0; 2],
            mips: 0,
        }
    }

    /// Rebuild the pyramid for a new depth target; `false` when it cannot be read by compute.
    pub fn ensure(&mut self, rd: &RenderDevice, depth: &wgpu::TextureView) -> bool {
        if self.depth.as_ref() == Some(depth) {
            return self.test_bg.is_some();
        }
        (self.depth, self.build_bgs) = (Some(depth.clone()), Vec::new());
        (self.test_bg, self.all) = (None, None);
        let src = depth.texture();
        let [w, h] = [src.width(), src.height()];
        let ok = src.usage().contains(T::TEXTURE_BINDING)
            && src.format() == DEPTH_FORMAT
            && src.sample_count() == 1
            && src.mip_level_count() == 1;
        // Mip `0` halves the target, rounding up; padding to powers of two keeps every mip's
        // valid region inside the texture's own mip.
        let base = [w, h].map(|v| v.div_ceil(2).next_power_of_two());
        let mips = 1 + base[0].max(base[1]).ilog2();
        if !ok || w == 0 || h == 0 || mips > MAX_MIPS {
            return false;
        }
        let (dev, tex) = (&rd.device, r32(&rd.device, base, mips));
        for first in (0..mips).step_by(MIPS_PER_PASS as usize) {
            // The source is the depth target or the previous dispatch's last mip.
            let valid = [w, h].map(|v| (v + (1 << first) - 1) >> first);
            let at = SLOT * u64::from(first / MIPS_PER_PASS);
            let words = [valid[0], valid[1], (mips - first).min(MIPS_PER_PASS), 0];
            rd.queue
                .write_buffer(&self.levels, at, bytemuck::cast_slice(&words));
            let mut outs = Vec::new();
            for mip in first..first + MIPS_PER_PASS {
                let exists = mip < mips;
                outs.push(exists.then(|| view(&tex, mip, 1)));
            }
            let below = (first > 0).then(|| view(&tex, first - 1, 1));
            let mut entries = vec![wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &self.levels,
                    offset: at,
                    size: wgpu::BufferSize::new(16),
                }),
            }];
            for (k, out) in (1..).zip(&outs) {
                let v = out.as_ref().unwrap_or(&self.spare);
                entries.push(wgpu::BindGroupEntry {
                    binding: k,
                    resource: wgpu::BindingResource::TextureView(v),
                });
            }
            entries.push(wgpu::BindGroupEntry {
                binding: if first == 0 { 5 } else { 6 },
                resource: wgpu::BindingResource::TextureView(below.as_ref().unwrap_or(depth)),
            });
            let bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("hzb-build-bg"),
                layout: &self.bgls[usize::from(first > 0)],
                entries: &entries,
            });
            let size = [w, h].map(|v| (v + (2 << first) - 1) >> (first + 1));
            self.build_bgs.push((bg, size.map(|v| v.div_ceil(8))));
        }
        let all = view(&tex, 0, mips);
        self.test_bg = Some(dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hzb-test-bg"),
            layout: &self.test_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&all),
            }],
        }));
        (self.all, self.size, self.mips) = (Some(all), [w, h], mips);
        true
    }

    /// One dispatch per four mips over the current depth target.
    pub fn encode(&self, enc: &mut wgpu::CommandEncoder) {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("hzb-build"),
            timestamp_writes: None,
        });
        for (k, (bg, [gx, gy])) in self.build_bgs.iter().enumerate() {
            pass.set_pipeline(&self.pipes[usize::from(k > 0)]);
            pass.set_bind_group(0, bg, &[]);
            pass.dispatch_workgroups(*gx, *gy, 1);
        }
    }
}
