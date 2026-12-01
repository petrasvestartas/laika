//! Shelf-packed `2048 × 2048` `swash` outline glyph & Euclidean halo `egui` texture atlas,
//! PNG `Picture` decoder, and embedded ETH Zurich / BRG marks.

use crate::font::Fonts;
use egui::{Color32, Pos2, Rect, TextureHandle, TextureOptions};
use std::collections::HashMap;
use swash::scale::{Render, ScaleContext, Source, image::Content};
use swash::zeno::Format;

const N: usize = 2048;

const LOGOS: [&[u8]; 2] = [
    include_bytes!("../../../assets/stage/logo-eth.png"),
    include_bytes!("../../../assets/stage/logo-brg.png"),
];

#[derive(Clone, Copy)]
pub(crate) struct Slot {
    pub(crate) uv: Rect,
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) w: u32,
    pub(crate) h: u32,
}

/// Decoded RGBA8 picture (`size = [width_px, height_px]`).
#[derive(Clone, Debug)]
pub struct Picture {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}

/// Decode a PNG byte slice into straight RGBA8 pixels.
pub fn picture(bytes: &[u8]) -> Result<Picture, String> {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).map_err(|e| e.to_string())?;
    data.truncate(info.buffer_size());
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => data,
        png::ColorType::Rgb => data
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => data
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[g, a]| [g, g, g, a])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("indexed PNG did not expand".into()),
    };
    Ok(Picture {
        size: [info.width as usize, info.height as usize],
        rgba,
    })
}

/// Dilate an 8-bit alpha mask by `radius` pixels with a subpixel Euclidean contour ramp.
pub fn dilate_alpha(src: &[u8], w: usize, h: usize, radius: f32) -> (usize, usize, i32, Vec<u8>) {
    let pad = (radius.ceil() as usize + 1).max(1);
    let (ow, oh) = (w + 2 * pad, h + 2 * pad);
    let mut out = vec![0.0_f32; ow * oh];
    let limit = radius + 0.6;
    let reach = pad as isize;
    for sy in 0..h {
        for sx in 0..w {
            let raw = src[sy * w + sx];
            if raw == 0 {
                continue;
            }
            let bias = f32::from(raw) / 255.0 - 0.5;
            let (cx, cy) = ((sx + pad) as isize, (sy + pad) as isize);
            for dy in -reach..=reach {
                let row = (cy + dy) as usize * ow;
                let dy2 = (dy * dy) as f32;
                for dx in -reach..=reach {
                    let d = ((dx * dx) as f32 + dy2).sqrt() - bias;
                    if d < limit {
                        let cov = (radius + 0.5 - d).clamp(0.0, 1.0);
                        let cell = &mut out[row + (cx + dx) as usize];
                        if cov > *cell {
                            *cell = cov;
                        }
                    }
                }
            }
        }
    }
    let bytes = out.into_iter().map(|v| (v * 255.0).round() as u8).collect();
    (ow, oh, pad as i32, bytes)
}

/// Rasterized `swash` glyph and halo atlas backed by a single `egui::TextureHandle`.
pub struct Atlas {
    pub(crate) tex: Option<TextureHandle>,
    pub pictures: Vec<Picture>,
    pub(crate) picture_tex: Vec<Option<TextureHandle>>,
    pub(crate) logos: Vec<Picture>,
    pub(crate) logo_tex: Vec<TextureHandle>,
    slots: HashMap<(u8, u16, u16), Option<Slot>>,
    halos: HashMap<(u8, u16, u16, u8), Option<Slot>>,
    x: usize,
    y: usize,
    row: usize,
    ctx: ScaleContext,
    faces: Vec<swash::FontRef<'static>>,
    pub overflowed: bool,
}

impl Atlas {
    pub fn new(fonts: &Fonts) -> Self {
        Atlas {
            tex: None,
            pictures: Vec::new(),
            picture_tex: Vec::new(),
            logos: LOGOS.iter().filter_map(|b| picture(b).ok()).collect(),
            logo_tex: Vec::new(),
            slots: HashMap::new(),
            halos: HashMap::new(),
            x: 1,
            y: 1,
            row: 0,
            ctx: ScaleContext::new(),
            faces: fonts
                .faces
                .iter()
                .filter_map(|f| swash::FontRef::from_index(f.data, 0))
                .collect(),
            overflowed: false,
        }
    }

    fn clear(&mut self) {
        self.slots.clear();
        self.halos.clear();
        self.x = 1;
        self.y = 1;
        self.row = 0;
        self.overflowed = true;
    }

    fn rasterize_mask(
        &mut self,
        font: u8,
        gid: u16,
        px: u16,
    ) -> Option<swash::scale::image::Image> {
        let face = *self.faces.get(usize::from(font))?;
        let mut scaler = self
            .ctx
            .builder(face)
            .size(f32::from(px))
            .hint(false)
            .build();
        Render::new(&[Source::Outline])
            .format(Format::Alpha)
            .render(&mut scaler, gid)
            .filter(|i| {
                i.content == Content::Mask && i.placement.width > 0 && i.placement.height > 0
            })
    }

    fn pack(
        &mut self,
        ctx: &egui::Context,
        w: usize,
        h: usize,
        left: i32,
        top: i32,
        data: &[u8],
    ) -> Option<Slot> {
        let tex = self.tex.get_or_insert_with(|| {
            ctx.load_texture(
                "stage-glyphs",
                egui::ColorImage::filled([N, N], Color32::TRANSPARENT),
                TextureOptions::LINEAR,
            )
        });
        if w + 2 > N || h + 2 > N {
            return None;
        }
        if self.x + w + 1 > N {
            self.x = 1;
            self.y += self.row + 1;
            self.row = 0;
        }
        if self.y + h + 1 > N {
            self.clear();
            return None;
        }
        let pixels: Vec<Color32> = data
            .iter()
            .map(|&a| Color32::from_rgba_premultiplied(a, a, a, a))
            .collect();
        tex.set_partial(
            [self.x, self.y],
            egui::ColorImage::new([w, h], pixels),
            TextureOptions::LINEAR,
        );
        let n = N as f32;
        let slot = Slot {
            uv: Rect::from_min_max(
                Pos2::new(self.x as f32 / n, self.y as f32 / n),
                Pos2::new((self.x + w) as f32 / n, (self.y + h) as f32 / n),
            ),
            left,
            top,
            w: w as u32,
            h: h as u32,
        };
        self.x += w + 1;
        self.row = self.row.max(h);
        Some(slot)
    }

    pub(crate) fn slot(
        &mut self,
        ctx: &egui::Context,
        font: u8,
        gid: u16,
        px: u16,
    ) -> Option<Slot> {
        let key = (font, gid, px);
        if let Some(s) = self.slots.get(&key) {
            return *s;
        }
        let Some(img) = self.rasterize_mask(font, gid, px) else {
            self.slots.insert(key, None);
            return None;
        };
        let (w, h) = (img.placement.width as usize, img.placement.height as usize);
        let slot = self.pack(ctx, w, h, img.placement.left, img.placement.top, &img.data);
        if slot.is_some() || !self.overflowed {
            self.slots.insert(key, slot);
        }
        slot
    }

    pub(crate) fn halo_slot(
        &mut self,
        ctx: &egui::Context,
        font: u8,
        gid: u16,
        px: u16,
        r_half: u8,
    ) -> Option<Slot> {
        let key = (font, gid, px, r_half);
        if let Some(s) = self.halos.get(&key) {
            return *s;
        }
        let Some(img) = self.rasterize_mask(font, gid, px) else {
            self.halos.insert(key, None);
            return None;
        };
        let (w, h) = (img.placement.width as usize, img.placement.height as usize);
        let (ow, oh, pad, bytes) = dilate_alpha(&img.data, w, h, f32::from(r_half) * 0.5);
        let slot = self.pack(
            ctx,
            ow,
            oh,
            img.placement.left - pad,
            img.placement.top + pad,
            &bytes,
        );
        if slot.is_some() || !self.overflowed {
            self.halos.insert(key, slot);
        }
        slot
    }
}
