//! Slide-to-screen letterbox and portrait-stacking coordinate mapper (`Frame`) and
//! decoded RGBA8 `Picture` loader.

use crate::run_types::{H, W};
use crate::tex::Rgba;
use egui::{Color32, Pos2, Rect};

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
    let mut rgba: Vec<u8> = Vec::new();
    match info.color_type {
        png::ColorType::Rgba => rgba = data,
        png::ColorType::Rgb => {
            // `as_chunks` views the flat bytes as whole pixels plus an incomplete rest.
            let (pixels, _) = data.as_chunks::<3>();
            for &[r, g, b] in pixels {
                rgba.extend([r, g, b, 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            let (pixels, _) = data.as_chunks::<2>();
            for &[gray, a] in pixels {
                rgba.extend([gray, gray, gray, a]);
            }
        }
        png::ColorType::Grayscale => {
            for gray in data {
                rgba.extend([gray, gray, gray, 255]);
            }
        }
        png::ColorType::Indexed => return Err("indexed PNG did not expand".into()),
    }
    Ok(Picture {
        size: [info.width as usize, info.height as usize],
        rgba,
    })
}

/// Convert normalized `[r, g, b, a]` into unmultiplied `egui::Color32`.
pub fn c32(c: Rgba) -> Color32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(b(c[0]), b(c[1]), b(c[2]), b(c[3]))
}

/// Affine mapping `screen_pt = [ox, oy] + slide_pt * k` supporting portrait top/bottom stacking.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub k: f32,
    pub ox: f32,
    pub oy: f32,
    pub ppp: f32,
    pub(crate) below: Option<(f32, [f32; 3])>,
}

impl Frame {
    /// Largest letterboxed `1600 × 900` slide fitting inside `screen`.
    pub fn new(screen: Rect, ppp: f32) -> Self {
        let k = (screen.width() / W).min(screen.height() / H);
        Frame {
            k,
            ox: screen.min.x + (screen.width() - W * k) / 2.0,
            oy: screen.min.y + (screen.height() - H * k) / 2.0,
            ppp,
            below: None,
        }
    }

    /// Stack 3D above the 2D slide column on portrait windows (`aspect < 0.85` / `h >= 1.1 w`).
    pub fn stacked(self, screen: Rect, split: f32) -> Self {
        if screen.width() >= 0.85 * screen.height() && screen.height() < 1.1 * screen.width() {
            return self;
        }
        let (left, right) = (split * W, (1.0 - split) * W);
        let fit = (screen.height() / (H * screen.width() * (1.0 / left + 1.0 / right))).min(1.0);
        let (top, bottom) = (fit * screen.width() / left, fit * screen.width() / right);
        Frame {
            k: top,
            ox: screen.min.x + (screen.width() - left * top) / 2.0,
            oy: screen.min.y,
            ppp: self.ppp,
            below: Some((
                left,
                [
                    bottom,
                    screen.min.x + (screen.width() - right * bottom) / 2.0 - left * bottom,
                    screen.min.y + H * top,
                ],
            )),
        }
    }

    /// Sub-frame governing slide abscissa `x` (`0.0` = 3D side, `W` = 2D column).
    pub fn side(&self, x: f32) -> Frame {
        match self.below {
            Some((split, [k, ox, oy])) if x >= split => Frame {
                k,
                ox,
                oy,
                ppp: self.ppp,
                below: None,
            },
            _ => Frame {
                below: None,
                ..*self
            },
        }
    }

    pub fn is_stacked(&self) -> bool {
        self.below.is_some()
    }

    pub fn pt(&self, p: [f32; 2]) -> Pos2 {
        Pos2::new(self.ox + p[0] * self.k, self.oy + p[1] * self.k)
    }

    pub fn slide(&self, p: Pos2) -> [f32; 2] {
        match self.below {
            Some((_, [k, ox, oy])) if p.y >= oy => [(p.x - ox) / k, (p.y - oy) / k],
            _ => [(p.x - self.ox) / self.k, (p.y - self.oy) / self.k],
        }
    }

    /// Screen rectangle owned by the 3D WebGPU viewport (left in landscape, top in portrait).
    pub fn rect_3d(&self, screen: Rect, split: f32) -> Rect {
        let col = self.side(W).pt([split * W, 0.0]);
        if self.is_stacked() {
            Rect::from_min_max(screen.min, Pos2::new(screen.max.x, col.y))
        } else {
            Rect::from_min_max(screen.min, Pos2::new(col.x, screen.max.y))
        }
    }

    /// Screen rectangle owned by the 2D slide column (right in landscape, bottom in portrait).
    pub fn rect_2d(&self, screen: Rect, split: f32) -> Rect {
        let col = self.side(W).pt([split * W, 0.0]);
        if self.is_stacked() {
            Rect::from_min_max(Pos2::new(screen.min.x, col.y), screen.max)
        } else {
            Rect::from_min_max(Pos2::new(col.x, screen.min.y), screen.max)
        }
    }
}
