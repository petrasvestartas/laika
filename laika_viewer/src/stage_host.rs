//! `StageHost`: implements `StageIntegration` for `LaikaWorkbench`, uniting the LEFT
//! WebGPU 3D viewport (`Scene3` + `ViewportTarget::draw_passive_rect`) with the RIGHT
//! 2D OpenType `MATH` TeX slide column (`Presentation::paint_mode`) and CAD TeX labels.

#[cfg(target_arch = "wasm32")]
use crate::stage_fetch::{AsyncSlot, spawn_deck_fetch, spawn_font_warmup};
use crate::stage_fetch::{resolve_deck_slug, set_dom_stage_flag};
use crate::text_overlay::{CadTextPainter, paint_selection_pill};
use egui::{Align2, Color32, FontId, Key, Sense};
use laika_viewer_doc::Document;
use laika_viewer_render::ScenePacket;
use laika_viewer_stage::deck::Theme;
use laika_viewer_stage::paint::c32;
use laika_viewer_stage::{Fonts, Frame, Presentation, Scene3};
use laika_viewer_ui_egui::{StageIntegration, UiState, ViewportTarget, paint_fallback_cad_text};
#[cfg(target_arch = "wasm32")]
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

/// Full-window 3D-Left / 2D-Right Stage host + CAD 3D TeX overlay painter.
pub struct StageHost {
    data_base: String,
    active_slug: Option<String>,
    applied_target: (Option<usize>, Option<usize>, Option<String>),
    pres: Option<Presentation>,
    error: Option<String>,
    scene3: Scene3,
    stage_vp: Option<ViewportTarget>,
    cad_text: Option<CadTextPainter>,
    #[cfg(target_arch = "wasm32")]
    fonts_in_flight: Rc<Cell<bool>>,
    #[cfg(target_arch = "wasm32")]
    loading_slug: Option<String>,
    #[cfg(target_arch = "wasm32")]
    slot: AsyncSlot,
}

impl StageHost {
    pub fn new(data_base: impl Into<String>) -> Self {
        Self {
            data_base: data_base.into(),
            active_slug: None,
            applied_target: (None, None, None),
            pres: None,
            error: None,
            scene3: Scene3::new(),
            stage_vp: None,
            cad_text: CadTextPainter::try_new(),
            #[cfg(target_arch = "wasm32")]
            fonts_in_flight: Rc::new(Cell::new(false)),
            #[cfg(target_arch = "wasm32")]
            loading_slug: None,
            #[cfg(target_arch = "wasm32")]
            slot: Rc::new(RefCell::new(None)),
        }
    }

    fn install(&mut self, slug: String, res: Result<Presentation, String>, now_ms: f64) {
        self.active_slug = Some(slug);
        self.applied_target = (None, None, None);
        match res {
            Ok(mut p) => {
                p.stage.open_at(1, 0, now_ms);
                (self.pres, self.error) = (Some(p), None);
            }
            Err(e) => (self.pres, self.error) = (None, Some(e)),
        }
    }

    fn ensure_loaded(&mut self, ctx: &egui::Context, slug: &str, now_ms: f64) {
        #[cfg(target_arch = "wasm32")]
        {
            let finished = self.slot.borrow_mut().take();
            if let Some((done, res)) = finished
                && self.loading_slug.as_deref() == Some(done.as_str())
            {
                self.loading_slug = None;
                self.install(done, res, now_ms);
            }
        }
        if self.active_slug.as_deref() == Some(slug) {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (&self.data_base, ctx);
            self.install(
                slug.to_owned(),
                Presentation::load_local(slug, now_ms),
                now_ms,
            );
        }
        #[cfg(target_arch = "wasm32")]
        if self.loading_slug.as_deref() != Some(slug) {
            self.loading_slug = Some(slug.to_owned());
            (self.pres, self.error) = (None, None);
            let s = self.slot.clone();
            spawn_deck_fetch(
                slug.to_owned(),
                self.data_base.clone(),
                s,
                ctx.clone(),
                now_ms,
            );
        }
    }

    fn sync_target(&mut self, state: &UiState, now_ms: f64) {
        let want = (
            state.stage_chapter,
            state.stage_step,
            state.stage_theme.clone(),
        );
        if want == self.applied_target {
            return;
        }
        let Some(pres) = &mut self.pres else { return };
        self.applied_target.clone_from(&want);
        if let Some(th) = &want.2 {
            let t = if th.eq_ignore_ascii_case("dark") {
                Theme::Dark
            } else {
                Theme::Light
            };
            pres.stage.set_theme(t, now_ms);
        }
        if want.0.is_some() || want.1.is_some() {
            pres.stage
                .open_at(want.0.unwrap_or(1), want.1.unwrap_or(0), now_ms);
        }
    }
}

impl StageIntegration for StageHost {
    fn show_stage(
        &mut self,
        ui: &mut egui::Ui,
        frame: &mut eframe::Frame,
        state: &mut UiState,
    ) -> bool {
        let Some(raw_deck) = state.stage_deck.clone() else {
            return false;
        };
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            state.stage_deck = None;
            set_dom_stage_flag("0");
            return false;
        }
        let now_ms = ui.input(|i| i.time * 1_000.0);
        let slug = resolve_deck_slug(&raw_deck);
        self.ensure_loaded(ui.ctx(), &slug, now_ms);
        self.sync_target(state, now_ms);

        let screen = ui.max_rect();
        let Some(pres) = &mut self.pres else {
            ui.painter().rect_filled(screen, 0.0, Color32::WHITE);
            let msg = self.error.as_deref().unwrap_or("Loading Stage deck...");
            let f = FontId::proportional(16.0);
            ui.painter().text(
                screen.center(),
                Align2::CENTER_CENTER,
                msg,
                f,
                Color32::BLACK,
            );
            return self.error.is_none();
        };

        let keys: Vec<Key> = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } if !modifiers.command && !modifiers.ctrl && !modifiers.alt => Some(*key),
                    _ => None,
                })
                .collect()
        });
        for k in keys {
            let _ = pres.on_key(k, now_ms);
        }

        let ppp = ui.ctx().pixels_per_point().clamp(1.0, 5.0);
        let whole = Frame::new(screen, ppp).stacked(screen, pres.stage.split);
        let rect_3d = whole.rect_3d(screen, pres.stage.split);
        let rect_2d = whole.rect_2d(screen, pres.stage.split);
        ui.painter()
            .rect_filled(screen, 0.0, c32(pres.stage.palette("bg")));

        let r3 = ui.interact(
            rect_3d,
            egui::Id::new("stage-3d-pane"),
            Sense::click_and_drag(),
        );
        if r3.double_clicked() {
            pres.stage.user = [0.0, 0.0, 1.0];
            pres.stage.cam_serial += 1;
        } else if r3.dragged() {
            let d = r3.drag_delta();
            pres.stage.user[0] -= f64::from(d.x) * 0.35;
            pres.stage.user[1] = (pres.stage.user[1] + f64::from(d.y) * 0.35).clamp(-85.0, 85.0);
            pres.stage.cam_serial += 1;
        }
        if r3.hovered() {
            let wy: f32 = ui.input(|i| i.smooth_scroll_delta.y);
            if wy.abs() > 0.1 {
                pres.stage.user[2] =
                    (pres.stage.user[2] * 1.0018_f64.powf(f64::from(wy))).clamp(0.2, 8.0);
                pres.stage.cam_serial += 1;
            }
        }
        if ui
            .interact(rect_2d, egui::Id::new("stage-2d-pane"), Sense::click())
            .clicked()
        {
            pres.stage.next(now_ms);
        }

        let lens = self.scene3.sync_camera(&pres.stage, &whole, screen, now_ms);
        pres.stage.lens = Some(lens);
        let _ = pres.stage.frame(now_ms);
        self.scene3.sync_objects(&pres.stage, &whole);

        if let Some(rs) = frame.wgpu_render_state() {
            let vp = self.stage_vp.get_or_insert_with(|| ViewportTarget::new(rs));
            vp.draw_passive_rect(ui, rs, rect_3d, &self.scene3.doc);
        }
        let more = pres.paint_mode(ui.painter(), screen, ppp, true);
        state.frames_rendered = state.frames_rendered.saturating_add(1);
        set_dom_stage_flag("1");
        more
    }

    fn paint_cad_text(
        &mut self,
        painter: &egui::Painter,
        rect: egui::Rect,
        doc: &Document,
        pkt: Option<&ScenePacket>,
    ) {
        if self.cad_text.is_none() && Fonts::is_available() {
            self.cad_text = CadTextPainter::try_new();
        }
        if let Some(ct) = &mut self.cad_text {
            ct.paint(painter, rect, doc, pkt);
            return;
        }
        paint_selection_pill(painter, rect, doc, pkt);
        let needs_tex = doc.display.view_names || doc.records.iter().any(|r| r.text.is_some());
        if !needs_tex {
            return;
        }
        paint_fallback_cad_text(painter, rect, doc, pkt);
        #[cfg(target_arch = "wasm32")]
        if !self.fonts_in_flight.get() {
            self.fonts_in_flight.set(true);
            spawn_font_warmup(
                self.data_base.clone(),
                painter.ctx().clone(),
                self.fonts_in_flight.clone(),
            );
        }
    }
}
