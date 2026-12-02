//! High-level `Presentation` controller uniting `Stage`, `Atlas`, `Frame`, keyboard
//! navigation (`egui::Key`), and filesystem deck loading on native targets.

use crate::{deck, font, paint, run};
use egui::Key;
use std::rc::Rc;

/// Interactive mathematical presentation pairing `Stage` state with its `swash` glyph `Atlas`.
pub struct Presentation {
    pub stage: run::Stage,
    pub atlas: paint::Atlas,
    pub frame: Option<paint::Frame>,
}

impl Presentation {
    pub fn new(
        fonts: font::Fonts,
        index: deck::Index,
        chapters: Vec<deck::Chapter>,
        pictures: Vec<(String, paint::Picture)>,
        now: f64,
    ) -> Self {
        let fonts = Rc::new(fonts);
        let mut atlas = paint::Atlas::new(&fonts);
        let mut stage = run::Stage::new(fonts, index, chapters);
        for (name, pic) in pictures {
            let aspect = pic.size[0] as f32 / pic.size[1].max(1) as f32;
            stage
                .pictures
                .insert(name, (atlas.pictures.len() as u16, aspect));
            atlas.pictures.push(pic);
        }
        stage.now = now;
        Self {
            stage,
            atlas,
            frame: None,
        }
    }

    /// Construct a `Presentation` using the embedded `NewCM` fonts from pre-fetched YAML/PNG buffers.
    pub fn from_sources(
        index_yaml: &str,
        chapter_yamls: &[(String, String)],
        picture_pngs: &[(String, Vec<u8>)],
        now: f64,
    ) -> Result<Self, String> {
        let fonts = font::Fonts::embedded()?;
        let index = deck::index(index_yaml)?;
        let mut chapters = Vec::with_capacity(chapter_yamls.len());
        for (name, src) in chapter_yamls {
            chapters.push(deck::chapter(src, name)?);
        }
        let mut pictures = Vec::with_capacity(picture_pngs.len());
        for (name, bytes) in picture_pngs {
            pictures.push((
                name.clone(),
                paint::picture(bytes).map_err(|e| format!("{name}: {e}"))?,
            ));
        }
        Ok(Self::new(fonts, index, chapters, pictures, now))
    }

    /// Load a deck directory or `index.yaml` path from the local filesystem (native desktop/CLI/tests).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_local(deck_or_path: &str, now: f64) -> Result<Self, String> {
        use std::path::{Path, PathBuf};
        let raw = deck_or_path.trim().trim_start_matches("decks/");
        let candidates = [
            PathBuf::from(deck_or_path),
            PathBuf::from(format!("{deck_or_path}/index.yaml")),
            PathBuf::from(format!("examples/stage/{raw}/index.yaml")),
            PathBuf::from(format!("examples/stage/{raw}")),
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/stage")
                .join(raw)
                .join("index.yaml"),
        ];
        let index_path = candidates
            .into_iter()
            .find(|p| p.is_file())
            .ok_or_else(|| format!("cannot find stage deck `{deck_or_path}`"))?;
        let base = index_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let index_yaml = std::fs::read_to_string(&index_path)
            .map_err(|e| format!("{}: {e}", index_path.display()))?;
        let parsed = deck::index(&index_yaml)?;
        let mut chapter_yamls = Vec::new();
        let mut pic_names = Vec::new();
        for ch_file in &parsed.chapters {
            let p = base.join(ch_file);
            let src = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            for pic in deck::pictures(&src) {
                if !pic_names.contains(&pic) {
                    pic_names.push(pic);
                }
            }
            chapter_yamls.push((ch_file.clone(), src));
        }
        let mut picture_pngs = Vec::new();
        for pic in pic_names {
            let p = base.join(&pic);
            let bytes = std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            picture_pngs.push((pic, bytes));
        }
        Self::from_sources(&index_yaml, &chapter_yamls, &picture_pngs, now)
    }

    /// Handle an `egui::Key` press; returns `true` when consumed.
    pub fn on_key(&mut self, key: Key, now: f64) -> bool {
        let stage = &mut self.stage;
        match key {
            Key::ArrowRight | Key::PageDown | Key::Space | Key::Enter => stage.next(now),
            Key::ArrowLeft | Key::PageUp | Key::Backspace => stage.prev(now),
            Key::ArrowDown => stage.slide(1, now),
            Key::ArrowUp => stage.slide(-1, now),
            Key::Home => stage.chapter_go(stage.chapter, now),
            Key::R => stage.cam_serial += 1,
            Key::T => stage.set_theme(stage.theme.toggled(), now),
            Key::Num1 => self.jump_chapter(0, now),
            Key::Num2 => self.jump_chapter(1, now),
            Key::Num3 => self.jump_chapter(2, now),
            Key::Num4 => self.jump_chapter(3, now),
            Key::Num5 => self.jump_chapter(4, now),
            Key::Num6 => self.jump_chapter(5, now),
            Key::Num7 => self.jump_chapter(6, now),
            Key::Num8 => self.jump_chapter(7, now),
            Key::Num9 => self.jump_chapter(8, now),
            _ => return false,
        }
        self.stage.changed = true;
        true
    }

    fn jump_chapter(&mut self, idx: usize, now: f64) {
        if idx < self.stage.chapters.len() {
            self.stage.chapter_go(idx, now);
        }
    }

    /// Paint the 2D slide and 3D overlays; returns `true` while animations require another frame.
    pub fn paint(&mut self, painter: &egui::Painter, screen: egui::Rect, ppp: f32) -> bool {
        self.paint_mode(painter, screen, ppp, false)
    }

    /// Paint with optional 3D open-circle node & elongated arrowhead markers over WebGPU.
    pub fn paint_mode(
        &mut self,
        painter: &egui::Painter,
        screen: egui::Rect,
        ppp: f32,
        with_3d_markers: bool,
    ) -> bool {
        let draws = self.stage.frame(self.stage.now);
        self.paint_prepared(painter, screen, ppp, with_3d_markers, &draws)
    }

    /// Paint a precomputed `Stage::frame` draw list so hosts evaluate `frame(now)` once per frame.
    pub fn paint_prepared(
        &mut self,
        painter: &egui::Painter,
        screen: egui::Rect,
        ppp: f32,
        with_3d_markers: bool,
        draws: &[run::Draw],
    ) -> bool {
        let frame = paint::Frame::new(screen, ppp).stacked(screen, self.stage.split);
        self.frame = Some(frame);
        self.atlas.overflowed = false;
        paint::paint_draws(
            &mut self.stage,
            &mut self.atlas,
            painter,
            &frame,
            screen,
            with_3d_markers,
            draws,
        );
        let more = self.stage.animating() || self.stage.changed || self.atlas.overflowed;
        self.stage.changed = false;
        more
    }
}
