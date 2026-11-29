//! `OutlinePass`: bold black screen-space silhouette around every solid, read from `Depth32Float`
//! (`outline.wgsl`), plus `PostFx`, the post-pass switches (GTAO, floor shadow, outline width).

use crate::device::{DisplayStyle, RenderDevice};
use crate::pipelines::{bgl_entry, tex_bgl_entry};
use crate::ssao::{alloc_r8, fs_pipe, run_fs};
use wgpu::util::DeviceExt;

pub const OUTLINE_WGSL: &str = include_str!("shaders/outline.wgsl");

/// Silhouette width in CSS pixels at `thickness = 1`; device pixels multiply by the pixel ratio.
pub const OUTLINE_CSS_PX: f32 = 1.6875;
/// Widest outline in device pixels, so `fs_rows` and `fs_outline` stay within `2 * 13 + 1` taps.
pub const MAX_OUTLINE_PX: f32 = 12.0;

/// Post passes run between the solids and the overlay ink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PostFx {
    pub ao: bool,
    pub ground: bool,
    pub outline_px: f32,
}

impl PostFx {
    /// Arctic draws GTAO, floor contact shadows and a `1.6875` px outline; other styles draw none.
    pub fn for_style(style: DisplayStyle) -> Self {
        let arctic = style == DisplayStyle::Arctic;
        Self {
            ao: arctic,
            ground: true,
            outline_px: if arctic { OUTLINE_CSS_PX } else { 0.0 },
        }
    }
}

/// Device-pixel outline width for a `thickness` (CSS px multiplier) shown at `dpr` device px per CSS px.
pub fn outline_width_px(thickness: f32, dpr: f32) -> f32 {
    let w = OUTLINE_CSS_PX * thickness * dpr;
    if w.is_finite() {
        w.clamp(0.0, MAX_OUTLINE_PX)
    } else {
        OUTLINE_CSS_PX
    }
}

/// Cached pipelines and one `R8Unorm` row-distance target, resized only when the viewport changes.
pub struct OutlinePass {
    bgl: wgpu::BindGroupLayout,
    ubo_buf: wgpu::Buffer,
    rows_pipe: wgpu::RenderPipeline,
    ink_pipe: wgpu::RenderPipeline,
    rows_tex: wgpu::Texture,
    dummy_tex: wgpu::Texture,
    size_px: [u32; 2],
}

impl OutlinePass {
    pub fn new(rd: &RenderDevice, color_format: wgpu::TextureFormat) -> Self {
        let dev = &rd.device;
        let unfilterable = wgpu::TextureSampleType::Float { filterable: false };
        let entries = [
            tex_bgl_entry(0, wgpu::TextureSampleType::Depth),
            bgl_entry(1, wgpu::BufferBindingType::Uniform),
            tex_bgl_entry(2, unfilterable),
        ];
        let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("outline-bgl"),
            entries: &entries,
        });
        let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("outline-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let shader = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("outline-wgsl"),
            source: wgpu::ShaderSource::Wgsl(OUTLINE_WGSL.into()),
        });
        let ubo_buf = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("outline-ubo"),
            contents: bytemuck::bytes_of(&[0.0_f32; 4]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let r8 = wgpu::TextureFormat::R8Unorm;
        Self {
            rows_pipe: fs_pipe(dev, &layout, &shader, "fs_rows", r8, false),
            ink_pipe: fs_pipe(dev, &layout, &shader, "fs_outline", color_format, true),
            bgl,
            ubo_buf,
            rows_tex: alloc_r8(dev, 16, 16),
            dummy_tex: alloc_r8(dev, 1, 1),
            size_px: [16, 16],
        }
    }

    /// Ink a `width_px` (device px) black rim outside every covered `Depth32Float` pixel of `color_v`.
    pub fn encode(
        &mut self,
        rd: &RenderDevice,
        enc: &mut wgpu::CommandEncoder,
        depth_v: &wgpu::TextureView,
        color_v: &wgpu::TextureView,
        [w, h]: [u32; 2],
        width_px: f32,
    ) {
        if width_px.is_nan() || width_px <= 0.0 {
            return;
        }
        let (pw, ph) = (w.max(1), h.max(1));
        if self.size_px != [pw, ph] {
            self.rows_tex = alloc_r8(&rd.device, pw, ph);
            self.size_px = [pw, ph];
        }
        let r = width_px.min(MAX_OUTLINE_PX);
        let reach = (r + 0.5).ceil();
        let ubo = [r, pw as f32, ph as f32, reach];
        rd.queue
            .write_buffer(&self.ubo_buf, 0, bytemuck::bytes_of(&ubo));

        let rows_v = self.rows_tex.create_view(&Default::default());
        let dummy_v = self.dummy_tex.create_view(&Default::default());
        let bg_rows = self.make_bg(&rd.device, depth_v, &dummy_v);
        let bg_ink = self.make_bg(&rd.device, depth_v, &rows_v);
        run_fs(
            enc,
            "outline-rows",
            &rows_v,
            true,
            &self.rows_pipe,
            &bg_rows,
        );
        run_fs(enc, "outline-ink", color_v, false, &self.ink_pipe, &bg_ink);
    }

    fn make_bg(
        &self,
        dev: &wgpu::Device,
        depth_v: &wgpu::TextureView,
        rows_v: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("outline-bg"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth_v),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.ubo_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(rows_v),
                },
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_width_scales_with_thickness_and_pixel_ratio_and_stays_bounded() {
        assert!((outline_width_px(1.0, 2.0) - 3.375).abs() < 1.0e-6);
        assert_eq!(outline_width_px(0.0, 2.0), 0.0);
        assert_eq!(outline_width_px(100.0, 4.0), MAX_OUTLINE_PX);
        assert_eq!(outline_width_px(f32::NAN, 1.0), OUTLINE_CSS_PX);
        assert_eq!(PostFx::for_style(DisplayStyle::Shaded).outline_px, 0.0);
        assert!(PostFx::for_style(DisplayStyle::Arctic).ao);
    }

    #[test]
    fn outline_wgsl_parses_under_naga_with_both_fragment_stages() {
        let module = naga::front::wgsl::parse_str(OUTLINE_WGSL).unwrap();
        let names: Vec<_> = module
            .entry_points
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert!(names.contains(&"fs_rows") && names.contains(&"fs_outline"));
    }
}
