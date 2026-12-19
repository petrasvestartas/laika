//! `SceneGpu`: capacity-reusing `wgpu` geometry buffers, shader NURBS (`NurbsGpuPass`),
//! cached bind groups, and Reverse-Z studio pipelines.

use crate::cull::CullPass;
use crate::device::{FrameUniform, RenderDevice};
use crate::dirty_rows::ROW_USAGE;
use crate::nurbs_pass::NurbsGpuPass;
use crate::occlusion::OcclusionPass;
use crate::overlay_cull::OverlayCull;
use crate::packet::GizmoOverlayGpu;
pub use crate::packet::{GizmoDrawState, ScenePacket};
use crate::pass_util::{sync_vbo_chunks, tex_bgl_entry, write_or_grow_buf};
pub use crate::pipelines::DEPTH_FORMAT;
use crate::pipelines::{
    PipelineSpec, bgl_entry, build_spec_pipeline, empty_buf, make_bind_group, marker_vbo_layout,
    mesh_vbo_layout, stroke_vbo_layout, upload_or_dummy,
};
use crate::scene2::Scene2;
use crate::shaders::{GRID_WGSL, MESH_WGSL, POINT_WGSL, RIBBON_WGSL};
use bytemuck::Zeroable;
use laika_viewer_mesh::{AnchorRebase, InstanceRow};

/// GPU-resident buffers, cached bind groups, and studio pipelines for a `wgpu::TextureFormat`.
pub struct SceneGpu {
    pub(crate) target_format: wgpu::TextureFormat,
    pub(crate) frame_buf: wgpu::Buffer,
    pub(crate) instance_buf: wgpu::Buffer,
    pub(crate) translation_buf: wgpu::Buffer,
    pub(crate) vertex_buf: wgpu::Buffer,
    pub(crate) index_buf: wgpu::Buffer,
    pub(crate) stroke_chunks: Vec<(wgpu::Buffer, u32)>,
    pub(crate) marker_chunks: Vec<(wgpu::Buffer, u32)>,
    pub(crate) nurbs: NurbsGpuPass,
    pub cull: CullPass,
    pub(crate) occl: OcclusionPass,
    pub scene2: Scene2,
    pub overlay: OverlayCull,
    pub(crate) bind_layout: wgpu::BindGroupLayout,
    pub(crate) depth_bgl: wgpu::BindGroupLayout,
    pub(crate) bind_group: wgpu::BindGroup,
    pub(crate) depth_bg: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    pub(crate) grid_pipe: wgpu::RenderPipeline,
    pub(crate) mesh_pipe: wgpu::RenderPipeline,
    pub(crate) translucent_pipe: wgpu::RenderPipeline,
    pub(crate) xray_pipe: wgpu::RenderPipeline,
    pub(crate) ribbon_pipe: wgpu::RenderPipeline,
    pub(crate) point_pipe: wgpu::RenderPipeline,
    pub(crate) gizmo: GizmoOverlayGpu,
    pub(crate) index_count: u32,
    pub(crate) opaque_index_count: u32,
    pub(crate) stroke_count: u32,
    pub(crate) marker_count: u32,
    pub(crate) doc_id: u64,
    pub(crate) revision: u64,
    geom_revision: u64,
    pub(crate) pixels_per_point: f32,
    pub(crate) has_cloud: bool,
    pub(crate) world_translations_mm: Vec<[f64; 3]>,
    pub solid_min_z_mm: Option<f64>,
    /// Instance and translation bytes the last `upload` wrote.
    pub row_upload_bytes: u64,
    pub(crate) row_staging: Option<wgpu::Buffer>,
    pub rebase: AnchorRebase,
}

impl SceneGpu {
    pub fn new(rd: &RenderDevice, fmt: wgpu::TextureFormat) -> Self {
        let dev = &rd.device;
        let ro = wgpu::BufferBindingType::Storage { read_only: true };
        let entries = [
            bgl_entry(0, wgpu::BufferBindingType::Uniform),
            bgl_entry(1, ro),
            bgl_entry(2, ro),
        ];
        let bind_layout = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bgl"),
            entries: &entries,
        });
        let depth_bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rib-depth-bgl"),
            entries: &[tex_bgl_entry(0, wgpu::TextureSampleType::Depth)],
        });
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pipe-layout"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });
        let rib_pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rib-layout"),
            bind_group_layouts: &[Some(&bind_layout), Some(&depth_bgl)],
            immediate_size: 0,
        });
        let ssbo = ROW_USAGE;
        let ubo_u = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let frame_buf = upload_or_dummy(dev, "frame-ubo", &[FrameUniform::zeroed()], ubo_u, 304);
        let instance_buf =
            upload_or_dummy(dev, "instances-ssbo", &[InstanceRow::default()], ssbo, 112);
        let translation_buf = upload_or_dummy(dev, "translations-ssbo", &[[0.0_f32; 4]], ssbo, 16);
        let bind_group = make_bind_group(
            dev,
            &bind_layout,
            &frame_buf,
            &instance_buf,
            &translation_buf,
        );
        let (vbo, mv, sv, pv) = (
            wgpu::BufferUsages::VERTEX,
            [mesh_vbo_layout()],
            [stroke_vbo_layout()],
            [marker_vbo_layout()],
        );
        let (tri, strip) = (
            wgpu::PrimitiveTopology::TriangleList,
            wgpu::PrimitiveTopology::TriangleStrip,
        );
        let spec = |label, wgsl, buffers, depth_write, alpha_blend, topology| PipelineSpec {
            label,
            wgsl,
            buffers,
            format: fmt,
            depth_write,
            alpha_blend,
            topology,
        };
        let mk = |label, wgsl, buffers, dw, blend, topo| {
            build_spec_pipeline(dev, &pl, spec(label, wgsl, buffers, dw, blend, topo))
        };
        let cull = CullPass::new(dev);
        let occl = OcclusionPass::new(dev, &cull, &bind_layout);
        let nurbs = NurbsGpuPass::new(dev, &bind_layout, &depth_bgl, fmt);
        let overlay = OverlayCull::new(dev, &cull, [&bind_layout, &depth_bgl, nurbs.bgl()], fmt);
        let rib_spec = spec("ribbon", RIBBON_WGSL, &sv, None, true, tri);
        Self {
            target_format: fmt,
            frame_buf,
            instance_buf,
            translation_buf,
            vertex_buf: empty_buf(dev, "mesh-vbo", vbo, 24),
            index_buf: empty_buf(dev, "mesh-ibo", ibo_usage(), 16),
            cull,
            occl,
            scene2: Scene2::new(dev),
            stroke_chunks: vec![(empty_buf(dev, "stroke-vbo", vbo, 48), 0)],
            marker_chunks: vec![(empty_buf(dev, "marker-vbo", vbo, 32), 0)],
            overlay,
            nurbs,
            gizmo: GizmoOverlayGpu::new(dev, &bind_layout, fmt),
            bind_layout,
            depth_bgl,
            bind_group,
            depth_bg: None,
            grid_pipe: mk("grid", GRID_WGSL, &[], Some(false), true, tri),
            mesh_pipe: mk("mesh", MESH_WGSL, &mv, Some(true), false, tri),
            translucent_pipe: mk("trans", MESH_WGSL, &mv, Some(false), true, tri),
            xray_pipe: mk("xray", MESH_WGSL, &mv, Some(false), true, tri),
            ribbon_pipe: build_spec_pipeline(dev, &rib_pl, rib_spec),
            point_pipe: mk("point", POINT_WGSL, &pv, Some(true), false, strip),
            index_count: 0,
            opaque_index_count: 0,
            stroke_count: 0,
            marker_count: 0,
            doc_id: 0,
            revision: 0,
            geom_revision: 0,
            pixels_per_point: 1.0,
            has_cloud: false,
            world_translations_mm: Vec::new(),
            solid_min_z_mm: None,
            row_upload_bytes: 0,
            row_staging: None,
            rebase: AnchorRebase::default(),
        }
    }

    pub fn upload(&mut self, rd: &RenderDevice, pkt: &ScenePacket, camera_target_mm: [f64; 3]) {
        let same_doc = pkt.doc_id == self.doc_id;
        let inst_changed = !same_doc || pkt.revision != self.revision || pkt.revision == 0;
        let geom_changed = !same_doc
            || pkt.geom_revision != self.geom_revision
            || (pkt.geom_revision == 0 && inst_changed);
        let anchor_changed = self.rebase.update(camera_target_mm);
        let ssbo = ROW_USAGE;
        let (vbo, ibo) = (wgpu::BufferUsages::VERTEX, ibo_usage());
        let mut rebind = false;
        let rows_only = inst_changed && !geom_changed && !anchor_changed;
        let rows_done = rows_only && self.write_dirty_rows(rd, pkt);
        let dummy = [InstanceRow::default()];
        let rows = if pkt.instances.is_empty() {
            dummy.as_slice()
        } else {
            pkt.instances.as_slice()
        };
        let all_rows = geom_changed || (inst_changed && !rows_done && !pkt.instances.is_empty());
        if all_rows {
            rebind |= write_or_grow_buf(
                rd,
                &mut self.instance_buf,
                "instances-ssbo",
                rows,
                ssbo,
                112,
            );
        }
        if !rows_done {
            self.row_upload_bytes = u64::from(all_rows) * 112 * rows.len() as u64;
        }

        if geom_changed {
            write_or_grow_buf(rd, &mut self.vertex_buf, "mesh-vbo", &pkt.vertices, vbo, 24);
            write_or_grow_buf(rd, &mut self.index_buf, "mesh-ibo", &pkt.indices, ibo, 16);
            sync_vbo_chunks(rd, &mut self.stroke_chunks, "stroke-vbo", &pkt.strokes, 48);
            sync_vbo_chunks(rd, &mut self.marker_chunks, "marker-vbo", &pkt.markers, 32);
            self.nurbs.upload(rd, &pkt.nurbs);

            let total_idx = pkt.indices.len() as u32;
            self.index_count = total_idx;
            self.opaque_index_count = if pkt.has_translucent || pkt.opaque_index_count > 0 {
                pkt.opaque_index_count.min(total_idx)
            } else {
                total_idx
            };
            self.stroke_count = pkt.strokes.len() as u32;
            self.marker_count = pkt.markers.len() as u32;
            self.has_cloud =
                pkt.has_point_cloud || pkt.markers.first().is_some_and(|m| m.radius_px < 0.0);
            (self.geom_revision, self.doc_id) = (pkt.geom_revision, pkt.doc_id);
        }

        if geom_changed || inst_changed {
            (self.revision, self.solid_min_z_mm) = (pkt.revision, pkt.solid_min_z_mm);
        }
        if !rows_done && (geom_changed || inst_changed || anchor_changed) {
            if geom_changed || inst_changed {
                self.world_translations_mm
                    .clone_from(&pkt.world_translations_mm);
            }
            let reb = if self.world_translations_mm.is_empty() {
                vec![[0.0_f32; 4]]
            } else {
                self.rebase.rebase_translations(&self.world_translations_mm)
            };
            self.row_upload_bytes += 16 * reb.len() as u64;
            rebind |= write_or_grow_buf(
                rd,
                &mut self.translation_buf,
                "translations-ssbo",
                &reb,
                ssbo,
                16,
            );
        }
        if rebind {
            self.bind_group = make_bind_group(
                &rd.device,
                &self.bind_layout,
                &self.frame_buf,
                &self.instance_buf,
                &self.translation_buf,
            );
        }
        let bufs = [
            &self.frame_buf,
            &self.instance_buf,
            &self.translation_buf,
            &self.index_buf,
        ];
        if geom_changed {
            self.cull.upload(rd, pkt, self.opaque_index_count, bufs);
            self.occl.reset = true;
        } else if rebind {
            self.cull.rebind(&rd.device, bufs);
        }
        self.sync_scene2(rd, pkt, [geom_changed, all_rows, rebind]);
    }
}

/// The cull pass reads the index buffer as storage to compact it.
fn ibo_usage() -> wgpu::BufferUsages {
    wgpu::BufferUsages::INDEX | wgpu::BufferUsages::STORAGE
}
