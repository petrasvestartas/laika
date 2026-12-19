//! `FrameComposer`: unified Reverse-Z studio pass orchestrator owning `SceneGpu`, `SectionPass`,
//! `SsaoPass`, and the lazily built `RealisticPass` for per-frame viewport & headless rendering.

use crate::clip::SectionPass;
use crate::device::{DisplayStyle, RenderDevice, RenderOptions};
use crate::overlay_sync::OverlayFrame;
use crate::packet::{GizmoDrawState, ScenePacket};
use crate::pipelines::begin_cad_pass;
use crate::realistic::RealisticPass;
use crate::scene_gpu::SceneGpu;
use crate::ssao::SsaoPass;
use laika_viewer_geometry::{CPlane, OrbitCamera};
use laika_viewer_model::Rgba8;

/// Bundled studio GPU state (`SceneGpu` + `SectionPass` + `SsaoPass`) reusable across frames.
pub struct FrameComposer {
    pub gpu: SceneGpu,
    pub section: SectionPass,
    pub ssao: SsaoPass,
    /// Built on the first `Realistic` frame and kept, so other styles never pay for it.
    pub realistic: Option<RealisticPass>,
    ao_revision: u64,
    ao_doc_id: u64,
}

impl FrameComposer {
    pub fn new(rd: &RenderDevice, format: wgpu::TextureFormat) -> Self {
        let gpu = SceneGpu::new(rd, format);
        let section = SectionPass::new(rd, format, gpu.bind_group_layout());
        let ssao = SsaoPass::new(rd, format);
        Self {
            gpu,
            section,
            ssao,
            realistic: None,
            ao_revision: 0,
            ao_doc_id: 0,
        }
    }

    /// Upload `pkt`, prepare uniforms, and record all studio passes onto `enc`.
    #[allow(clippy::too_many_arguments)]
    pub fn encode_cad_frame(
        &mut self,
        rd: &RenderDevice,
        enc: &mut wgpu::CommandEncoder,
        pkt: &ScenePacket,
        color_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
        cam: &OrbitCamera,
        cp: &CPlane,
        size_px: [u32; 2],
        ppp: f32,
        bg: Rgba8,
        opts: &RenderOptions,
        gizmo: Option<&GizmoDrawState>,
    ) {
        let ppp = ppp.clamp(0.5, 8.0);
        self.gpu.upload(rd, pkt, cam.target_mm());
        self.gpu.sync_overlays(rd, pkt);
        self.section.edl.points.prepare(rd, pkt, opts);
        self.gpu.set_pixels_per_point(ppp);
        self.gpu
            .prepare_frame_opts(rd, cam, cp, size_px, opts, gizmo);
        let solids = opts.style.draws_solids();
        // The shadow map rebuilds the GPU scene v2 draw list for its casters, so it goes first.
        let realistic = opts.style == DisplayStyle::Realistic;
        if realistic {
            let gpu = &self.gpu;
            let real = self.realistic.get_or_insert_with(|| {
                RealisticPass::new(rd, gpu.target_format(), gpu.bind_group_layout())
            });
            real.prepare(rd, enc, gpu, pkt, opts);
        }
        if solids {
            self.gpu.encode_cull(rd, enc, depth_view, cam, opts);
        }

        let bg_f = if opts.style == DisplayStyle::Arctic {
            [0.949, 0.949, 0.941, 1.0]
        } else {
            bg.to_f32_array()
        };
        let clear = wgpu::Color {
            r: f64::from(bg_f[0]),
            g: f64::from(bg_f[1]),
            b: f64::from(bg_f[2]),
            a: 1.0,
        };
        {
            let mut pass = begin_cad_pass(enc, color_view, depth_view, Some(clear));
            match self.realistic.as_ref().filter(|_| realistic) {
                Some(real) => {
                    if opts.show_grid {
                        self.gpu.draw_grid(&mut pass);
                    }
                    real.draw_ground(&mut pass, self.gpu.frame_bind_group());
                    let [o, t, p] = real.solid_pipes(opts.opacity);
                    self.gpu
                        .draw_solids(&mut pass, [o, t], Some(p), false, opts.opacity);
                }
                None => {
                    self.gpu
                        .draw_base_pass(&mut pass, opts.style, opts.opacity, opts.show_grid)
                }
            }
        }
        if solids {
            self.gpu.encode_learn(enc);
        }
        self.section.encode_caps(
            rd, enc, &self.gpu, color_view, depth_view, cam, size_px, opts,
        );
        let cloud = self.gpu.has_point_cloud();
        let mut ov = OverlayFrame {
            cam,
            size: size_px,
            opts,
            kinds: [
                false,
                !cloud || self.section.edl.points.wants_splats(),
                false,
            ],
            tested: opts.edl_strength <= 1.0e-4 || !cloud,
        };
        self.gpu.encode_overlay_cull(rd, enc, depth_view, &ov);
        if opts.uses_post_pass() {
            let use_ao = opts.uses_ao();
            self.ssao.outline_px = if opts.outlines {
                opts.outline_px * ppp
            } else {
                0.0
            };
            self.ssao.ground = use_ao && opts.ground_shadow;
            self.ssao.ppp = ppp;
            if !use_ao {
                self.ssao.ambient = [0.0; 3];
                self.ao_revision = 0;
            } else if self.ao_doc_id != pkt.doc_id
                || self.ao_revision != pkt.placement_key()
                || pkt.revision == 0
            {
                (self.ssao.ambient, self.ssao.footprint) = pkt.ambient_and_footprint();
                self.ao_doc_id = pkt.doc_id;
                self.ao_revision = pkt.placement_key();
            }
            let anc = self.gpu.rebase.anchor_mm;
            self.ssao
                .encode(rd, enc, depth_view, color_view, cam, cp, anc, size_px);
        } else {
            self.ssao.release_if_idle(&rd.device);
        }
        self.section.encode_points_edl(
            rd,
            enc,
            &self.gpu,
            color_view,
            depth_view,
            cam,
            size_px,
            opts.edl_strength,
        );
        ov.kinds = [true, false, true];
        self.gpu.encode_overlay_cull(rd, enc, depth_view, &ov);
        self.gpu
            .encode_overlay_pass(&rd.device, enc, color_view, depth_view);
        self.gpu.draw_gizmo_pass(enc, color_view);
    }
}
