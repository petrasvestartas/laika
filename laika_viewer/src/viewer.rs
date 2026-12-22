//! High-level `Viewer` facade wrapping `Document`, incremental `ScenePacket` caching,
//! and lazy headless GPU `RenderDevice` + `FrameComposer` rendering and `Rg32Uint` picking.

use laika_rs::{AABB, Geometry};
use laika_viewer_doc::{
    Document, EntityRecord, is_clipping_plane_name, ray_pick_packet, screen_ray_pick,
};
use laika_viewer_engine::{CommandOutput, run_by_id, run_command_line, save_canonical_laika};
use laika_viewer_io::{export_document_obj, import_into_document_bytes, open_document_bytes};
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_io::{import_into_document_path, open_document_path};
use laika_viewer_model::{EntityId, Error, LayerId, Result, Rgba8};
use laika_viewer_render::ScenePacket;
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_render::{
    FrameComposer, PickHit, RenderDevice, encode_rgba_png, pick_id_at, render_scene_with_options,
};
use serde_json::Value;
use std::cell::RefCell;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

/// End-user headless & embeddable CAD `Viewer` with cached `ScenePacket` and GPU `FrameComposer`.
pub struct Viewer {
    pub(crate) doc: Document,
    packet: RefCell<Option<(u64, u64, ScenePacket)>>,
    #[cfg(not(target_arch = "wasm32"))]
    gpu: RefCell<Option<(RenderDevice, FrameComposer)>>,
}

impl Default for Viewer {
    fn default() -> Self {
        Self::new()
    }
}

impl From<Document> for Viewer {
    fn from(doc: Document) -> Self {
        Self {
            doc,
            packet: RefCell::new(None),
            #[cfg(not(target_arch = "wasm32"))]
            gpu: RefCell::new(None),
        }
    }
}

impl Viewer {
    pub fn new() -> Self {
        Self::from(Document::new())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let mut v = Self::new();
        open_document_path(&mut v.doc, path.as_ref())?;
        Ok(v)
    }

    pub fn from_bytes(name: &str, bytes: &[u8]) -> Result<Self> {
        let mut v = Self::new();
        open_document_bytes(&mut v.doc, name, bytes)?;
        Ok(v)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn import(&mut self, path: impl AsRef<Path>) -> Result<Vec<EntityId>> {
        self.doc
            .run_atomic(|d| Ok(import_into_document_path(d, path.as_ref())?.1))
    }

    pub fn import_bytes(&mut self, name: &str, bytes: &[u8]) -> Result<Vec<EntityId>> {
        self.doc
            .run_atomic(|d| Ok(import_into_document_bytes(d, name, bytes)?.1))
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn save(&mut self, path: impl AsRef<Path>) -> Result<()> {
        let p = path.as_ref();
        let extension = p.extension().and_then(|e| e.to_str());
        let is_obj = extension.is_some_and(|e| e.eq_ignore_ascii_case("obj"));
        let bytes = if is_obj {
            self.to_obj().into_bytes()
        } else {
            self.to_laika_bytes()?
        };
        std::fs::write(p, bytes).map_err(|e| Error::io(e.to_string()))
    }

    pub fn to_laika_bytes(&mut self) -> Result<Vec<u8>> {
        save_canonical_laika(&mut self.doc)
    }
    pub fn to_obj(&self) -> String {
        export_document_obj(&self.doc)
    }
    pub fn document(&self) -> &Document {
        &self.doc
    }
    pub fn document_mut(&mut self) -> &mut Document {
        &mut self.doc
    }
    pub fn entities(&self) -> &[EntityRecord] {
        &self.doc.records
    }
    pub fn geometry(&self, id: EntityId) -> Option<&Geometry> {
        self.doc
            .record(id)
            .and_then(|r| self.doc.session.get_object(&r.guid))
    }

    pub fn add_layer(
        &mut self,
        name: impl Into<String>,
        color: Rgba8,
        parent: Option<LayerId>,
    ) -> LayerId {
        self.doc.snapshot_for_undo();
        self.doc.create_layer(name, color, parent)
    }

    pub fn set_active_layer(&mut self, id: LayerId) -> Result<()> {
        if self.doc.layer(id).is_none() {
            return Err(Error::not_found(format!("LayerId({}) not found", id.0)));
        }
        self.doc.active_layer = id;
        self.doc.touch_flags();
        Ok(())
    }

    pub fn bounds(&self) -> Option<AABB> {
        let vis = self.doc.layer_visibility_map();
        let mut all = AABB::empty();
        for rec in &self.doc.records {
            if rec.visible
                && vis.get(&rec.layer).copied().unwrap_or(true)
                && !is_clipping_plane_name(&rec.name)
                && let Some(wb) = self.doc.entity_world_bounds(rec.id)
            {
                all = if all.is_valid() {
                    AABB::merge(&all, &wb)
                } else {
                    wb
                };
            }
        }
        all.is_valid().then_some(all)
    }

    pub fn run(&mut self, cmd_line: &str) -> Result<CommandOutput> {
        run_command_line(&mut self.doc, cmd_line)
    }
    pub fn run_id(&mut self, id: &str, json_args: &Value) -> Result<CommandOutput> {
        run_by_id(&mut self.doc, id, json_args)
    }
    pub fn undo(&mut self) -> Result<bool> {
        self.doc.undo()
    }
    pub fn redo(&mut self) -> Result<bool> {
        self.doc.redo()
    }

    pub(crate) fn with_packet<R>(&self, f: impl FnOnce(&ScenePacket) -> R) -> Result<R> {
        let mut slot = self.packet.borrow_mut();
        let mut rebuild = true;
        if let Some((rev, grev, pkt)) = slot.as_mut() {
            if *rev == self.doc.revision {
                rebuild = false;
            } else if *grev == self.doc.geom_revision && self.doc.refresh_packet_instances(pkt) {
                *rev = self.doc.revision;
                rebuild = false;
            }
        }
        if rebuild {
            let (pkt, _, _) = self.doc.build_scene_packet()?;
            *slot = Some((self.doc.revision, self.doc.geom_revision, pkt));
        }
        let Some((_, _, pkt)) = slot.as_ref() else {
            return Err(Error::invalid("scene packet unavailable"));
        };
        Ok(f(pkt))
    }

    pub fn pick_ray(
        &self,
        origin_mm: [f64; 3],
        dir: [f64; 3],
        tol_mm: f64,
    ) -> Result<Option<EntityId>> {
        self.with_packet(|pkt| ray_pick_packet(&self.doc, pkt, origin_mm, dir, tol_mm))
    }

    pub fn pick_screen(
        &self,
        x_px: f64,
        y_px: f64,
        viewport_px: [u32; 2],
    ) -> Result<Option<EntityId>> {
        self.with_packet(|pkt| screen_ray_pick(&self.doc, pkt, x_px, y_px, viewport_px, 9.0))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn with_gpu<R>(
        &self,
        f: impl FnOnce(&RenderDevice, &mut FrameComposer) -> Result<R>,
    ) -> Result<R> {
        let mut slot = self.gpu.borrow_mut();
        if slot.is_none() {
            let rd = RenderDevice::open_headless()?;
            let comp = FrameComposer::new(&rd, wgpu::TextureFormat::Rgba8Unorm);
            *slot = Some((rd, comp));
        }
        let Some((rd, comp)) = slot.as_mut() else {
            return Err(Error::gpu("headless GPU device unavailable"));
        };
        f(rd, comp)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn pick_gpu(&self, x_px: u32, y_px: u32, viewport_px: [u32; 2]) -> Result<Option<PickHit>> {
        let [vw, vh] = [
            viewport_px[0].clamp(1, 8_192),
            viewport_px[1].clamp(1, 8_192),
        ];
        let opts = self.doc.display.to_render_options();
        self.with_packet(|pkt| {
            self.with_gpu(|rd, comp| {
                comp.gpu.upload(rd, pkt, self.doc.camera.target_mm());
                comp.gpu.prepare_frame_opts(
                    rd,
                    &self.doc.camera,
                    &self.doc.cplane,
                    [vw, vh],
                    &opts,
                    None,
                );
                let hit = pick_id_at(rd, &comp.gpu, vw, vh, x_px, y_px)?;
                Ok(hit.and_then(|h| h.resolve(&pkt.array_rows)))
            })
        })?
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_rgba(&self, width: u32, height: u32) -> Result<Vec<u8>> {
        let (opts, bg) = (
            self.doc.display.to_render_options(),
            self.doc.theme.viewport_bg,
        );
        self.with_packet(|pkt| {
            self.with_gpu(|rd, _| {
                render_scene_with_options(
                    rd,
                    pkt,
                    &self.doc.camera,
                    &self.doc.cplane,
                    width,
                    height,
                    bg,
                    &opts,
                    None,
                )
            })
        })?
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_png(&self, width: u32, height: u32) -> Result<Vec<u8>> {
        let (w, h) = (width.clamp(1, 4_096), height.clamp(1, 4_096));
        encode_rgba_png(w, h, &self.render_rgba(w, h)?)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn save_png(&self, path: impl AsRef<Path>, width: u32, height: u32) -> Result<()> {
        let png = self.render_png(width, height)?;
        std::fs::write(path.as_ref(), png).map_err(|e| Error::io(e.to_string()))
    }
}
